//! The issuer's side of a transfer: admission, decision, signing and
//! refusals. Only the drive signs; the wire handler stores the facts.

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self, EepPayload,
        transfer::{
            EepEndorsementPayload, EepReissueRefusalPayload, EepReissueRequestPayload,
            MAX_AFTER_REFUSALS, UsedBy, check_endorsement, check_refusal, check_reissue_request,
        },
    },
    envelope::{Request, Response},
    image,
    method::{
        Reply,
        obligation::{ReissueInput, WireOk},
    },
    record::{self, Envelope, VerifiedRecord},
    services, signing,
};

use super::{
    catch_up::{self, CatchUp},
    claim, fork, limits, records, refused,
    store::{self, AnswerRow, ClaimPurpose, ClaimRow, EEPS, answer_key, claim_key},
    wire, wire_request,
};

pub(crate) mod decide;
pub(crate) mod rows;

/// The verified shape of one reissue request, before any state is read.
pub(crate) struct Shape {
    pub(crate) request: EepReissueRequestPayload,
    pub(crate) request_v: VerifiedRecord,
    pub(crate) request_text: String,
    pub(crate) endorsement: EepEndorsementPayload,
    pub(crate) endorsement_v: VerifiedRecord,
    pub(crate) endorsement_text: String,
    pub(crate) version: EepPayload,
    pub(crate) version_v: VerifiedRecord,
    pub(crate) version_text: String,
    pub(crate) mailbox_time: Option<(String, u64)>,
    pub(crate) mailbox_proof: Option<(String, u64, String)>,
}

pub(crate) struct Admitted {
    pub(crate) shape: Shape,
    pub(crate) arrived_at_secs: u64,
    pub(crate) latest: Option<u32>,
    pub(crate) forked: bool,
}

