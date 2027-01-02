//! Signing and verifying EEP records: the one place the revocation source
//! and the "allow expired" rule are applied.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    clock,
    eep::{
        self, Cause, EepError, EepPayload, EepStatus, IssueFacts, parse_payload,
        requests::{
            EEP_DECLINE_VERSION, EEP_DEMAND_VERSION, EepDeclinePayload, EepDemandPayload,
            EepHoldingsRequestPayload, EepSplitRequestPayload,
        },
        transfer::{
            EEP_ENDORSEMENT_VERSION, EEP_REISSUE_REFUSAL_VERSION, EEP_REISSUE_REQUEST_VERSION,
            EepEndorsementPayload, EepReissueRefusalPayload, EepReissueRequestPayload,
        },
    },
    envelope::{Request, Response},
    image, paging,
    record::{
        self, Envelope, RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DECLINE,
        RECORD_EEP_DEMAND, RECORD_EEP_ENDORSEMENT, RECORD_EEP_HOLDINGS_REQUEST,
        RECORD_EEP_REISSUE_REFUSAL, RECORD_EEP_REISSUE_REQUEST, RECORD_EEP_SPLIT_REQUEST,
        VerifiedRecord, VerifyOptions,
    },
    revocations, services, signing,
};

use crate::app::{
    ledger, refused,
    store::{self, AckRow, EEPS, HELD, ReceivedAckRow, RefSigRow, TakeRow, ack_key},
};

/// Verifies one envelope with the issuer's and the holder's revocations and
/// the EEP expiry rule: an expired version is still a valid record, so the
/// expiry stops being fatal and the caller applies the EEP's own rule.
///
/// A key revoked as `compromised` fails unless a countersign for this record
/// predates the revocation. The countersigns are read only after that
/// refusal, so the everyday path reads no extra row.
pub(crate) async fn verify_with_revocations<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
    masters: &[&str],
) -> Result<VerifiedRecord, Response> {
    let set = revocations::load(host, masters, now).await;
    let first = {
        let opts = VerifyOptions::new(now).allowing_expired().with_revocations(&set);
        record::verify_json(text, &opts)
    };
    match first {
        Ok(verified) => Ok(verified),
        Err(e @ record::VerifyError::KeyCompromised { .. }) => {
            let countersigns = stored_countersigns(host, text, now, &set).await;
            if countersigns.is_empty() {
                return Err(invalid_eep(&e));
            }
            let opts = VerifyOptions::new(now)
                .allowing_expired()
                .with_revocations(&set)
                .with_countersigns(&countersigns);
            record::verify_json(text, &opts).map_err(|e| invalid_eep(&e))
        }
        Err(e) => Err(invalid_eep(&e)),
    }
}

/// Like `revocations::load`, but an unreadable anchor is an error so a wire
/// handler can answer `retry-later` and store nothing.
pub(crate) async fn load_revocations_strict<H: AppHost>(
    host: &H,
    masters: &[&str],
    now: u64,
) -> Result<record::RevocationSet, Response> {
    use syneroym_app_host::types::revocations::RevocationReason as WitReason;
    let mut set = record::RevocationSet::new(now);
    let mut seen = std::collections::BTreeSet::new();
    for master in masters {
        if !seen.insert(*master) {
            continue;
        }
        let anchor =
            host.revoked_keys((*master).to_string()).await.map_err(|_| refused("retry-later"))?;
        let entries = anchor
            .entries
            .into_iter()
            .map(|entry| record::RevokedKey {
                key: entry.key,
                revoked_at_secs: entry.revoked_at_secs,
                effective_from_secs: entry.effective_from_secs,
                reason: match entry.reason {
                    WitReason::Retired => record::RevocationReason::Retired,
                    WitReason::Compromised => record::RevocationReason::Compromised,
                },
            })
            .collect();
        set.add_anchor(
            master,
            record::AnchorRevocations { entries, signed_at_secs: anchor.signed_at_secs },
        );
    }
    Ok(set)
}

/// Verifies a record with an already loaded revocation set and countersigns.
pub(crate) fn verify_with_set(
    text: &str,
    now: u64,
    set: &record::RevocationSet,
    countersigns: &[record::Countersign],
) -> Result<VerifiedRecord, Response> {
    let opts = VerifyOptions::new(now)
        .allowing_expired()
        .with_revocations(set)
        .with_countersigns(countersigns);
    record::verify_json(text, &opts).map_err(|e| invalid_eep(&e))
}

