use std::collections::BTreeMap;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self, EepPayload,
        requests::{
            DeclineCode, EepDeclinePayload, EepDemandPayload, PriceCheck, check_demand,
            issuer_demand_state,
        },
    },
    envelope::Response,
    intent::{IntentKind, IntentStatus},
    method::{
        Reply, call_sibling,
        catalog::IntentGetOutput,
        obligation::{
            DemandAnswerView, DemandAnsweredInput, DemandGetOutput, DemandInput, IssuerDemandItem,
            WireOk,
        },
    },
    paging,
    record::{self, Envelope, RECORD_EEP, RECORD_EEP_DEMAND, VerifyOptions},
    services, signing,
};

use super::{
    super::{
        catch_up::{self, CatchUp},
        claim, limits, records,
        store::{
            self, DeclineRow, DemandAnswer, EEPS, IssuerDemandRow, VersionRow, decline_key,
            issuer_demand_key,
        },
        wire,
    },
    decline,
};
use crate::app::{refused, views};

struct ParsedDemand {
    demand_record_id: String,
}

fn peek_demand(input: &DemandInput) -> Option<ParsedDemand> {
    let demand_env = Envelope::from_json(&input.demand).ok()?;
    let ver_env = Envelope::from_json(&input.version).ok()?;
    if demand_env.record_type != RECORD_EEP_DEMAND || ver_env.record_type != RECORD_EEP {
        return None;
    }
    let eep_id = demand_env.payload.get("eep_id")?.as_str()?;
    let _version = u32::try_from(demand_env.payload.get("version")?.as_u64()?).ok()?;
    let eep_record = demand_env.payload.get("eep_record")?.as_str()?;
    if eep_id.is_empty() || !eep_record.starts_with("rec_") {
        return None;
    }
    let demand_record_id = demand_env.record_id().ok()?;
    Some(ParsedDemand { demand_record_id })
}

struct PureVerified {
    demand_v: record::VerifiedRecord,
    demand_payload: EepDemandPayload,
    ver_payload: EepPayload,
}

fn verify_pure(input: &DemandInput, me: &str, now: u64) -> Result<PureVerified, &'static str> {
    let opts = VerifyOptions::new(now).allowing_expired();
    let demand_v = record::verify_json(&input.demand, &opts).map_err(|_| "eep-invalid")?;
    let ver_v = record::verify_json(&input.version, &opts).map_err(|_| "eep-invalid")?;
    let ver_payload = eep::parse_payload(&ver_v.payload).map_err(|_| "eep-invalid")?;
    eep::check_payload(&ver_payload, &ver_v).map_err(|_| "eep-invalid")?;
    if ver_payload.issuer_did != me {
        return Err("eep-invalid");
    }
    let demand_payload: EepDemandPayload =
        serde_json::from_value(demand_v.payload.clone()).map_err(|_| "eep-invalid")?;
    check_demand(&demand_payload, &demand_v).map_err(|_| "eep-invalid")?;
    if demand_payload.issuer_did != me
        || demand_payload.eep_record != ver_v.record_id
        || demand_payload.eep_id != ver_payload.eep_id
        || demand_payload.version != ver_payload.version
    {
        return Err("eep-invalid");
    }
    if demand_v.issuer != ver_payload.holder_did {
        return Err("not-holder");
    }
    Ok(PureVerified { demand_v, demand_payload, ver_payload })
}