enum AdmitFail {
    Junk(&'static str),
    Reply(Response),
}

/// `obligation.reissue`: admits a reissue request and stores the decision's
/// facts. A wire call never signs in the person's name.
pub(crate) async fn receive<H: AppHost>(host: &H, input: ReissueInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;

    let shape = match admit_shape(host, &input, &me, now).await {
        Ok(shape) => shape,
        Err(AdmitFail::Junk(code)) => return wire::junk(host, now, code).await,
        Err(AdmitFail::Reply(resp)) => return Err(resp),
    };

    // Step 2: repeat.
    if let Some(answer) =
        store::get_row::<H, AnswerRow>(host, EEPS, &answer_key(&shape.endorsement_v.record_id))
            .await
            .map_err(Response::internal_error)?
    {
        rows::send_answer_again(host, &answer, &shape, now).await?;
        return Ok(WireOk {});
    }

    let admitted = match finish_admission(host, shape, now).await {
        Ok(admitted) => admitted,
        Err(AdmitFail::Junk(code)) => return wire::junk(host, now, code).await,
        Err(AdmitFail::Reply(resp)) => return Err(resp),
    };

    let mut counted_reissue = false;
    for attempt in 0..3 {
        let decision = decide_from_rows(host, &admitted, now).await?;
        match decision {
            decide::Decision::SendAgain => {
                rows::send_again_from_version(host, &admitted, now).await?;
                return Ok(WireOk {});
            }
            decide::Decision::RetryLater => return Err(refused("retry-later")),
            decide::Decision::Late => {
                rows::store_late(host, &admitted, now).await?;
                return Ok(WireOk {});
            }
            decide::Decision::RefuseVersion { reason, used_by } => {
                if rows::store_refusal_row(host, &admitted, reason, used_by, now).await? {
                    return Ok(WireOk {});
                }
                if attempt == 2 {
                    return Err(refused("retry-later"));
                }
            }
            decide::Decision::RefuseEndorsement { reason, used_by } => {
                if limits::take_refusal_day(
                    host,
                    &admitted.shape.endorsement.eep_id,
                    admitted.shape.endorsement.version,
                    now,
                )
                .await
                .is_err()
                {
                    return Err(refused("retry-later"));
                }
                if rows::store_answer_refusal(host, &admitted, reason, used_by, now).await? {
                    return Ok(WireOk {});
                }
                if attempt == 2 {
                    return Err(refused("retry-later"));
                }
            }
            decide::Decision::Reissue { round } => {
                if !counted_reissue {
                    if limits::take_reissue_day(host, &admitted.shape.endorsement.eep_id, now)
                        .await
                        .is_err()
                    {
                        return Err(refused("retry-later"));
                    }
                    counted_reissue = true;
                }
                match rows::store_pending_reissue(host, &admitted, round, now).await? {
                    true => return Ok(WireOk {}),
                    false => {
                        if attempt == 2 {
                            return Err(refused("retry-later"));
                        }
                    }
                }
            }
        }
    }
    Err(refused("retry-later"))
}

async fn admit_shape<H: AppHost>(
    host: &H,
    input: &ReissueInput,
    me: &str,
    now: u64,
) -> Result<Shape, AdmitFail> {
    let req_env =
        Envelope::from_json(&input.request).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if req_env.record_type != record::RECORD_EEP_REISSUE_REQUEST {
        return Err(AdmitFail::Junk("eep-invalid"));
    }
    let request_id = req_env.record_id().map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let end_env =
        Envelope::from_json(&input.endorsement).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if end_env.record_type != record::RECORD_EEP_ENDORSEMENT {
        return Err(AdmitFail::Junk("eep-invalid"));
    }
    let endorsement_id = end_env.record_id().map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let end_hint: EepEndorsementPayload = serde_json::from_value(end_env.payload.clone())
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let ver_env =
        Envelope::from_json(&input.version).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if ver_env.record_type != record::RECORD_EEP {
        return Err(AdmitFail::Junk("eep-invalid"));
    }

    // Step 1: shape and signatures. An unreadable anchor answers retry-later.
    let req_set = records::load_revocations_strict(host, &[&req_env.issuer], now)
        .await
        .map_err(AdmitFail::Reply)?;
    let request_v = records::verify_with_set(&input.request, now, &req_set, &[])
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let request: EepReissueRequestPayload = serde_json::from_value(request_v.payload.clone())
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if request.endorsement != endorsement_id {
        return Err(AdmitFail::Junk("eep-invalid"));
    }

    let verified =
        verify_the_rest(host, input, me, now, &request_v, &request_id, &end_hint, &endorsement_id)
            .await?;
    check_shape_refusals(host, me, &verified.endorsement, &endorsement_id, &input.refusals, now)
        .await
        .map_err(|fail| match fail {
            ShapeRefusalFail::Junk => AdmitFail::Junk("eep-invalid"),
            ShapeRefusalFail::Reply(resp) => AdmitFail::Reply(resp),
        })?;
    Ok(Shape {
        request,
        request_v,
        request_text: input.request.clone(),
        endorsement: verified.endorsement,
        endorsement_v: verified.endorsement_v,
        endorsement_text: input.endorsement.clone(),
        version: verified.version,
        version_v: verified.version_v,
        version_text: input.version.clone(),
        mailbox_time: verified.delivery.map(|d| (d.mailbox, d.stored_at_secs)),
        mailbox_proof: verified.mailbox_proof,
    })
}

struct VerifiedRest {
    endorsement: EepEndorsementPayload,
    endorsement_v: VerifiedRecord,
    version: EepPayload,
    version_v: VerifiedRecord,
    delivery: Option<admit::Delivery>,
    mailbox_proof: Option<(String, u64, String)>,
}

#[expect(clippy::too_many_arguments, reason = "admission reads the call's verified pieces")]
async fn verify_the_rest<H: AppHost>(
    host: &H,
    input: &ReissueInput,
    me: &str,
    now: u64,
    request_v: &VerifiedRecord,
    request_id: &str,
    end_hint: &EepEndorsementPayload,
    endorsement_id: &str,
) -> Result<VerifiedRest, AdmitFail> {
    let end_set = records::load_revocations_strict(
        host,
        &[&end_hint.from_did, &end_hint.to_did, &end_hint.issuer_did],
        now,
    )
    .await
    .map_err(AdmitFail::Reply)?;

    let ver_env =
        Envelope::from_json(&input.version).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let ver_hint =
        eep::parse_payload(&ver_env.payload).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let ver_set =
        records::load_revocations_strict(host, &[&ver_hint.issuer_did, &ver_hint.holder_did], now)
            .await
            .map_err(AdmitFail::Reply)?;
    let version_v = records::verify_with_set(&input.version, now, &ver_set, &[])
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let version: EepPayload =
        eep::parse_payload(&version_v.payload).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    eep::check_payload(&version, &version_v).map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if version.issuer_did != me {
        return Err(AdmitFail::Junk("eep-invalid"));
    }

    let delivery = admit::delivery(host).await;
    let mut countersigns = Vec::new();
    if request_v.issuer != end_hint.from_did
        && let Some(c) = record::Countersign::from_verified(request_v, endorsement_id)
    {
        countersigns.push(c);
    }
    if let Some(d) = &delivery
        && let Some(c) = record::Countersign::from_deposit(
            endorsement_id,
            &d.mailbox,
            d.stored_at_secs,
            "mailbox-delivery",
            true,
        )
    {
        countersigns.push(c);
    }
    let mut mailbox_proof = None;
    if let Some(proof) = &input.first_deposit {
        let interface = services::OBLIGATION.interface.to_string();
        if let Ok(checked) = host.check_deposit_proof(proof.clone(), interface).await
            && checked.destination == version.issuer_address
            && proof_time_in_time(checked.stored_at_secs, &input.endorsement, request_v)
            && proof_matches(&checked.request, request_id, endorsement_id)
        {
            let proof_id = format!("sha256:{}", image::sha256_hex(proof.as_bytes()));
            if let Some(c) = record::Countersign::from_deposit(
                endorsement_id,
                &checked.mailbox,
                checked.stored_at_secs,
                &proof_id,
                true,
            ) {
                countersigns.push(c);
            }
            mailbox_proof = Some((checked.mailbox, checked.stored_at_secs, proof_id));
        }
    }
    let endorsement_v = records::verify_with_set(&input.endorsement, now, &end_set, &countersigns)
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let endorsement: EepEndorsementPayload = serde_json::from_value(endorsement_v.payload.clone())
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    if endorsement.issuer_did != me {
        return Err(AdmitFail::Junk("eep-invalid"));
    }
    check_endorsement(&endorsement, &endorsement_v, &version_v)
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    let request: EepReissueRequestPayload = serde_json::from_value(request_v.payload.clone())
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;
    check_reissue_request(&request, request_v, &endorsement_v)
        .map_err(|_| AdmitFail::Junk("eep-invalid"))?;

    Ok(VerifiedRest { endorsement, endorsement_v, version, version_v, delivery, mailbox_proof })
}

enum ShapeRefusalFail {
    Junk,
    Reply(Response),
}

async fn check_shape_refusals<H: AppHost>(
    host: &H,
    me: &str,
    endorsement: &EepEndorsementPayload,
    endorsement_id: &str,
    refusals: &[String],
    now: u64,
) -> Result<(), ShapeRefusalFail> {
    if refusals.len() != endorsement.after_refusals.len()
        || endorsement.after_refusals.len() > MAX_AFTER_REFUSALS
    {
        return Err(ShapeRefusalFail::Junk);
    }
    let mut ids = Vec::new();
    for text in refusals {
        let env = Envelope::from_json(text).map_err(|_| ShapeRefusalFail::Junk)?;
        if env.record_type != record::RECORD_EEP_REISSUE_REFUSAL || env.issuer != me {
            return Err(ShapeRefusalFail::Junk);
        }
        let set = records::load_revocations_strict(host, &[me, &endorsement.from_did], now)
            .await
            .map_err(ShapeRefusalFail::Reply)?;
        let verified =
            records::verify_with_set(text, now, &set, &[]).map_err(|_| ShapeRefusalFail::Junk)?;
        let p: EepReissueRefusalPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| ShapeRefusalFail::Junk)?;
        check_refusal(&p, &verified).map_err(|_| ShapeRefusalFail::Junk)?;
        if p.eep_id != endorsement.eep_id
            || p.version != endorsement.version
            || p.eep_record != endorsement.eep_record
            || p.issuer_did != me
            || p.holder_did != endorsement.from_did
        {
            return Err(ShapeRefusalFail::Junk);
        }
        let one_endorsement = match p.reason {
            eep::transfer::RefusalReason::EepExpired
            | eep::transfer::RefusalReason::EndorsementEnded
            | eep::transfer::RefusalReason::VersionUnknown => true,
            eep::transfer::RefusalReason::EepClaimed => {
                matches!(p.used_by, Some(UsedBy::Agreement { .. }))
            }
            _ => false,
        };
        if !one_endorsement
            || p.endorsement.as_deref() == Some(endorsement_id)
            || p.endorsement.is_none()
            || !endorsement.after_refusals.iter().any(|r| r == &verified.record_id)
            || ids.iter().any(|id| id == &verified.record_id)
        {
            return Err(ShapeRefusalFail::Junk);
        }
        ids.push(verified.record_id);
    }
    let mut sorted_ids = ids;
    sorted_ids.sort();
    let mut expected = endorsement.after_refusals.clone();
    expected.sort();
    if sorted_ids != expected {
        return Err(ShapeRefusalFail::Junk);
    }
    Ok(())
}