/// Every identity a record may be signed under: the envelope issuer and the
/// payload's issuer and holder DIDs.
pub(crate) fn masters_of(text: &str) -> Vec<String> {
    let Ok(env) = record::Envelope::from_json(text) else {
        return Vec::new();
    };
    let mut masters = vec![env.issuer.clone()];
    for field in ["issuer_did", "holder_did", "from_did", "to_did"] {
        if let Some(did) = env.payload.get(field).and_then(Value::as_str) {
            masters.push(did.to_string());
        }
    }
    masters.sort();
    masters.dedup();
    masters
}

/// The one refusal shape a failed record verification answers: `eep-invalid`
/// with the verifier's reason. The caller reports the reason, never a guess.
fn invalid_eep(error: &record::VerifyError) -> Response {
    Response::invalid_params("eep-invalid").with_data(json!({ "reason": error.to_string() }))
}

/// Countersigns that name the record inside `text`, read from the stored
/// acknowledgements: this holder's own `ack:` row and the issuer's `ackin:`
/// rows for the same EEP.
async fn stored_countersigns<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
    set: &record::RevocationSet,
) -> Vec<record::Countersign> {
    let Ok(env) = record::Envelope::from_json(text) else {
        return Vec::new();
    };
    let Ok(record_id) = env.record_id() else {
        return Vec::new();
    };
    let eep_id = env.payload.get("eep_id").and_then(Value::as_str);
    let mut out = Vec::new();
    if let Ok(Some(row)) = store::get_row::<H, AckRow>(host, HELD, &ack_key(&record_id)).await {
        push_ack_counter(&row.ack_envelope, &record_id, now, set, &mut out).await;
    }
    if let Some(eep_id) = eep_id {
        let filter = Some(json!({ "eep_id": eep_id }).to_string());
        let rows = paging::filter_map(host, EEPS, filter, |row| {
            if !row.id.starts_with("ackin:") {
                return None;
            }
            serde_json::from_slice::<ReceivedAckRow>(&row.payload).ok()
        })
        .await
        .unwrap_or_default();
        for row in rows {
            if acknowledges(&row.ack_envelope, &record_id) {
                push_ack_counter(&row.ack_envelope, &record_id, now, set, &mut out).await;
            }
        }
    }
    // An endorsement can also be saved by the new holder's reissue request,
    // by the mailbox time of that request, or by the issuer's version.
    if env.record_type == record::RECORD_EEP_ENDORSEMENT
        && let Some(end) =
            serde_json::from_value::<eep::transfer::EepEndorsementPayload>(env.payload.clone()).ok()
    {
        push_endorsement_counters(host, &end, &record_id, now, set, &mut out).await;
    }
    out
}