/// `obligation.demand`: receives a holder's demand on the issuer's node in the
/// strict check order (cheap shape -> repeat -> pure verify -> known EEP ->
/// revocations -> version/reached_at -> coded checks -> open demand -> store).
pub(crate) async fn receive_demand<H: AppHost>(host: &H, input: DemandInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let Some(peeked) = peek_demand(&input) else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;

    if store::get_row::<H, IssuerDemandRow>(
        host,
        EEPS,
        &issuer_demand_key(&peeked.demand_record_id),
    )
    .await
    .map_err(Response::internal_error)?
    .is_some()
        || store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(&peeked.demand_record_id))
            .await
            .map_err(Response::internal_error)?
            .is_some()
    {
        return Ok(WireOk {});
    }

    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let pure = match verify_pure(&input, &me, now) {
        Ok(pure) => pure,
        Err(code) => return wire::junk(host, now, code).await,
    };

    let mut versions = load_versions(host, &pure.demand_payload.eep_id).await?;
    versions.sort_by_key(|row| row.version);
    if versions.last().is_none_or(|latest| pure.demand_payload.version > latest.version) {
        match catch_up::try_catch_up(host, &input.version, now).await? {
            CatchUp::Accepted => {
                versions = load_versions(host, &pure.demand_payload.eep_id).await?;
                versions.sort_by_key(|row| row.version);
            }
            CatchUp::RetryLater => return Err(refused("retry-later")),
            CatchUp::NotNewer | CatchUp::Refused => {}
        }
    }
    let Some(latest) = versions.last() else {
        return wire::junk(host, now, "eep-unknown").await;
    };

    if let Err(code) = verify_revocations_and_stored(host, &input, &pure, &versions, now).await? {
        return wire::junk(host, now, code).await;
    }
    let delivery = admit::delivery(host).await;
    let reached_at = delivery.as_ref().map_or(now, |d| d.stored_at_secs);
    let via_mailbox = delivery.map(|d| d.mailbox);

    if let Some(code) = coded_failure(host, latest, &pure.demand_payload, reached_at).await? {
        limits::take_decline_day(
            host,
            &pure.demand_payload.eep_id,
            pure.demand_payload.version,
            now,
        )
        .await?;
        decline::store_and_queue(
            host,
            &pure.demand_v.record_id,
            &pure.demand_v.issuer,
            &pure.demand_payload,
            Some(code),
            None,
            now,
        )
        .await?;
        return Ok(WireOk {});
    }

    if has_open_issuer_demand(host, &pure.demand_payload.eep_id, pure.demand_payload.version, now)
        .await?
    {
        return Ok(WireOk {});
    }

    store_received_demand(host, pure, input, reached_at, via_mailbox).await?;
    Ok(WireOk {})
}

async fn load_versions<H: AppHost>(host: &H, eep_id: &str) -> Reply<Vec<VersionRow>> {
    paging::filter_map(host, EEPS, Some(json!({ "eep_id": eep_id }).to_string()), |row| {
        if !row.id.starts_with("ver:") {
            return None;
        }
        serde_json::from_slice(&row.payload).ok()
    })
    .await
    .map_err(Response::internal_error)
}

async fn verify_revocations_and_stored<H: AppHost>(
    host: &H,
    input: &DemandInput,
    pure: &PureVerified,
    versions: &[VersionRow],
    now: u64,
) -> Reply<Result<(), &'static str>> {
    // Revocations are checked only after confirming this node issued the EEP.
    if records::verify_eep(host, &input.version, now).await.is_err() {
        return Ok(Err("eep-invalid"));
    }
    if records::verify_with_revocations(
        host,
        &input.demand,
        now,
        &[&pure.ver_payload.holder_did, &pure.ver_payload.issuer_did],
    )
    .await
    .is_err()
    {
        return Ok(Err("eep-invalid"));
    }
    if let Some(stored) = versions.iter().find(|v| v.version == pure.demand_payload.version)
        && stored.envelope != input.version
    {
        return Ok(Err("eep-invalid"));
    }
    Ok(Ok(()))
}

async fn store_received_demand<H: AppHost>(
    host: &H,
    pure: PureVerified,
    input: DemandInput,
    reached_at: u64,
    via_mailbox: Option<String>,
) -> Reply<()> {
    let dmd = IssuerDemandRow {
        kind: "demand".to_string(),
        envelope: input.demand,
        version_envelope: input.version,
        eep_id: pure.demand_payload.eep_id,
        version: pure.demand_payload.version,
        holder_did: pure.demand_v.issuer,
        intent_id: pure.demand_payload.intent_id,
        variant_id: pure.demand_payload.variant_id,
        reply_to: pure.demand_payload.reply_to,
        conversation_address: pure.demand_payload.conversation_address,
        answer_by_secs: pure.demand_payload.answer_by_secs,
        reached_at_secs: reached_at,
        via_mailbox,
        state: "received".to_string(),
        answered_at_secs: None,
        quote_record_id: None,
    };
    let bytes = store::row_bytes(&dmd).map_err(Response::internal_error)?;
    let _ =
        store::create_rows(host, EEPS, vec![(issuer_demand_key(&pure.demand_v.record_id), bytes)])
            .await
            .map_err(Response::internal_error)?;
    Ok(())
}