fn proof_time_in_time(
    stored_at_secs: u64,
    endorsement_json: &str,
    request_v: &VerifiedRecord,
) -> bool {
    let endorsement_issued =
        Envelope::from_json(endorsement_json).map_or(u64::MAX, |env| env.issued_at_secs);
    let floor = endorsement_issued.max(request_v.issued_at_secs);
    stored_at_secs.saturating_add(eep::MAX_ISSUE_CLOCK_GAP_SECS) >= floor
}

fn proof_matches(request_json: &str, request_id: &str, endorsement_id: &str) -> bool {
    let Ok(request) = serde_json::from_str::<Request>(request_json) else {
        return false;
    };
    if request.method != "obligation.reissue" {
        return false;
    }
    let params = &request.params;
    let request_ok = params.get("request").and_then(Value::as_str).is_some_and(|text| {
        Envelope::from_json(text).ok().and_then(|e| e.record_id().ok()).as_deref()
            == Some(request_id)
    });
    let endorsement_ok = params.get("endorsement").and_then(Value::as_str).is_some_and(|text| {
        Envelope::from_json(text).ok().and_then(|e| e.record_id().ok()).as_deref()
            == Some(endorsement_id)
    });
    request_ok && endorsement_ok
}

async fn finish_admission<H: AppHost>(
    host: &H,
    shape: Shape,
    now: u64,
) -> Result<Admitted, AdmitFail> {
    let eep_id = &shape.endorsement.eep_id;
    let version = shape.endorsement.version;
    let mut versions = wire_request::load_versions(host, eep_id).await.map_err(AdmitFail::Reply)?;
    versions.sort_by_key(|v| v.version);
    if versions.last().is_none_or(|latest| version > latest.version) {
        match catch_up::try_catch_up(host, &shape.version_text, now)
            .await
            .map_err(AdmitFail::Reply)?
        {
            CatchUp::Accepted => {
                versions =
                    wire_request::load_versions(host, eep_id).await.map_err(AdmitFail::Reply)?;
            }
            CatchUp::RetryLater => {
                return Err(AdmitFail::Reply(refused("retry-later")));
            }
            CatchUp::NotNewer | CatchUp::Refused => {}
        }
    }
    if versions.is_empty() {
        return Err(AdmitFail::Junk("eep-unknown"));
    }
    let mut forked = false;
    if let Some(stored) = versions.iter().find(|v| v.version == version)
        && stored.status != "live"
    {
        return Err(AdmitFail::Junk("eep-invalid"));
    }
    if let Some(stored) = versions.iter().find(|v| v.version == version)
        && stored.envelope != shape.version_text
    {
        let _ = fork::check_issuer_fork_verified(
            host,
            &shape.version_v,
            &shape.version,
            &shape.version_text,
            now,
        )
        .await
        .map_err(AdmitFail::Reply)?;
        forked = true;
    }
    let latest = versions.iter().map(|v| v.version).max();
    let mut arrived = shape.mailbox_time.as_ref().map_or(now, |(_, at)| *at);
    if let Some((_, at, _)) = &shape.mailbox_proof {
        arrived = arrived.min(*at);
    }
    Ok(Admitted { shape, arrived_at_secs: arrived, latest, forked })
}

