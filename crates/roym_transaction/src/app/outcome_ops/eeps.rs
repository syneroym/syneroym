//! The EEP records of a deal: the versions that name it, and the demands and
//! declines about them.
//!
//! The exchange checks them as one set and refuses the whole record for one
//! bad part. So each part is checked here first.

use std::collections::HashSet;

use serde::Deserialize;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{self, Cause},
    envelope::Response,
    method::{
        NoParams, SiblingError, call_sibling,
        obligation::{DemandGetInput, DemandGetOutput},
    },
    paging,
    record::Envelope,
    reputation::eep_records,
    services,
    transaction::DealRole,
};

use super::{
    collect::Deal,
    pieces::{EEP, Piece, Record},
};
use crate::app::{EEP_HISTORY, refusal::refusal};

/// A version of an EEP whose cause names a commitment of the deal.
pub(super) struct Version {
    pub record: Record,
    pub eep_id: String,
    pub giver: DealRole,
    /// Where the commitment stands in the deal.
    commitment: usize,
    number: u32,
}

/// The versions that this node holds, in the order of the commitments. One
/// that does not belong to the parties of the deal is named in `left_out`.
pub(super) async fn versions<H: AppHost>(
    host: &H,
    deal: &Deal,
    now: u64,
    left_out: &mut Vec<String>,
) -> Result<Vec<Version>, Response> {
    let mut found: Vec<Version> = paging::filter_map(host, EEP_HISTORY, None, |row| {
        version_of(deal, row.id, String::from_utf8(row.payload).ok()?)
    })
    .await
    .map_err(Response::internal_error)?;
    found.retain(|version| {
        let related = check(deal, [&version.record], now).is_ok();
        if !related {
            left_out.push(version.record.id.clone());
        }
        related
    });
    found.sort_by(|a, b| {
        (a.commitment, a.number, &a.record.id).cmp(&(b.commitment, b.number, &b.record.id))
    });
    Ok(found)
}

fn version_of(deal: &Deal, record_id: String, envelope: String) -> Option<Version> {
    let parsed = Envelope::from_json(&envelope).ok()?;
    let payload = eep::parse_payload(&parsed.payload).ok()?;
    let (Cause::Issued { agreement, commitment_id }
    | Cause::Returned { agreement, commitment_id }
    | Cause::Reinstated { agreement, commitment_id }) = &payload.cause
    else {
        return None;
    };
    if agreement != &deal.agreement {
        return None;
    }
    let commitment = deal.view.commitments.iter().position(|c| &c.id == commitment_id)?;
    Some(Version {
        record: Record { id: record_id, envelope },
        eep_id: payload.eep_id,
        giver: deal.view.commitments[commitment].giver,
        commitment,
        number: payload.version,
    })
}

fn check<'a>(
    deal: &Deal,
    records: impl IntoIterator<Item = &'a Record>,
    now: u64,
) -> Result<(), Response> {
    let texts: Vec<String> = records.into_iter().map(|r| r.envelope.clone()).collect();
    eep_records::check_eep_records(&texts, &deal.view, now)
        .map(|_| ())
        .map_err(|e| refusal(e.code()))
}

/// The records of one EEP.
struct Group {
    eep_id: String,
    records: Vec<Record>,
}

fn group_of<'a>(groups: &'a mut [Group], eep_id: &str) -> Option<&'a mut Group> {
    groups.iter_mut().find(|g| g.eep_id == eep_id)
}

fn pieces_of(groups: Vec<Group>) -> Vec<Piece> {
    let ranked = (EEP..).zip(groups);
    ranked.map(|(rank, g)| Piece { records: g.records, is_eep: true, rank: Some(rank) }).collect()
}

/// One piece for each EEP of an evidence record: its versions, and the demands
/// that may be shown. A demand never looks unanswered when it was answered.
pub(super) async fn evidence_groups<H: AppHost>(
    host: &H,
    deal: &Deal,
    now: u64,
    left_out: &mut Vec<String>,
) -> Result<Vec<Piece>, Response> {
    let mut groups: Vec<Group> = Vec::new();
    for version in versions(host, deal, now, left_out).await? {
        match group_of(&mut groups, &version.eep_id) {
            Some(group) => group.records.push(version.record),
            None => groups.push(Group { eep_id: version.eep_id, records: vec![version.record] }),
        }
    }
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let eeps: HashSet<&str> = groups.iter().map(|g| g.eep_id.as_str()).collect();
    for demand in demands_about(host, &eeps).await? {
        let Some(group) = group_of(&mut groups, &demand.eep_id) else { continue };
        let (shown, records) = shown_records(&demand);
        if shown && check(deal, group.records.iter().chain(&records), now).is_ok() {
            group.records.extend(records);
        } else {
            left_out.extend(records.into_iter().map(|r| r.id));
        }
    }
    Ok(pieces_of(groups))
}

