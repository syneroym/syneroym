//! The exchange's own moderation hides, keyed by intent.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    membership::{
        self as membership, ModerationAction, ModerationDecisionPayload, ModerationScope,
    },
    method::{
        Reply,
        exchange::{HideDecisionsInput, HideInput, UnhideInput},
    },
    paging,
    record::{self, VerifyOptions},
    signing,
};

use super::{
    DECISIONS, PUBLICATIONS, SignedRecordOutput, ensure_coll, get_json,
    publication_ops::PublicationRow, put_json, status_cache, synorg,
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HideDecisionRow {
    pub(crate) record_id: String,
    pub(crate) member_did: String,
    #[serde(default)]
    pub(crate) intent_id: String,
    #[serde(default)]
    pub(crate) about: String,
    #[serde(default)]
    pub(crate) rule: String,
    #[serde(default)]
    pub(crate) reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) until_secs: Option<u64>,
    pub(crate) issued_at_secs: u64,
    pub(crate) envelope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct HideDecisionsOutput {
    pub(crate) decisions: Vec<HideDecisionRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct HideEntry {
    pub(in crate::app) record_id: String,
    pub(in crate::app) action: ModerationAction,
    pub(in crate::app) intent_id: Option<String>,
    pub(in crate::app) until_secs: Option<u64>,
    pub(in crate::app) supersedes: Option<String>,
    pub(in crate::app) issued_at_secs: u64,
}

pub(in crate::app) fn hide_cut(from: u64, until: u64, hides: &[HideEntry], now: u64) -> (u64, u64) {
    if from >= until {
        return (0, 0);
    }
    let lifted: BTreeSet<&str> = hides
        .iter()
        .filter(|h| h.action == ModerationAction::Lift)
        .filter_map(|h| h.supersedes.as_deref())
        .collect();
    let mut out_from = from;
    let out_until = until;
    for hide in hides {
        if hide.action != ModerationAction::Suspend {
            continue;
        }
        if hide.intent_id.is_none() || lifted.contains(hide.record_id.as_str()) {
            continue;
        }
        match hide.until_secs {
            None => return (0, 0),
            Some(u) if now < u => {
                if u >= out_until {
                    return (0, 0);
                }
                out_from = out_from.max(u);
            }
            Some(_) => {}
        }
    }
    if out_from >= out_until { (0, 0) } else { (out_from, out_until) }
}

struct VerifiedDecision {
    record_id: String,
}

fn verify_decision(
    envelope: &str,
    owner: &str,
    now: u64,
) -> Option<(VerifiedDecision, ModerationDecisionPayload)> {
    let opts = VerifyOptions::new(now).expecting(owner);
    let verified = record::verify_json(envelope, &opts).ok()?;
    if verified.record_type != record::RECORD_MODERATION_DECISION
        || verified.version != membership::MODERATION_DECISION_VERSION
    {
        return None;
    }
    let payload: ModerationDecisionPayload = serde_json::from_value(verified.payload).ok()?;
    Some((VerifiedDecision { record_id: verified.record_id }, payload))
}

async fn load_intent_decisions<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Vec<HideDecisionRow>, String> {
    ensure_coll(host, DECISIONS, &[]).await?;
    let filter = json!({ "intent_id": intent_id }).to_string();
    paging::query_all(host, DECISIONS, Some(filter)).await
}

async fn load_intent_decisions_best_effort<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Vec<HideDecisionRow> {
    load_intent_decisions(host, intent_id).await.unwrap_or_default()
}

pub(in crate::app) async fn cut<H: AppHost>(
    host: &H,
    intent_id: &str,
    base: (u64, u64),
    now: u64,
) -> Result<(u64, u64), String> {
    let rows = load_intent_decisions(host, intent_id).await?;
    if rows.is_empty() {
        return Ok(base);
    }
    let Some(owner) = super::issuer_did(host).await else {
        return Ok(base);
    };
    let mut entries = Vec::new();
    for row in &rows {
        if let Some((_, payload)) = verify_decision(&row.envelope, &owner, now) {
            entries.push(HideEntry {
                record_id: row.record_id.clone(),
                action: payload.action,
                intent_id: match payload.scope {
                    ModerationScope::Intent { intent_id } => Some(intent_id),
                    ModerationScope::Membership => None,
                },
                until_secs: payload.until_secs,
                supersedes: if row.about.is_empty() { None } else { Some(row.about.clone()) },
                issued_at_secs: row.issued_at_secs,
            });
        }
    }
    Ok(hide_cut(base.0, base.1, &entries, now))
}

async fn publication_for_intent<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<PublicationRow>, String> {
    let filter = json!({ "intent_id": intent_id }).to_string();
    let rows: Vec<PublicationRow> = paging::query_all(host, PUBLICATIONS, Some(filter)).await?;
    Ok(rows.into_iter().next())
}

pub(in crate::app) async fn rewrite_intent<H: AppHost>(
    host: &H,
    intent_id: &str,
    now: u64,
) -> Result<(), String> {
    let Some(settings) = synorg::load_settings(host).await? else {
        return Ok(());
    };
    let views = status_cache::load_views(host, &settings, now).await?;
    status_cache::rewrite_intent_windows(host, &settings, &views, intent_id, now).await
}

pub(crate) async fn hide<H: AppHost>(host: &H, input: HideInput) -> Reply<SignedRecordOutput> {
    if input.intent_id.is_empty() || input.rule.is_empty() {
        return Err(Response::invalid_params("intent_id and rule are required"));
    }
    if synorg::load_settings(host).await.map_err(Response::internal_error)?.is_none() {
        return Err(super::no_exchange());
    }
    let now = clock::now_secs();
    let publication = match publication_for_intent(host, &input.intent_id).await {
        Ok(Some(p)) => p,
        Ok(None) => return Err(Response::invalid_params("no publication with that intent id")),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let member_did = publication.issuer;
    let payload = ModerationDecisionPayload {
        action: ModerationAction::Suspend,
        member_did: member_did.clone(),
        scope: ModerationScope::Intent { intent_id: input.intent_id.clone() },
        rule: input.rule.clone(),
        reason: input.reason,
        until_secs: input.until_secs,
    };
    if let Err(e) = payload.validate(now) {
        return Err(Response::invalid_params(e.to_string()));
    }
    let (envelope, record_id, issued_at_secs) = match signing::sign_synorg_record(
        host,
        record::RECORD_MODERATION_DECISION,
        membership::MODERATION_DECISION_VERSION,
        &member_did,
        &payload,
        None,
        None,
    )
    .await
    {
        Ok(v) => v,
        Err(resp) => return Err(resp),
    };
    if let Err(e) = ensure_coll(host, DECISIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let row = HideDecisionRow {
        record_id: record_id.clone(),
        member_did,
        intent_id: input.intent_id.clone(),
        about: String::new(),
        rule: input.rule,
        reason: payload.reason,
        until_secs: payload.until_secs,
        issued_at_secs,
        envelope: envelope.clone(),
    };
    if let Err(e) = put_json(host, DECISIONS, &record_id, &row).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = rewrite_intent(host, &input.intent_id, now).await {
        return Err(Response::internal_error(e));
    }
    Ok(SignedRecordOutput { record_id, envelope })
}

pub(crate) async fn unhide<H: AppHost>(host: &H, input: UnhideInput) -> Reply<SignedRecordOutput> {
    if input.decision_record_id.is_empty() {
        return Err(Response::invalid_params("decision_record_id is required"));
    }
    if synorg::load_settings(host).await.map_err(Response::internal_error)?.is_none() {
        return Err(super::no_exchange());
    }
    if let Err(e) = ensure_coll(host, DECISIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let row: Option<HideDecisionRow> =
        match get_json(host, DECISIONS, &input.decision_record_id).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    let Some(row) = row else {
        return Err(Response::invalid_params("no decision with that id was issued here"));
    };
    let now = clock::now_secs();
    let owner = match super::issuer_did(host).await {
        Some(o) => o,
        None => return Err(Response::internal_error("this installation has no recorded owner")),
    };
    let Some((parts, payload)) = verify_decision(&row.envelope, &owner, now) else {
        return Err(Response::internal_error("the stored decision did not verify"));
    };
    if payload.action != ModerationAction::Suspend {
        return Err(Response::invalid_params("that decision is not a suspension"));
    }
    let about = json!({ "about": input.decision_record_id }).to_string();
    let existing: Vec<HideDecisionRow> = match paging::query_all(host, DECISIONS, Some(about)).await
    {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if let Some(existing) = existing.into_iter().next() {
        let _ = rewrite_intent(host, &row.intent_id, now).await;
        return Ok(SignedRecordOutput {
            record_id: existing.record_id,
            envelope: existing.envelope,
        });
    }
    let lift_payload = ModerationDecisionPayload {
        action: ModerationAction::Lift,
        member_did: row.member_did.clone(),
        scope: payload.scope.clone(),
        rule: String::new(),
        reason: input.reason.unwrap_or_default(),
        until_secs: None,
    };
    let (envelope, record_id, issued_at_secs) = match signing::sign_synorg_record(
        host,
        record::RECORD_MODERATION_DECISION,
        membership::MODERATION_DECISION_VERSION,
        &row.member_did,
        &lift_payload,
        None,
        Some(parts.record_id),
    )
    .await
    {
        Ok(v) => v,
        Err(resp) => return Err(resp),
    };
    let out_row = HideDecisionRow {
        record_id: record_id.clone(),
        member_did: row.member_did.clone(),
        intent_id: row.intent_id.clone(),
        about: input.decision_record_id.clone(),
        rule: String::new(),
        reason: lift_payload.reason,
        until_secs: None,
        issued_at_secs,
        envelope: envelope.clone(),
    };
    if let Err(e) = put_json(host, DECISIONS, &record_id, &out_row).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = rewrite_intent(host, &row.intent_id, now).await {
        return Err(Response::internal_error(e));
    }
    Ok(SignedRecordOutput { record_id, envelope })
}

pub(crate) async fn decisions<H: AppHost>(
    host: &H,
    input: HideDecisionsInput,
) -> Reply<HideDecisionsOutput> {
    if let Err(e) = ensure_coll(host, DECISIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let filter = input.intent_id.map(|id| json!({ "intent_id": id }).to_string());
    let mut decisions: Vec<HideDecisionRow> = match paging::query_all(host, DECISIONS, filter).await
    {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    decisions.sort_by(|a, b| {
        b.issued_at_secs.cmp(&a.issued_at_secs).then(a.record_id.cmp(&b.record_id))
    });
    Ok(HideDecisionsOutput { decisions })
}

pub(in crate::app) async fn active_hide_for_intent<H: AppHost>(
    host: &H,
    intent_id: &str,
    now: u64,
) -> Result<Option<HideDecisionRow>, String> {
    let rows = load_intent_decisions_best_effort(host, intent_id).await;
    if rows.is_empty() {
        return Ok(None);
    }
    let Some(owner) = super::issuer_did(host).await else {
        return Ok(None);
    };
    Ok(active_hide(&rows, &owner, intent_id, now).cloned())
}

/// Which of these intents this exchange hides now, with one read for all.
pub(in crate::app) async fn hidden_intents<H: AppHost>(
    host: &H,
    intent_ids: &[String],
    now: u64,
) -> BTreeSet<String> {
    if intent_ids.is_empty() || ensure_coll(host, DECISIONS, &[]).await.is_err() {
        return BTreeSet::new();
    }
    let filter = json!({ "intent_id": { "$in": intent_ids } }).to_string();
    let rows: Vec<HideDecisionRow> =
        paging::query_all(host, DECISIONS, Some(filter)).await.unwrap_or_default();
    if rows.is_empty() {
        return BTreeSet::new();
    }
    let Some(owner) = super::issuer_did(host).await else {
        return BTreeSet::new();
    };
    let mut by_intent: BTreeMap<String, Vec<HideDecisionRow>> = BTreeMap::new();
    for row in rows {
        by_intent.entry(row.intent_id.clone()).or_default().push(row);
    }
    by_intent
        .into_iter()
        .filter(|(intent_id, rows)| active_hide(rows, &owner, intent_id, now).is_some())
        .map(|(intent_id, _)| intent_id)
        .collect()
}

/// The newest hide of one intent that is in force and not lifted, among the
/// decisions stored for that intent.
fn active_hide<'a>(
    rows: &'a [HideDecisionRow],
    owner: &str,
    intent_id: &str,
    now: u64,
) -> Option<&'a HideDecisionRow> {
    let lifted: BTreeSet<String> = rows
        .iter()
        .filter_map(|row| verify_decision(&row.envelope, owner, now).map(|(_, p)| (row, p)))
        .filter(|(_, p)| p.action == ModerationAction::Lift)
        .filter_map(|(row, _)| if row.about.is_empty() { None } else { Some(row.about.clone()) })
        .collect();
    let mut active: Vec<&HideDecisionRow> = rows
        .iter()
        .filter(|row| !lifted.contains(&row.record_id))
        .filter(|row| {
            verify_decision(&row.envelope, owner, now).is_some_and(|(_, p)| {
                p.action == ModerationAction::Suspend
                    && matches!(p.scope, ModerationScope::Intent { intent_id: ref id } if id == intent_id)
                    && p.until_secs.is_none_or(|u| now < u)
            })
        })
        .collect();
    active.sort_by(|a, b| {
        b.issued_at_secs.cmp(&a.issued_at_secs).then(a.record_id.cmp(&b.record_id))
    });
    active.first().copied()
}

pub(in crate::app) async fn refuse_if_hidden<H: AppHost>(
    host: &H,
    intent_id: &str,
    now: u64,
) -> Result<(), Response> {
    let Some(row) =
        active_hide_for_intent(host, intent_id, now).await.map_err(Response::internal_error)?
    else {
        return Ok(());
    };
    Err(Response::invalid_params("hidden-by-exchange")
        .with_data(json!({ "code": "hidden-by-exchange", "decision": row })))
}