pub(crate) async fn decide_from_rows<H: AppHost>(
    host: &H,
    a: &Admitted,
    now: u64,
) -> Reply<decide::Decision> {
    let eep_id = &a.shape.endorsement.eep_id;
    let version = a.shape.endorsement.version;
    let version_rows = wire_request::load_versions(host, eep_id).await?;
    let next_row = version_rows.iter().find(|v| v.version == version + 1);
    let next = match next_row {
        Some(row) => {
            let env = Envelope::from_json(&row.envelope).ok();
            let payload = env.as_ref().and_then(|e| eep::parse_payload(&e.payload).ok());
            let record_id = env.as_ref().and_then(|e| e.record_id().ok()).unwrap_or_default();
            payload.map(|p| {
                let endorsement = match &p.cause {
                    eep::Cause::Transferred { endorsement } => Some(endorsement.clone()),
                    eep::Cause::Split { endorsement, .. } => endorsement.clone(),
                    _ => None,
                };
                decide::NextVersion { endorsement, record_id }
            })
        }
        None => None,
    };
    let (round_no, holds) = claim::newest_round(host, eep_id, version).await?;
    let round = if holds {
        match store::get_row::<H, ClaimRow>(host, EEPS, &claim_key(eep_id, version, round_no))
            .await
            .map_err(Response::internal_error)?
        {
            Some(row) if row.purpose == ClaimPurpose::Return => {
                decide::RoundState::Return { agreement: row.agreement }
            }
            Some(_) => decide::RoundState::Other,
            None => decide::RoundState::Free { next: round_no.saturating_add(1) },
        }
    } else {
        decide::RoundState::Free { next: round_no.saturating_add(1) }
    };
    let facts = decide::ReissueFacts {
        endorsement_id: &a.shape.endorsement_v.record_id,
        version,
        latest: a.latest,
        forked: a.forked,
        next,
        round,
        transferable: a.shape.version.transferable,
        valid_until_secs: a.shape.endorsement.valid_until_secs,
        expires_at_secs: a.shape.version.expires_at_secs,
        arrived_at_secs: a.arrived_at_secs,
        now,
    };
    Ok(decide::decide(&facts))
}

#[cfg(test)]
mod tests;