/// The demand, with its decline when it has one, and whether the two may be
/// shown: a declined demand, or one of the publisher's own that nobody
/// answered in time.
fn shown_records(demand: &DemandGetOutput) -> (bool, Vec<Record>) {
    let mut records =
        vec![Record { id: demand.record_id.clone(), envelope: demand.demand_envelope.clone() }];
    let shown = match &demand.answer {
        Some(_) => match decline_of(demand) {
            Some(decline) => {
                records.push(decline);
                true
            }
            None => false,
        },
        None => demand.role == "holder" && demand.state == "unanswered",
    };
    (shown, records)
}

fn decline_of(demand: &DemandGetOutput) -> Option<Record> {
    let answer = demand.answer.as_ref().filter(|a| a.kind == "decline")?;
    Some(Record { id: answer.record_id.clone(), envelope: answer.envelope.clone()? })
}

/// One piece for each EEP whose decline the person chose to show: the demand,
/// the decline and the subject's versions, which leave `versions`.
pub(super) async fn decline_groups<H: AppHost>(
    host: &H,
    deal: &Deal,
    demand_ids: &[String],
    versions: &mut Vec<Version>,
    now: u64,
) -> Result<Vec<Piece>, Response> {
    let mut groups: Vec<Group> = Vec::new();
    let mut seen = HashSet::new();
    for id in demand_ids.iter().filter(|id| seen.insert(id.as_str())) {
        let demand = demand(host, id).await?.ok_or_else(|| refusal("no-such-record"))?;
        let decline = decline_of(&demand).ok_or_else(|| refusal("no-such-record"))?;
        let asked = Record { id: demand.record_id, envelope: demand.demand_envelope };
        if let Some(group) = group_of(&mut groups, &demand.eep_id) {
            group.records.extend([asked, decline]);
            continue;
        }
        let (theirs, rest): (Vec<Version>, Vec<Version>) =
            versions.drain(..).partition(|v| v.eep_id == demand.eep_id);
        *versions = rest;
        let mut records: Vec<Record> = theirs.into_iter().map(|v| v.record).collect();
        records.extend([asked, decline]);
        groups.push(Group { eep_id: demand.eep_id, records });
    }
    for group in &groups {
        check(deal, &group.records, now)?;
    }
    let mut pieces = pieces_of(groups);
    // The person asked for these by name, so none of them leaves.
    pieces.iter_mut().for_each(|p| p.rank = None);
    Ok(pieces)
}

/// What this module reads of `demand.list`.
#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    sent: Vec<ListedDemand>,
    #[serde(default)]
    received: Vec<ListedDemand>,
}

#[derive(Deserialize)]
struct ListedDemand {
    record_id: String,
    eep_id: String,
}

async fn demands_about<H: AppHost>(
    host: &H,
    eeps: &HashSet<&str>,
) -> Result<Vec<DemandGetOutput>, Response> {
    let listed: Listed = call_sibling(host, services::OBLIGATION, "demand.list", &NoParams {})
        .await
        .map_err(unreadable)?;
    let mut found = Vec::new();
    for listed in listed.sent.into_iter().chain(listed.received) {
        if eeps.contains(listed.eep_id.as_str()) {
            found.extend(demand(host, &listed.record_id).await?);
        }
    }
    Ok(found)
}

async fn demand<H: AppHost>(
    host: &H,
    record_id: &str,
) -> Result<Option<DemandGetOutput>, Response> {
    let input = DemandGetInput { record_id: record_id.to_string() };
    match call_sibling(host, services::OBLIGATION, "demand.get", &input).await {
        Ok(demand) => Ok(Some(demand)),
        Err(SiblingError::Refused(_)) => Ok(None),
        Err(e) => Err(unreadable(e)),
    }
}

fn unreadable(error: SiblingError) -> Response {
    Response::internal_error(format!("the demands could not be read: {error}"))
}
