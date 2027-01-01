//! A's side of an EEP transfer: the local checks, the lock and the
//! endorsement, and the state the deal reads.

pub(crate) mod ask;
pub(crate) mod endorse;
pub(crate) mod lock;
pub(crate) mod state;
pub(crate) mod take;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, EepPayload,
        transfer::{EepEndorsementPayload, check_endorsement},
    },
    envelope::Response,
    method::{Reply, obligation::TransferCheckInput},
    record::{self, Envelope, VerifiedRecord, VerifyOptions},
    signing,
};

use super::{
    records, refused,
    store::{
        self, HELD, HeldRow, HolderDemandRow, HolderSplitRow, LockUse, RESTORE_LATEST_ID,
        RestoreRow, ReturningRow, SETTINGS, held_key,
    },
};

/// The version A's node checks before a quote, a lock or an endorsement.
pub(crate) struct Usable {
    pub(crate) held: HeldRow,
    pub(crate) payload: EepPayload,
    pub(crate) payload_record_id: String,
}

/// The fields a transfer check, lock or endorsement tests against A's state.
pub(crate) struct TransferWant<'a> {
    pub(crate) eep_id: &'a str,
    pub(crate) version: u32,
    pub(crate) eep_record: &'a str,
    pub(crate) issuer_did: &'a str,
    pub(crate) to_did: Option<&'a str>,
    pub(crate) refusals: &'a [String],
}

/// The shared rule of `transfer-check` and `transfer-lock`: A still holds the
/// live transferable version, no lock holds it, nothing else uses it, its
/// issuer has answered after a restore, and the quote names every refusal.
pub(crate) async fn usable_for_transfer<H: AppHost>(
    host: &H,
    want: &TransferWant<'_>,
    now: u64,
) -> Reply<Usable> {
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let row = store::get_row::<H, HeldRow>(host, HELD, &held_key(want.eep_id, want.version))
        .await
        .map_err(Response::internal_error)?
        .ok_or_else(|| refused("eep-not-held"))?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if !row.is_mine(&me) {
        return Err(refused("eep-not-held"));
    }
    if let Some(next) = want.version.checked_add(1)
        && store::get_row::<H, HeldRow>(host, HELD, &held_key(want.eep_id, next))
            .await
            .map_err(Response::internal_error)?
            .is_some()
    {
        return Err(refused("version-superseded"));
    }
    if row.status != "live" {
        return Err(refused("eep-not-held"));
    }
    if now >= row.expires_at_secs {
        return Err(refused("eep-expired"));
    }
    let env =
        Envelope::from_json(&row.envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let payload = eep::parse_payload(&env.payload).map_err(eep::EepError::into_response)?;
    let record_id = env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    if record_id != want.eep_record
        || payload.issuer_did != want.issuer_did
        || payload.holder_did != me
    {
        return Err(refused("eep-not-held"));
    }
    if !payload.transferable {
        return Err(refused("eep-not-transferable"));
    }
    if let Some(to_did) = want.to_did
        && (to_did == &me || to_did == &payload.issuer_did || to_did == &payload.holder_did)
    {
        return Err(refused("eep-transfer-party"));
    }
    if lock::holds(host, want.eep_id, want.version).await? {
        return Err(refused("eep-being-passed"));
    }
    if in_use(host, want.eep_id, want.version, now).await? {
        return Err(refused("eep-in-use"));
    }
    if ask_issuer_first(host, &row, want.eep_id, want.version, now).await? {
        return Err(refused("ask-issuer-first"));
    }
    let known_refusals = lock::refusals_for_version(host, want.eep_id, want.version).await?;
    for id in &known_refusals {
        if !want.refusals.iter().any(|r| r == id) {
            return Err(refused("quote-misses-refusal"));
        }
    }
    Ok(Usable { held: row, payload, payload_record_id: record_id })
}

/// True while an open demand, open split request or unfinished return uses
/// this version.
async fn in_use<H: AppHost>(host: &H, eep_id: &str, version: u32, now: u64) -> Reply<bool> {
    let filter = Some(json!({ "eep_id": eep_id }).to_string());
    let demands: Vec<HolderDemandRow> =
        syneroym_roym_core::paging::filter_map(host, HELD, filter.clone(), |r| {
            if !r.id.starts_with("demand:") {
                return None;
            }
            serde_json::from_slice(&r.payload).ok()
        })
        .await
        .map_err(Response::internal_error)?;
    if demands.into_iter().any(|d| {
        d.version == version
            && d.answer.is_none()
            && matches!(d.send.state.as_str(), "sent" | "pending" | "deposited" | "delivered")
            && now < d.answer_by_secs
    }) {
        return Ok(true);
    }
    let splits: Vec<HolderSplitRow> =
        syneroym_roym_core::paging::filter_map(host, HELD, filter, |r| {
            if !r.id.starts_with("split:") {
                return None;
            }
            serde_json::from_slice(&r.payload).ok()
        })
        .await
        .map_err(Response::internal_error)?;
    if splits.into_iter().any(|s| s.version == version && s.answer.is_none()) {
        return Ok(true);
    }
    let returning = returning_rows_for(host, eep_id, version).await?;
    Ok(returning.iter().any(|(_, row)| now < row.quote_expires_at_secs.saturating_add(30 * 86_400)))
}

async fn returning_rows_for<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<Vec<(String, ReturningRow)>> {
    let prefix = format!("returning:{eep_id}:{version}:");
    syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with(&prefix) {
            return None;
        }
        let row: ReturningRow = serde_json::from_slice(&r.payload).ok()?;
        Some((r.id, row))
    })
    .await
    .map_err(Response::internal_error)
}

