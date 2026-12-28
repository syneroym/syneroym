//! The EEP records of a deal: a demand never looks unanswered when it was
//! answered.

use std::{collections::HashMap, sync::Arc};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    deal::CommitmentKind,
    reputation::records::{EvidencePayload, ResponsePayload},
    testing::deal::record_id_of,
    transaction::DealRole,
};

use super::{Rig, payload_of};
use crate::app::{EEP_HISTORY, put_bytes};

pub(super) const ISSUE: CommitmentKind = CommitmentKind::EepIssue;

/// A demand as the obligation service tells of it.
pub(super) struct Demand {
    holder_is_owner: bool,
    state: &'static str,
    envelope: String,
    decline: Option<String>,
    quoted: bool,
}

impl Demand {
    fn view(&self) -> Value {
        let eep_id: Value = payload_of::<Value>(&self.envelope)["eep_id"].clone();
        let answer = match &self.decline {
            Some(text) => json!({
                "kind": "decline", "record_id": record_id_of(text), "at_secs": 1,
                "envelope": text,
            }),
            None if self.quoted => json!({ "kind": "quote", "record_id": "q1", "at_secs": 1 }),
            None => Value::Null,
        };
        json!({
            "record_id": record_id_of(&self.envelope),
            "role": if self.holder_is_owner { "holder" } else { "issuer" },
            "eep_id": eep_id,
            "version": 1,
            "state": self.state,
            "answer_by_secs": 1,
            "issuer_did": "",
            "holder_did": "",
            "intent_id": "int_1",
            "offering_title": "Door repair",
            "conversation_address": "",
            "currency": "INR",
            "face_value_minor": 1,
            "demand_envelope": self.envelope,
            "version_envelope": "",
            "answer": answer,
        })
    }
}

pub(super) fn answer_demand_calls(rig: &Rig, demands: &[Demand]) {
    let views: HashMap<String, Value> =
        demands.iter().map(|d| (record_id_of(&d.envelope), d.view())).collect();
    let views = Arc::new(views);
    let listed: Vec<Value> = views
        .values()
        .map(|v| {
            json!({
                "record_id": v["record_id"], "eep_id": v["eep_id"], "version": 1,
                "holder_did": "", "intent_id": "int_1", "offering_title": "",
                "conversation_address": "", "currency": "INR", "face_value_minor": 1,
                "state": v["state"], "answer_by_secs": 1, "received_at_secs": 1,
            })
        })
        .collect();
    rig.fix.host.on_call("obligation", "demand.list", move |_| {
        Ok(json!({ "result": { "received": listed } }).to_string())
    });
    rig.fix.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        match views.get(input["record_id"].as_str().unwrap()) {
            Some(view) => Ok(json!({ "result": view }).to_string()),
            None => Err(ProxyError::Internal(
                r#"Internal error: {"error":{"code":-32602,"message":"no such demand"}}"#
                    .to_string(),
            )),
        }
    });
}

async fn hold_version(rig: &Rig, index: usize) -> String {
    let version = rig.deal.issued_eep(index);
    let id = record_id_of(&version);
    put_bytes(&rig.fix.host, EEP_HISTORY, &id, version.as_bytes()).await.unwrap();
    version
}

/// The EEP the other party issues to the owner, or the owner issues.
pub(super) async fn rig_with_issue(giver: DealRole) -> (Rig, String) {
    let rig = Rig::new(DealRole::Counterparty, &[(giver, ISSUE)]).await;
    let version = hold_version(&rig, 0).await;
    (rig, version)
}

fn eep_ids_of(records: &[String]) -> Vec<String> {
    records.iter().map(|r| record_id_of(r)).collect()
}

/// A demand of the holder of `version`, with no answer yet.
fn demand_of(rig: &Rig, version: &str, holder: DealRole, note: Option<&str>) -> Demand {
    Demand {
        holder_is_owner: holder == rig.owner,
        state: "open",
        envelope: rig.deal.demand(rig.deal.party(holder), version, note),
        decline: None,
        quoted: false,
    }
}

async fn published(rig: &Rig) -> (Vec<String>, Vec<String>) {
    let out = rig.publish(&[]).await.unwrap();
    let payload: EvidencePayload = rig.last_payload();
    (eep_ids_of(&payload.eep_records), out.left_out)
}

