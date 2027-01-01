use std::collections::BTreeMap;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::requests::{
        DeclineCode, EepDeclinePayload, EepDemandPayload, PriceCheck, issuer_demand_state,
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
    record::Envelope,
    services,
};

use super::{
    super::{
        origin::{self, Side},
        store::{
            self, DeclineRow, DemandAnswer, EEPS, IssuerDemandRow, VersionRow, decline_key,
            issuer_demand_key,
        },
        wire_request::{
            AdmitResult, AdmittedRequest, admit_request, coded_version_check, send_coded_decline,
        },
    },
    decline::DeclineTarget,
};
use crate::app::{refused, views};

/// `obligation.demand`: receives a holder's demand on the issuer's node in the
/// strict check order (cheap shape -> repeat -> pure verify -> known EEP ->
/// revocations -> version/reached_at -> coded checks -> open demand -> store).
pub(crate) async fn receive_demand<H: AppHost>(host: &H, input: DemandInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let adm = match admit_request::<H, EepDemandPayload>(host, &input.demand, &input.version, now)
        .await?
    {
        AdmitResult::Repeat => return Ok(WireOk {}),
        AdmitResult::Admitted(adm) => adm,
    };

    let target = DeclineTarget {
        record_id: &adm.req_v.record_id,
        holder_did: &adm.req_v.issuer,
        eep_id: &adm.payload.eep_id,
        version: adm.payload.version,
        reply_to: &adm.payload.reply_to,
        answer_by_secs: adm.payload.answer_by_secs,
    };
    if adm.forked {
        send_coded_decline(host, target, DeclineCode::VersionUnknown, now).await?;
        return Ok(WireOk {});
    }
    if let Some(code) = coded_failure(host, &adm.latest, &adm.payload, adm.reached_at).await? {
        send_coded_decline(host, target, code, now).await?;
        return Ok(WireOk {});
    }

    if has_open_issuer_demand(host, &adm.payload.eep_id, adm.payload.version, now).await? {
        return Ok(WireOk {});
    }

    store_received_demand(host, *adm, input).await?;
    Ok(WireOk {})
}

async fn store_received_demand<H: AppHost>(
    host: &H,
    adm: AdmittedRequest<EepDemandPayload>,
    input: DemandInput,
) -> Reply<()> {
    let dmd = IssuerDemandRow {
        kind: "demand".to_string(),
        envelope: input.demand,
        version_envelope: input.version,
        eep_id: adm.payload.eep_id,
        version: adm.payload.version,
        holder_did: adm.req_v.issuer,
        intent_id: adm.payload.intent_id,
        variant_id: adm.payload.variant_id,
        reply_to: adm.payload.reply_to,
        conversation_address: adm.payload.conversation_address,
        answer_by_secs: adm.payload.answer_by_secs,
        reached_at_secs: adm.reached_at,
        via_mailbox: adm.via_mailbox,
        state: "received".to_string(),
        answered_at_secs: None,
        quote_record_id: None,
    };
    let bytes = store::row_bytes(&dmd).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, EEPS, vec![(issuer_demand_key(&adm.req_v.record_id), bytes)])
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
    if let Some(code) = coded_version_check(host, latest, demand.version, reached_at).await? {
        return Ok(Some(code));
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
    let issued_in = origin::issued_in(host, Side::Issuer, &row.eep_id)
        .await
        .map_err(Response::internal_error)?;
    let version_home = version_envelope_home(&row.version_envelope);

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
        issued_in,
        version_home,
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

fn version_envelope_home(
    envelope: &str,
) -> Option<syneroym_roym_core::method::obligation::VersionHome> {
    let env = Envelope::from_json(envelope).ok()?;
    let payload =
        serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(env.payload).ok()?;
    Some(syneroym_roym_core::method::obligation::VersionHome {
        home_exchange: payload.home_exchange,
    })
}

fn version_terms(envelope: &str) -> (String, i64, String) {
    store::eep_terms(envelope)
        .map(|terms| (terms.currency, terms.face_value_minor, terms.issuer_did))
        .unwrap_or_else(|| (String::new(), 0, String::new()))
}