async fn coded_failure<H: AppHost>(
    host: &H,
    latest: &VersionRow,
    demand: &EepDemandPayload,
    reached_at: u64,
) -> Reply<Option<DeclineCode>> {
    if demand.version > latest.version {
        return Ok(Some(DeclineCode::VersionUnknown));
    }
    if demand.version < latest.version {
        return Ok(Some(DeclineCode::VersionSuperseded));
    }
    if latest.status == "closed" {
        return Ok(Some(DeclineCode::EepClosed));
    }
    if reached_at >= latest.expires_at_secs {
        return Ok(Some(DeclineCode::EepExpired));
    }
    let (_, claimed) = claim::newest_round(host, &latest.eep_id, latest.version).await?;
    if claimed {
        return Ok(Some(DeclineCode::EepClaimed));
    }
    if reached_at > demand.answer_by_secs {
        return Ok(Some(DeclineCode::DemandLate));
    }
    if !offering_is_active(host, &demand.intent_id).await? {
        return Ok(Some(DeclineCode::OfferingWithdrawn));
    }
    Ok(None)
}

async fn offering_is_active<H: AppHost>(host: &H, intent_id: &str) -> Reply<bool> {
    let found: Option<IntentGetOutput> =
        call_sibling(host, services::CATALOG, "intent.get", &json!({ "intent_id": intent_id }))
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(found.is_some_and(|out| out.kind == IntentKind::Offer && out.status == IntentStatus::Active))
}

async fn has_open_issuer_demand<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Reply<bool> {
    let rows: Vec<IssuerDemandRow> =
        paging::filter_map(host, EEPS, Some(json!({ "eep_id": eep_id }).to_string()), |row| {
            if !row.id.starts_with("dmd:") {
                return None;
            }
            serde_json::from_slice(&row.payload).ok()
        })
        .await
        .map_err(Response::internal_error)?;
    Ok(rows
        .into_iter()
        .any(|row| row.version == version && row.state == "received" && now < row.answer_by_secs))
}

/// Builds the issuer's "Requests to answer" list sorted newest first.
pub(crate) async fn issuer_list_items<H: AppHost>(
    host: &H,
    now: u64,
) -> Reply<Vec<IssuerDemandItem>> {
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let filter = Some(json!({ "kind": "demand" }).to_string());
    let rows: Vec<(String, IssuerDemandRow)> = paging::filter_map(host, EEPS, filter, |row| {
        let record_id = row.id.strip_prefix("dmd:")?.to_string();
        let parsed = serde_json::from_slice::<IssuerDemandRow>(&row.payload).ok()?;
        Some((record_id, parsed))
    })
    .await
    .map_err(Response::internal_error)?;

    let mut titles = BTreeMap::new();
    let mut items = Vec::with_capacity(rows.len());
    for (record_id, row) in rows {
        if !titles.contains_key(&row.intent_id) {
            titles.insert(row.intent_id.clone(), offering_title(host, &row.intent_id).await);
        }
        let decline = store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(&record_id))
            .await
            .map_err(Response::internal_error)?;
        let note = Envelope::from_json(&row.envelope)
            .ok()
            .and_then(|e| serde_json::from_value::<EepDemandPayload>(e.payload).ok())
            .and_then(|p| p.note);
        let (currency, face_value_minor, _) = version_terms(&row.version_envelope);
        let state = issuer_demand_state(&row.state, row.answered_at_secs, row.answer_by_secs, now)
            .to_string();
        items.push(IssuerDemandItem {
            record_id,
            eep_id: row.eep_id,
            version: row.version,
            holder_did: row.holder_did,
            offering_title: titles
                .get(&row.intent_id)
                .cloned()
                .unwrap_or_else(|| row.intent_id.clone()),
            intent_id: row.intent_id,
            variant_id: row.variant_id,
            conversation_address: row.conversation_address,
            currency,
            face_value_minor,
            state,
            answer_by_secs: row.answer_by_secs,
            received_at_secs: row.reached_at_secs,
            note,
            decline_send_state: decline.map(|d| d.send.state),
            quote_record_id: row.quote_record_id,
        });
    }
    items.sort_by(|a, b| {
        b.received_at_secs.cmp(&a.received_at_secs).then_with(|| a.record_id.cmp(&b.record_id))
    });
    Ok(items)
}