#[tokio::test]
async fn a_declined_demand_goes_in_with_its_decline() {
    let (rig, version) = rig_with_issue(DealRole::QuoteAuthor).await;
    let mut demand = demand_of(&rig, &version, DealRole::Counterparty, None);
    let decline = rig.deal.decline(rig.deal.party(DealRole::QuoteAuthor), &demand.envelope, None);
    demand.decline = Some(decline.clone());
    let asked = record_id_of(&demand.envelope);
    answer_demand_calls(&rig, &[demand]);

    let (shown, left_out) = published(&rig).await;

    assert_eq!(shown, [record_id_of(&version), asked, record_id_of(&decline)]);
    assert!(left_out.is_empty(), "{left_out:?}");
}

#[tokio::test]
async fn a_demand_that_cannot_be_shown_stays_out_with_its_answer() {
    // With a text in the decline; with a quote; still open.
    for case in ["reason", "quoted", "open"] {
        let (rig, version) = rig_with_issue(DealRole::QuoteAuthor).await;
        let mut demand = demand_of(&rig, &version, DealRole::Counterparty, None);
        let mut gone = vec![record_id_of(&demand.envelope)];
        match case {
            "reason" => {
                let issuer = rig.deal.party(DealRole::QuoteAuthor);
                let text = rig.deal.decline(issuer, &demand.envelope, Some("No stock"));
                gone.push(record_id_of(&text));
                demand.decline = Some(text);
            }
            "quoted" => demand.quoted = true,
            _ => {}
        }
        answer_demand_calls(&rig, &[demand]);

        let (shown, left_out) = published(&rig).await;

        assert_eq!(shown, [record_id_of(&version)], "{case}");
        assert_eq!(left_out, gone, "{case}");
    }
}

#[tokio::test]
async fn only_the_holder_shows_that_nobody_answered() {
    for (holder, shown_count) in [(DealRole::Counterparty, 2), (DealRole::QuoteAuthor, 1)] {
        let (rig, version) = rig_with_issue(holder.other()).await;
        let mut demand = demand_of(&rig, &version, holder, None);
        demand.state = "unanswered";
        answer_demand_calls(&rig, &[demand]);

        let (shown, _) = published(&rig).await;

        assert_eq!(shown.len(), shown_count, "{holder:?}");
    }
}

#[tokio::test]
async fn nine_eep_records_leave_out_the_last_one() {
    let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, ISSUE); 9]).await;
    let mut versions = Vec::new();
    for at in 0..9 {
        versions.push(record_id_of(&hold_version(&rig, at).await));
    }
    answer_demand_calls(&rig, &[]);

    let (shown, left_out) = published(&rig).await;

    assert_eq!(shown, versions[..8]);
    assert_eq!(left_out, versions[8..]);
}

#[tokio::test]
async fn a_response_shows_the_decline_that_the_person_chose() {
    let (rig, version) = rig_with_issue(DealRole::Counterparty).await;
    let mut demand = demand_of(&rig, &version, DealRole::QuoteAuthor, None);
    let decline = rig.deal.decline(rig.deal.party(DealRole::Counterparty), &demand.envelope, None);
    demand.decline = Some(decline.clone());
    let asked = record_id_of(&demand.envelope);
    answer_demand_calls(&rig, &[demand]);

    let mut input = rig.response_input();
    input.declines = vec![asked.clone()];
    rig.respond(input).await.unwrap();

    let payload: ResponsePayload = rig.last_payload();
    let shown = eep_ids_of(&payload.eep_records);
    assert_eq!(shown, [record_id_of(&version), asked, record_id_of(&decline)]);
}

#[tokio::test]
async fn a_decline_that_cannot_be_shown_refuses_the_response() {
    let (rig, version) = rig_with_issue(DealRole::Counterparty).await;
    let holder = DealRole::QuoteAuthor;
    let issuer = rig.deal.party(DealRole::Counterparty);
    let mut noted = demand_of(&rig, &version, holder, Some("Please hurry"));
    noted.decline = Some(rig.deal.decline(issuer, &noted.envelope, None));
    let mut reasoned = demand_of(&rig, &version, holder, None);
    reasoned.decline = Some(rig.deal.decline(issuer, &reasoned.envelope, Some("No stock")));
    let open = demand_of(&rig, &version, holder, Some("Still waiting"));
    let ids = [&noted, &reasoned].map(|d| record_id_of(&d.envelope));
    let open_id = record_id_of(&open.envelope);
    answer_demand_calls(&rig, &[noted, reasoned, open]);

    let cases = [
        (ids[0].clone(), "eep-record-has-text"),
        (ids[1].clone(), "eep-record-has-text"),
        (open_id, "no-such-record"),
        ("rec_unknown".to_string(), "no-such-record"),
    ];
    for (id, code) in cases {
        let mut input = rig.response_input();
        input.declines = vec![id];
        assert_eq!(rig.respond(input).await.unwrap_err(), code);
    }
    assert!(rig.sent.lock().unwrap().is_empty());
}