async fn push_endorsement_counters<H: AppHost>(
    host: &H,
    end: &eep::transfer::EepEndorsementPayload,
    record_id: &str,
    now: u64,
    set: &record::RevocationSet,
    out: &mut Vec<record::Countersign>,
) {
    // A's own request does not count; B's request does.
    if let Ok(rows) = paging::filter_map(host, HELD, None, |row| {
        if !row.id.starts_with("take:") {
            return None;
        }
        Some((row.id, serde_json::from_slice::<TakeRow>(&row.payload).ok()?))
    })
    .await
    {
        for (_, take) in rows {
            if take.endorsement_id != record_id {
                continue;
            }
            let req_v = {
                let opts = VerifyOptions::new(now).allowing_expired().with_revocations(set);
                record::verify_json(&take.request_envelope, &opts).ok()
            };
            if let Some(req_v) = &req_v
                && req_v.issuer != end.from_did
                && let Some(counter) = record::Countersign::from_verified(req_v, record_id)
            {
                out.push(counter);
            }
            if let Some(proof) = &take.first_deposit
                && let Some(counter) =
                    deposit_proof_counter(host, proof, req_v.as_ref(), &take, record_id).await
            {
                out.push(counter);
            }
        }
    }
    // The issuer's version whose cause names this endorsement.
    let eep_filter = Some(json!({ "eep_id": end.eep_id }).to_string());
    if let Ok(rows) = paging::filter_map(host, EEPS, eep_filter, |row| {
        if !row.id.starts_with("ver:") {
            return None;
        }
        serde_json::from_slice::<store::VersionRow>(&row.payload).ok()
    })
    .await
    {
        for ver in rows {
            let Some(parsed) = ledger::parse_version_envelope(&ver.envelope) else {
                continue;
            };
            let names = match &parsed.payload.cause {
                eep::Cause::Transferred { endorsement } => endorsement == record_id,
                eep::Cause::Split { endorsement: Some(id), .. } => id == record_id,
                _ => false,
            };
            if names {
                push_record_counter(host, &ver.envelope, record_id, now, set, out).await;
            }
        }
    }
    // The issuer's refusal that names this endorsement.
    let ref_filter = Some(json!({ "eep_id": end.eep_id }).to_string());
    if let Ok(rows) = paging::filter_map(host, EEPS, ref_filter, |row| {
        if !row.id.starts_with("refsig:") {
            return None;
        }
        serde_json::from_slice::<RefSigRow>(&row.payload).ok()
    })
    .await
    {
        for sig in rows {
            let Ok(env) = record::Envelope::from_json(&sig.envelope) else { continue };
            let Ok(p) =
                serde_json::from_value::<eep::transfer::EepReissueRefusalPayload>(env.payload)
            else {
                continue;
            };
            if p.endorsement.as_deref() == Some(record_id) {
                push_record_counter(host, &sig.envelope, record_id, now, set, out).await;
            }
        }
    }
}

async fn deposit_proof_counter<H: AppHost>(
    host: &H,
    proof: &str,
    req_v: Option<&VerifiedRecord>,
    take: &TakeRow,
    record_id: &str,
) -> Option<record::Countersign> {
    let interface = services::OBLIGATION.interface.to_string();
    let issuer_address = Envelope::from_json(&take.version_envelope)
        .ok()
        .and_then(|env| eep::parse_payload(&env.payload).ok())
        .map(|payload| payload.issuer_address);
    let endorsement_issued =
        Envelope::from_json(&take.endorsement_envelope).map_or(u64::MAX, |env| env.issued_at_secs);
    let checked = host.check_deposit_proof(proof.to_string(), interface).await.ok()?;
    if issuer_address.as_deref() != Some(checked.destination.as_str()) {
        return None;
    }
    let req_issued = req_v
        .map(|row| row.issued_at_secs)
        .or_else(|| proof_request_issued_at(&checked.request))
        .unwrap_or(0);
    if checked.stored_at_secs.saturating_add(eep::MAX_ISSUE_CLOCK_GAP_SECS)
        < endorsement_issued.max(req_issued)
    {
        return None;
    }
    if !request_proof_matches(&checked.request, record_id) {
        return None;
    }
    record::Countersign::from_deposit(
        record_id,
        &checked.mailbox,
        checked.stored_at_secs,
        &format!("sha256:{}", image::sha256_hex(proof.as_bytes())),
        true,
    )
}

fn proof_request_issued_at(request_json: &str) -> Option<u64> {
    let request: Request = serde_json::from_str(request_json).ok()?;
    let text = request.params.get("request")?.as_str()?;
    Some(Envelope::from_json(text).ok()?.issued_at_secs)
}

fn request_proof_matches(request_json: &str, endorsement_id: &str) -> bool {
    let Ok(request) = serde_json::from_str::<Request>(request_json) else {
        return false;
    };
    if request.method != "obligation.reissue" {
        return false;
    }
    request
        .params
        .get("endorsement")
        .and_then(Value::as_str)
        .and_then(|text| record::Envelope::from_json(text).ok())
        .and_then(|e| e.record_id().ok())
        .as_deref()
        == Some(endorsement_id)
}

async fn push_record_counter<H: AppHost>(
    _host: &H,
    text: &str,
    names_record_id: &str,
    now: u64,
    set: &record::RevocationSet,
    out: &mut Vec<record::Countersign>,
) {
    let opts = VerifyOptions::new(now).allowing_expired().with_revocations(set);
    if let Ok(verified) = record::verify_json(text, &opts)
        && let Some(counter) = record::Countersign::from_verified(&verified, names_record_id)
    {
        out.push(counter);
    }
}