/// After a known restore, A may not pass an old version before asking its
/// issuer, and an earlier endorsement that ended by its date with no answer
/// also needs the issuer's word first.
async fn ask_issuer_first<H: AppHost>(
    host: &H,
    row: &HeldRow,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Reply<bool> {
    let restore = store::get_row::<H, RestoreRow>(host, SETTINGS, RESTORE_LATEST_ID)
        .await
        .map_err(Response::internal_error)?;
    if let Some(restore) = restore {
        let env = Envelope::from_json(&row.envelope).ok();
        let issued_at = env.map_or(0, |e| e.issued_at_secs);
        if issued_at <= restore.backup_at_secs {
            let key = format!("asked:{eep_id}:{version}");
            let asked_at = store::get_row::<H, AskedRow>(host, HELD, &key)
                .await
                .map_err(Response::internal_error)?
                .map(|a| a.at_secs);
            if asked_at.is_none_or(|at| at <= restore.restored_at_secs) {
                return Ok(true);
            }
        }
    }
    let uses: Vec<LockUse> = syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("lockuse:") {
            return None;
        }
        serde_json::from_slice(&r.payload).ok()
    })
    .await
    .map_err(Response::internal_error)?;
    let _ = uses;
    let prefix = format!("lockuse:{eep_id}:{version}:");
    let rows: Vec<(String, LockUse)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            if !r.id.starts_with(&prefix) {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    for (id, use_row) in rows {
        if let LockUse::Endorsed { valid_until_secs, .. } = use_row {
            let round = id.rsplit(':').next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            let answered = store::get_row::<H, crate::app::store::LockAnswerRow>(
                host,
                HELD,
                &crate::app::store::lockanswer_key(eep_id, version, round),
            )
            .await
            .map_err(Response::internal_error)?
            .is_some();
            if !answered
                && now >= valid_until_secs.saturating_add(eep::transfer::ENDORSEMENT_GRACE_SECS)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AskedRow {
    pub at_secs: u64,
}

pub(crate) async fn transfer_check<H: AppHost>(
    host: &H,
    input: TransferCheckInput,
) -> Reply<syneroym_roym_core::method::obligation::TransferCheckOutput> {
    use syneroym_roym_core::method::obligation::{TransferCheckOutput, TransferSide};
    let now = syneroym_roym_core::clock::now_secs();
    match input.side {
        TransferSide::Giver => {
            let want = TransferWant {
                eep_id: &input.terms.eep_id,
                version: input.terms.version,
                eep_record: &input.terms.eep_record,
                issuer_did: &input.terms.issuer_did,
                to_did: None,
                refusals: &input.terms.refusals,
            };
            let usable = usable_for_transfer(host, &want, now).await?;
            let mailbox = store::get_row::<H, store::MailboxOfRow>(
                host,
                HELD,
                &store::mailbox_of_key(&input.terms.issuer_did),
            )
            .await
            .map_err(Response::internal_error)?
            .map(|m| m.value);
            Ok(TransferCheckOutput {
                issuer_mailbox: mailbox,
                expires_at_secs: usable.held.expires_at_secs,
                home_exchange: usable.payload.home_exchange,
                revocation: usable.held.revocation,
            })
        }
        TransferSide::Receiver => check_receiver_side(host, &input, now).await,
    }
}

async fn check_receiver_side<H: AppHost>(
    host: &H,
    input: &TransferCheckInput,
    now: u64,
) -> Reply<syneroym_roym_core::method::obligation::TransferCheckOutput> {
    use syneroym_roym_core::method::obligation::TransferCheckOutput;
    let (verified, payload) = records::verify_eep(host, &input.terms.version_envelope, now).await?;
    if payload.version != input.terms.version
        || payload.eep_id != input.terms.eep_id
        || verified.record_id != input.terms.eep_record
    {
        return Err(refused("eep-terms-mismatch"));
    }
    if payload.issuer_did != input.terms.issuer_did
        || payload.holder_did != input.giver_did
        || payload.currency != input.currency
        || input.terms.face_value_minor <= 0
        || input.terms.face_value_minor > payload.face_value_minor
    {
        return Err(refused("eep-terms-mismatch"));
    }
    if payload.expires_at_secs <= now {
        return Err(refused("eep-expired"));
    }
    if !payload.transferable {
        return Err(refused("eep-not-transferable"));
    }
    check_refusal_envelopes(
        host,
        &input.terms.refusals,
        &input.terms.eep_id,
        input.terms.version,
        &input.terms.eep_record,
        &input.terms.issuer_did,
        now,
    )
    .await?;
    let mailbox = store::get_row::<H, store::MailboxOfRow>(
        host,
        HELD,
        &store::mailbox_of_key(&input.terms.issuer_did),
    )
    .await
    .map_err(Response::internal_error)?
    .map(|m| m.value);
    Ok(TransferCheckOutput {
        issuer_mailbox: mailbox,
        expires_at_secs: payload.expires_at_secs,
        home_exchange: payload.home_exchange,
        revocation: records::revocation_word(verified.revocation_status),
    })
}

/// Checks that each refusal is another issuer-signed refusal of this version
/// for another endorsement.
pub(crate) async fn check_refusal_envelopes<H: AppHost>(
    host: &H,
    refusals: &[String],
    eep_id: &str,
    version: u32,
    eep_record: &str,
    issuer_did: &str,
    now: u64,
) -> Reply<()> {
    if refusals.len() > eep::transfer::MAX_AFTER_REFUSALS {
        return Err(refused("eep-invalid"));
    }
    for text in refusals {
        let verified =
            records::verify_with_revocations(host, text, now, &[issuer_did, issuer_did]).await?;
        if verified.record_type != record::RECORD_EEP_REISSUE_REFUSAL
            || verified.issuer != issuer_did
        {
            return Err(refused("eep-invalid"));
        }
        let p: eep::transfer::EepReissueRefusalPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
        eep::transfer::check_refusal(&p, &verified).map_err(eep::EepError::into_response)?;
        if p.eep_id != eep_id
            || p.version != version
            || p.eep_record != eep_record
            || p.issuer_did != issuer_did
            || p.endorsement.is_none()
        {
            return Err(refused("eep-invalid"));
        }
        let one_endorsement = match p.reason {
            eep::transfer::RefusalReason::EepExpired
            | eep::transfer::RefusalReason::EndorsementEnded
            | eep::transfer::RefusalReason::VersionUnknown => true,
            eep::transfer::RefusalReason::EepClaimed => {
                matches!(p.used_by, Some(eep::transfer::UsedBy::Agreement { .. }))
            }
            _ => false,
        };
        if !one_endorsement {
            return Err(refused("eep-invalid"));
        }
    }
    Ok(())
}

/// The record id of an envelope string, or `eep-invalid`.
pub(crate) fn record_id_of(text: &str) -> Reply<String> {
    Envelope::from_json(text)
        .ok()
        .and_then(|env| env.record_id().ok())
        .ok_or_else(|| refused("eep-invalid"))
}

pub(crate) fn verify_endorsement_fields(
    p: &EepEndorsementPayload,
    env: &VerifiedRecord,
    version: &VerifiedRecord,
) -> Result<(), Response> {
    check_endorsement(p, env, version).map_err(eep::EepError::into_response)
}

/// Verifies one endorsement envelope against a verified version.
pub(crate) fn verify_signed(text: &str) -> Reply<VerifiedRecord> {
    let env = Envelope::from_json(text).map_err(|e| Response::internal_error(e.to_string()))?;
    record::verify(&env, &VerifyOptions::new(env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// `eep.double-spend-proof`: verifies the records and checks the proof.
pub(crate) async fn proof<H: AppHost>(
    host: &H,
    input: syneroym_roym_core::method::obligation::DoubleSpendProofInput,
) -> Reply<syneroym_roym_core::method::obligation::DoubleSpendProofOutput> {
    let now = syneroym_roym_core::clock::now_secs();
    let a = verify_any(host, &input.a, now).await?;
    let b = verify_any(host, &input.b, now).await?;
    let mut refusals = Vec::new();
    for text in &input.refusals {
        refusals.push((text.as_str(), verify_any(host, text, now).await?));
    }
    let used = match &input.used {
        Some(text) => Some((text.as_str(), verify_any(host, text, now).await?)),
        None => None,
    };
    let signed_a = syneroym_roym_core::eep::double_spend::Signed { envelope: &input.a, record: &a };
    let signed_b = syneroym_roym_core::eep::double_spend::Signed { envelope: &input.b, record: &b };
    let refusal_refs: Vec<syneroym_roym_core::eep::double_spend::Signed<'_>> = refusals
        .iter()
        .map(|(text, record)| syneroym_roym_core::eep::double_spend::Signed {
            envelope: text,
            record,
        })
        .collect();
    let used_ref = used.as_ref().map(|(text, record)| {
        syneroym_roym_core::eep::double_spend::Signed { envelope: text, record }
    });
    match syneroym_roym_core::eep::double_spend::double_spend(
        &signed_a,
        &signed_b,
        &refusal_refs,
        used_ref.as_ref(),
    ) {
        Ok(()) => Ok(syneroym_roym_core::method::obligation::DoubleSpendProofOutput {
            proof: true,
            code: None,
        }),
        Err(e) => Ok(syneroym_roym_core::method::obligation::DoubleSpendProofOutput {
            proof: false,
            code: Some(e.code().to_string()),
        }),
    }
}

async fn verify_any<H: AppHost>(host: &H, text: &str, now: u64) -> Reply<record::VerifiedRecord> {
    let masters = records::masters_of(text);
    let refs: Vec<&str> = masters.iter().map(String::as_str).collect();
    records::verify_with_revocations(host, text, now, &refs).await
}