/// Reads one received demand on the issuer's side.
pub(crate) async fn issuer_get<H: AppHost>(
    host: &H,
    record_id: &str,
    now: u64,
) -> Reply<DemandGetOutput> {
    let Some(row) = store::get_row::<H, IssuerDemandRow>(host, EEPS, &issuer_demand_key(record_id))
        .await
        .map_err(Response::internal_error)?
    else {
        return Err(refused("demand-unknown"));
    };
    let decline = store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(record_id))
        .await
        .map_err(Response::internal_error)?;
    let (currency, face_value_minor, issuer_did) = version_terms(&row.version_envelope);
    let note = Envelope::from_json(&row.envelope)
        .ok()
        .and_then(|e| serde_json::from_value::<EepDemandPayload>(e.payload).ok())
        .and_then(|p| p.note);
    let offering_title = offering_title(host, &row.intent_id).await;
    let state =
        issuer_demand_state(&row.state, row.answered_at_secs, row.answer_by_secs, now).to_string();
    let (send_state, proofs, answer) =
        issuer_answer_fields(host, &row, decline.as_ref(), now).await?;
    let (revocation, revocation_reason) = super::record_status(host, &row.envelope, now).await;

    Ok(DemandGetOutput {
        record_id: record_id.to_string(),
        role: "issuer".to_string(),
        eep_id: row.eep_id,
        version: row.version,
        state,
        answer_by_secs: row.answer_by_secs,
        issuer_did,
        holder_did: row.holder_did,
        intent_id: row.intent_id,
        offering_title,
        variant_id: row.variant_id,
        note,
        conversation_address: row.conversation_address,
        currency,
        face_value_minor,
        demand_envelope: row.envelope,
        version_envelope: row.version_envelope,
        revocation,
        revocation_reason,
        intent_envelope: None,
        send_state,
        proofs,
        evidence: None,
        level: None,
        issuer_mailbox: None,
        answer,
        price_check: None,
    })
}

async fn issuer_answer_fields<H: AppHost>(
    host: &H,
    row: &IssuerDemandRow,
    decline: Option<&DeclineRow>,
    now: u64,
) -> Reply<(Option<String>, Vec<String>, Option<DemandAnswerView>)> {
    if let Some(decl) = decline {
        let env = Envelope::from_json(&decl.envelope).ok();
        let rec_id = env.as_ref().and_then(|e| e.record_id().ok()).unwrap_or_default();
        let payload = env
            .as_ref()
            .and_then(|e| serde_json::from_value::<EepDeclinePayload>(e.payload.clone()).ok());
        let answer = DemandAnswer {
            kind: "decline".to_string(),
            record_id: rec_id,
            at_secs: row.answered_at_secs.unwrap_or_else(|| env.map_or(0, |e| e.issued_at_secs)),
            envelope: Some(decl.envelope.clone()),
        };
        let view = super::answer_view(host, &answer, now).await?;
        let mut view = view;
        view.code = payload.as_ref().and_then(|p| p.code.map(|c| c.as_str().to_string()));
        view.reason = payload.and_then(|p| p.reason);
        return Ok((Some(decl.send.state.clone()), decl.send.proofs.clone(), Some(view)));
    }
    if row.state == "quoted"
        && let Some(quote_id) = &row.quote_record_id
    {
        let answer = DemandAnswerView {
            kind: "quote".to_string(),
            record_id: quote_id.clone(),
            at_secs: row.answered_at_secs.unwrap_or(0),
            code: None,
            reason: None,
            envelope: None,
            revocation: None,
            revocation_reason: None,
        };
        return Ok((None, vec![], Some(answer)));
    }
    Ok((None, vec![], None))
}

async fn offering_title<H: AppHost>(host: &H, intent_id: &str) -> String {
    let found: Result<Option<IntentGetOutput>, _> =
        call_sibling(host, services::CATALOG, "intent.get", &json!({ "intent_id": intent_id }))
            .await;
    let Ok(Some(found)) = found else {
        return intent_id.to_string();
    };
    views::title_of(&found.envelope, intent_id)
}

pub(crate) async fn mark_quoted<H: AppHost>(
    host: &H,
    input: &DemandAnsweredInput,
    now: u64,
) -> Reply<PriceCheck> {
    let Some(mut row) =
        store::get_row::<H, IssuerDemandRow>(host, EEPS, &issuer_demand_key(&input.demand))
            .await
            .map_err(Response::internal_error)?
    else {
        return Err(refused("demand-unknown"));
    };
    let (_, _, issuer_did) = version_terms(&row.version_envelope);
    if issuer_did != input.issuer_did {
        return Err(refused("not-issuer"));
    }
    if row.state == "received" {
        row.state = "quoted".to_string();
        row.answered_at_secs = Some(now);
        row.quote_record_id = Some(input.quote_record_id.clone());
        store::put_row(host, EEPS, &issuer_demand_key(&input.demand), &row)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(PriceCheck::NotChecked)
}

fn version_terms(envelope: &str) -> (String, i64, String) {
    store::eep_terms(envelope)
        .map(|terms| (terms.currency, terms.face_value_minor, terms.issuer_did))
        .unwrap_or_else(|| (String::new(), 0, String::new()))
}