fn acknowledges(ack_envelope: &str, record_id: &str) -> bool {
    record::Envelope::from_json(ack_envelope).ok().is_some_and(|env| {
        env.payload.get("acknowledges").and_then(Value::as_str) == Some(record_id)
    })
}

async fn push_ack_counter(
    ack_envelope: &str,
    names_record_id: &str,
    now: u64,
    set: &record::RevocationSet,
    out: &mut Vec<record::Countersign>,
) {
    let opts = VerifyOptions::new(now).allowing_expired().with_revocations(set);
    if let Ok(ack) = record::verify_json(ack_envelope, &opts)
        && let Some(counter) = record::Countersign::from_verified(&ack, names_record_id)
    {
        out.push(counter);
    }
}

/// The issuer and holder a not-yet-verified version names. Reading them
/// before verification only chooses which anchors to read; a forged hint
/// costs at most one extra anchor read and changes nothing else.
fn peek_parties(text: &str) -> Option<(String, String)> {
    let env = record::Envelope::from_json(text).ok()?;
    let issuer = env.payload.get("issuer_did").and_then(Value::as_str)?.to_string();
    let holder = env.payload.get("holder_did").and_then(Value::as_str)?.to_string();
    Some((issuer, holder))
}

/// Verifies an EEP version and every field rule one version shows alone.
pub(crate) async fn verify_eep<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Result<(VerifiedRecord, EepPayload), Response> {
    let Some((issuer, holder)) = peek_parties(text) else {
        return Err(refused("eep-invalid"));
    };
    let verified = verify_with_revocations(host, text, now, &[&issuer, &holder]).await?;
    let payload = parse_payload(&verified.payload).map_err(EepError::into_response)?;
    eep::check_payload(&payload, &verified).map_err(EepError::into_response)?;
    Ok((verified, payload))
}

/// Signs version 1 as the person. `expires_at_secs` is written into the
/// payload and into the envelope, so the two always agree.
pub(crate) async fn sign_eep_version<H: AppHost>(
    host: &H,
    facts: &IssueFacts,
    issuer_address: &str,
    expires_at_secs: u64,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let payload = EepPayload {
        eep_id: eep::eep_id(
            &facts.issuer_did,
            &eep::Origin::Issued {
                agreement: &facts.agreement,
                commitment_id: &facts.commitment_id,
            },
        )
        .map_err(EepError::into_response)?,
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: facts.issuer_did.clone(),
        holder_did: facts.holder_did.clone(),
        issuer_address: issuer_address.to_string(),
        currency: facts.currency.clone(),
        face_value_minor: facts.face_value_minor,
        expires_at_secs,
        transferable: facts.transferable,
        home_exchange: facts.home_exchange.clone(),
        cause: Cause::Issued {
            agreement: facts.agreement.clone(),
            commitment_id: facts.commitment_id.clone(),
        },
    };
    sign_draft(host, principal, RECORD_EEP, &payload.eep_id, json!(payload), Some(expires_at_secs))
        .await
}

/// Signs version `prior.version + 1` of an EEP: a close or a reinstatement
/// of the version the commitment returned.
pub(crate) async fn sign_next_version<H: AppHost>(
    host: &H,
    prior: &EepPayload,
    prior_record_id: &str,
    status: EepStatus,
    cause: Cause,
    expires_at_secs: u64,
) -> Result<String, Response> {
    let payload = EepPayload {
        eep_id: prior.eep_id.clone(),
        version: prior.version.saturating_add(1),
        prior: Some(prior_record_id.to_string()),
        status,
        issuer_did: prior.issuer_did.clone(),
        holder_did: prior.holder_did.clone(),
        issuer_address: prior.issuer_address.clone(),
        currency: prior.currency.clone(),
        face_value_minor: prior.face_value_minor,
        expires_at_secs,
        transferable: prior.transferable,
        home_exchange: prior.home_exchange.clone(),
        cause,
    };
    sign_eep_payload(host, &payload).await
}

/// Signs an already-constructed `EepPayload` under the person's principal.
pub(crate) async fn sign_eep_payload<H: AppHost>(
    host: &H,
    payload: &EepPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP,
        &payload.eep_id,
        json!(payload),
        Some(payload.expires_at_secs),
    )
    .await
}

/// Signs an acknowledgement of one record as the person.
pub(crate) async fn sign_acknowledgement<H: AppHost>(
    host: &H,
    payload: &eep::EepAcknowledgementPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_ACKNOWLEDGEMENT,
        &payload.acknowledges,
        json!(payload),
        None,
    )
    .await
}

/// Signs an `eep-demand` record as the holder.
pub(crate) async fn sign_demand<H: AppHost>(
    host: &H,
    payload: &EepDemandPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_DEMAND,
        &payload.eep_id,
        json!(payload),
        Some(payload.answer_by_secs),
    )
    .await
}

/// Signs an `eep-split-request` record as the holder. No envelope expiry.
pub(crate) async fn sign_split_request<H: AppHost>(
    host: &H,
    payload: &EepSplitRequestPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(host, principal, RECORD_EEP_SPLIT_REQUEST, &payload.eep_id, json!(payload), None)
        .await
}

/// Signs an `eep-holdings-request` record as the holder. No envelope expiry.
pub(crate) async fn sign_holdings_request<H: AppHost>(
    host: &H,
    payload: &EepHoldingsRequestPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_HOLDINGS_REQUEST,
        &payload.issuer_did,
        json!(payload),
        None,
    )
    .await
}

/// Signs an `eep-decline` record as the issuer. No envelope expiry.
pub(crate) async fn sign_decline<H: AppHost>(
    host: &H,
    payload: &EepDeclinePayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(host, principal, RECORD_EEP_DECLINE, &payload.answers, json!(payload), None).await
}

/// Signs an `eep-endorsement` record as the old holder. Its envelope expiry
/// is the later of the EEP expiry and `valid_until_secs`.
pub(crate) async fn sign_endorsement<H: AppHost>(
    host: &H,
    payload: &EepEndorsementPayload,
    eep_expires_at_secs: u64,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_ENDORSEMENT,
        &payload.eep_id,
        json!(payload),
        Some(eep_expires_at_secs.max(payload.valid_until_secs)),
    )
    .await
}

/// Signs an `eep-reissue-request` record as the new holder or the old holder.
pub(crate) async fn sign_reissue_request<H: AppHost>(
    host: &H,
    payload: &EepReissueRequestPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(host, principal, RECORD_EEP_REISSUE_REQUEST, &payload.eep_id, json!(payload), None)
        .await
}

/// Signs an `eep-reissue-refusal` record as the issuer.
pub(crate) async fn sign_reissue_refusal<H: AppHost>(
    host: &H,
    payload: &EepReissueRefusalPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(host, principal, RECORD_EEP_REISSUE_REFUSAL, &payload.eep_id, json!(payload), None)
        .await
}

pub(crate) async fn sign_draft<H: AppHost>(
    host: &H,
    principal: Principal,
    record_type: &str,
    subject: &str,
    payload: Value,
    expires_at_secs: Option<u64>,
) -> Result<String, Response> {
    let version = match record_type {
        RECORD_EEP_ACKNOWLEDGEMENT => eep::EEP_ACKNOWLEDGEMENT_VERSION,
        RECORD_EEP_DEMAND => EEP_DEMAND_VERSION,
        RECORD_EEP_DECLINE => EEP_DECLINE_VERSION,
        RECORD_EEP_ENDORSEMENT => EEP_ENDORSEMENT_VERSION,
        RECORD_EEP_REISSUE_REQUEST => EEP_REISSUE_REQUEST_VERSION,
        RECORD_EEP_REISSUE_REFUSAL => EEP_REISSUE_REFUSAL_VERSION,
        _ => eep::EEP_VERSION,
    };
    let draft = RecordDraft {
        version,
        record_type: record_type.to_string(),
        subject: subject.to_string(),
        payload: payload.to_string(),
        expires_at_secs,
        supersedes: None,
    };
    AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// The wire word of a revocation status.
#[must_use]
pub(crate) fn revocation_word(status: record::RevocationStatus) -> String {
    match status {
        record::RevocationStatus::Good => "good",
        record::RevocationStatus::Unknown => "unknown",
    }
    .to_string()
}
