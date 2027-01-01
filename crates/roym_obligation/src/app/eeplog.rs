//! `eeplog.list`, `eeplog.rebuild` and log derivation from stored rows.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::RecordWriteValue};
use syneroym_roym_core::{
    clock,
    eep::{
        log::{DemandAnswerFact, DemandFact, EepLogEntry, ForkFact, LogFacts, VersionFact, derive},
        requests::EepDeclinePayload,
    },
    envelope::Response,
    eventlog,
    method::{
        NoParams, Reply,
        obligation::{EepLogListInput, EepLogListOutput, EepLogRebuildOutput},
    },
    paging,
    record::Envelope,
    signing,
    statement::EepRole,
};

use super::{
    ledger::{self, HolderRows, IssuerRows, ParsedVersion},
    store::{
        self, DeclineRow, EEP_LOG, HolderDemandRow, IssuerDemandRow, ensure_eep_log, ensure_eeps,
        ensure_held,
    },
};

#[cfg(test)]
mod tests;

const MAX_BATCH_SIZE: usize = 200;

pub(crate) async fn list<H: AppHost>(host: &H, input: EepLogListInput) -> Reply<EepLogListOutput> {
    list_at(host, input, clock::now_secs()).await
}

pub(crate) async fn list_at<H: AppHost>(
    host: &H,
    input: EepLogListInput,
    now: u64,
) -> Reply<EepLogListOutput> {
    #[cfg(not(target_arch = "wasm32"))]
    Box::pin(derive_all(host, now)).await?;
    #[cfg(target_arch = "wasm32")]
    derive_all(host, now).await?;
    let limit = input.limit.unwrap_or(100);
    let filter = eventlog::cursor_filter(input.after.as_ref());
    let entries: Vec<EepLogEntry> =
        paging::query_all(host, EEP_LOG, filter).await.map_err(Response::internal_error)?;
    let (entries, next) = eventlog::page(entries, input.after.as_ref(), limit);
    Ok(EepLogListOutput { entries, next })
}

pub(crate) async fn rebuild<H: AppHost>(host: &H, _: NoParams) -> Reply<EepLogRebuildOutput> {
    rebuild_at(host, clock::now_secs()).await
}

pub(crate) async fn rebuild_at<H: AppHost>(host: &H, now: u64) -> Reply<EepLogRebuildOutput> {
    #[cfg(not(target_arch = "wasm32"))]
    let made = Box::pin(derive_all(host, now)).await?;
    #[cfg(target_arch = "wasm32")]
    let made = derive_all(host, now).await?;
    Ok(EepLogRebuildOutput { made })
}

/// Derives all missing `eep_log` entries from `eeps` and `held`, stamps them
/// with `recorded_at_secs = now`, and inserts them in bounded batches.
pub(crate) async fn derive_all<H: AppHost>(host: &H, now: u64) -> Reply<u32> {
    ensure_eeps(host).await.map_err(Response::internal_error)?;
    ensure_held(host).await.map_err(Response::internal_error)?;
    ensure_eep_log(host).await.map_err(Response::internal_error)?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;

    let issuer_rows = ledger::read_issuer_rows(host).await?;
    let mut holder_rows = ledger::read_holder_rows(host).await?;

    let mut derived = derive_issuer_entries(&issuer_rows, now);
    derived.extend(derive_issuer_transfer_entries(&issuer_rows, now));
    derived.extend(derive_holder_transfer_entries(&holder_rows, now));
    holder_rows.versions.retain(|row| row.is_mine(&owner));
    derived.extend(derive_holder_entries(&holder_rows, now));

    let existing = existing_entry_ids(host).await?;
    let missing: Vec<EepLogEntry> =
        derived.into_iter().filter(|e| !existing.contains(&e.id)).collect();
    insert_entries(host, missing, now).await
}

/// Derives and stores missing `eep_log` entries for one bounded slice of
/// issuer demand rows right before cleanup deletes them, without scanning the
/// whole `eep_log` or `eeps` collections.
pub(crate) async fn derive_demand_entries<H: AppHost>(
    host: &H,
    demands: &[(String, IssuerDemandRow)],
    now: u64,
) -> Result<(), String> {
    if demands.is_empty() {
        return Ok(());
    }
    ensure_eep_log(host).await?;
    let mut parsed = Vec::with_capacity(demands.len());
    for (id, dmd) in demands {
        let demand_id = id.strip_prefix("dmd:").unwrap_or(id.as_str());
        let decl = if dmd.state == "declined" {
            store::get_row::<H, DeclineRow>(host, store::EEPS, &store::decline_key(demand_id))
                .await?
        } else {
            None
        };
        parsed.push(parse_one_issuer_demand(id, dmd, decl.as_ref()));
    }
    let demand_facts: Vec<DemandFact<'_>> =
        parsed.iter().map(ParsedIssuerDemand::as_fact).collect();
    let empty_rounds = BTreeSet::new();
    let facts = LogFacts {
        role: EepRole::Issuer,
        versions: Vec::new(),
        forks: Vec::new(),
        open_rounds: &empty_rounds,
        demands: demand_facts,
    };
    let entries = derive(&facts, now);
    insert_entries(host, entries, now).await.map(|_| ()).map_err(|e| format!("{e:?}"))
}

/// Inserts one conflict entry when `resolve-return` sees a superseded version
/// with another cause. Unique by id; a repeat is a no-op.
pub(crate) async fn record_conflict<H: AppHost>(
    host: &H,
    entry: EepLogEntry,
) -> Result<(), String> {
    ensure_eep_log(host).await?;
    let payload = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
    let write = RecordWriteValue { id: entry.id, payload };
    AppDataLayer::create(host, EEP_LOG.to_string(), vec![write])
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn derive_issuer_entries(rows: &IssuerRows, now: u64) -> Vec<EepLogEntry> {
    let mut parsed_vers: Vec<(ParsedVersion, bool)> = Vec::new();
    for row in &rows.versions {
        if let Some(parsed) = ledger::parse_version_envelope(&row.envelope) {
            parsed_vers.push((parsed, row.caught_up));
        }
    }
    let parsed_forks: Vec<(&str, ParsedVersion)> = rows
        .forks
        .iter()
        .filter_map(|fork| {
            let parsed = ledger::parse_version_envelope(&fork.envelope)?;
            Some((fork.existing_record_id.as_str(), parsed))
        })
        .collect();
    let parsed_demands = parse_issuer_demands(&rows.demands, &rows.declines);

    let facts = LogFacts {
        role: EepRole::Issuer,
        versions: parsed_vers
            .iter()
            .map(|(v, caught_up)| VersionFact {
                record_id: &v.record_id,
                issued_at_secs: v.issued_at_secs,
                payload: &v.payload,
                caught_up: *caught_up,
            })
            .collect(),
        forks: parsed_forks
            .iter()
            .map(|(existing, other)| ForkFact {
                existing_record_id: existing,
                other: VersionFact {
                    record_id: &other.record_id,
                    issued_at_secs: other.issued_at_secs,
                    payload: &other.payload,
                    caught_up: false,
                },
            })
            .collect(),
        open_rounds: &rows.open_rounds,
        demands: parsed_demands.iter().map(ParsedIssuerDemand::as_fact).collect(),
    };
    derive(&facts, now)
}

fn derive_issuer_transfer_entries(rows: &IssuerRows, now: u64) -> Vec<EepLogEntry> {
    use syneroym_roym_core::{
        eep::log::{EepLogEvent, transfer_entry},
        statement::EepRole,
    };
    let mut out = Vec::new();
    for sig in &rows.ref_sigs {
        let Ok(env) = Envelope::from_json(&sig.envelope) else { continue };
        let Ok(p) = serde_json::from_value::<
            syneroym_roym_core::eep::transfer::EepReissueRefusalPayload,
        >(env.payload) else {
            continue;
        };
        let (currency, face) = rows
            .versions
            .iter()
            .find(|v| v.eep_id == sig.eep_id && v.version == sig.version)
            .map(|v| (v_envelope_currency(v), v_face(v)))
            .unwrap_or_default();
        out.push(transfer_entry(
            EepLogEvent::ReissueRefused,
            EepRole::Issuer,
            &sig.eep_id,
            sig.version,
            &p.holder_did,
            &currency,
            face,
            None,
            vec![sig.record_id.clone()],
            env.issued_at_secs,
            format!("refsig:{}:issuer:reissue-refused", sig.record_id),
        ));
    }
    let _ = now;
    out
}

fn v_envelope_currency(row: &crate::app::store::VersionRow) -> String {
    let env = Envelope::from_json(&row.envelope).ok();
    env.and_then(|e| serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(e.payload).ok())
        .map(|p| p.currency)
        .unwrap_or_default()
}

fn v_face(row: &crate::app::store::VersionRow) -> i64 {
    let env = Envelope::from_json(&row.envelope).ok();
    env.and_then(|e| serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(e.payload).ok())
        .map(|p| p.face_value_minor)
        .unwrap_or(0)
}

fn derive_holder_transfer_entries(rows: &HolderRows, now: u64) -> Vec<EepLogEntry> {
    use syneroym_roym_core::{
        eep::log::{EepLogEvent, transfer_entry},
        statement::EepRole,
    };
    let mut out = Vec::new();
    let mut terms = BTreeMap::new();
    for v in &rows.versions {
        terms.insert(
            (v.eep_id.clone(), v.version),
            (parse_currency(&v.envelope), parse_face(&v.envelope)),
        );
    }
    for (id, use_row) in &rows.lock_uses {
        if let crate::app::store::LockUse::Endorsed { record_id, envelope, part_minor, .. } =
            use_row
        {
            let Ok(env) = Envelope::from_json(envelope) else { continue };
            let Ok(p) = serde_json::from_value::<
                syneroym_roym_core::eep::transfer::EepEndorsementPayload,
            >(env.payload) else {
                continue;
            };
            let (currency, face) =
                terms.get(&(p.eep_id.clone(), p.version)).cloned().unwrap_or_default();
            let face = if let Some(part) = part_minor { *part } else { face };
            out.push(transfer_entry(
                EepLogEvent::EepPassed,
                EepRole::Holder,
                &p.eep_id,
                p.version,
                &p.to_did,
                &currency,
                face,
                Some(p.agreement),
                vec![record_id.clone()],
                env.issued_at_secs,
                format!("{id}:holder:eep-passed"),
            ));
        }
    }
    append_take_entries(rows, &terms, &mut out);
    append_lockanswer_entries(rows, &terms, &mut out);
    let _ = now;
    out
}

fn append_take_entries(
    rows: &HolderRows,
    terms: &BTreeMap<(String, u32), (String, i64)>,
    out: &mut Vec<EepLogEntry>,
) {
    use syneroym_roym_core::{
        eep::log::{EepLogEvent, transfer_entry},
        statement::EepRole,
    };
    for take in &rows.takes {
        let Ok(env) = Envelope::from_json(&take.endorsement_envelope) else { continue };
        let Ok(p) = serde_json::from_value::<
            syneroym_roym_core::eep::transfer::EepEndorsementPayload,
        >(env.payload) else {
            continue;
        };
        let (currency, face) =
            terms.get(&(p.eep_id.clone(), p.version)).cloned().unwrap_or_default();
        let face = if let Some(part) = p.part_minor { part } else { face };
        out.push(transfer_entry(
            EepLogEvent::EepTaken,
            EepRole::Holder,
            &p.eep_id,
            p.version,
            &p.from_did,
            &currency,
            face,
            Some(p.agreement),
            vec![take.endorsement_id.clone()],
            env.issued_at_secs,
            format!("take:{}:holder:eep-taken", take.endorsement_id),
        ));
        if let Some(answer) = &take.answer
            && answer.kind == "refused"
            && let Some(text) = answer.envelopes.first()
            && let Ok(renv) = Envelope::from_json(text)
        {
            out.push(transfer_entry(
                EepLogEvent::ReissueRefused,
                EepRole::Holder,
                &take.eep_id,
                take.version,
                &take.issuer_did,
                &currency,
                face,
                None,
                vec![answer.record_id.clone()],
                renv.issued_at_secs,
                format!("take:{}:holder:reissue-refused", take.endorsement_id),
            ));
        }
    }
}

fn append_lockanswer_entries(
    rows: &HolderRows,
    terms: &BTreeMap<(String, u32), (String, i64)>,
    out: &mut Vec<EepLogEntry>,
) {
    use syneroym_roym_core::{
        eep::log::{EepLogEvent, transfer_entry},
        statement::EepRole,
    };
    for answer in &rows.lock_answers {
        if answer.kind == "refusal"
            && let Ok(env) = Envelope::from_json(&answer.envelope)
        {
            let (eep_id, version, currency, face, counterparty) = serde_json::from_value::<
                syneroym_roym_core::eep::transfer::EepReissueRefusalPayload,
            >(env.payload.clone())
            .map(|p| {
                let (c, f) = terms.get(&(p.eep_id.clone(), p.version)).cloned().unwrap_or_default();
                (p.eep_id, p.version, c, f, p.issuer_did)
            })
            .unwrap_or_default();
            out.push(transfer_entry(
                EepLogEvent::ReissueRefused,
                EepRole::Holder,
                &eep_id,
                version,
                &counterparty,
                &currency,
                face,
                None,
                vec![answer.record_id.clone()],
                env.issued_at_secs,
                format!("lockanswer:{}:holder:reissue-refused", answer.record_id),
            ));
        }
    }
}

fn parse_currency(envelope: &str) -> String {
    let env = Envelope::from_json(envelope).ok();
    env.and_then(|e| serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(e.payload).ok())
        .map(|p| p.currency)
        .unwrap_or_default()
}

fn parse_face(envelope: &str) -> i64 {
    let env = Envelope::from_json(envelope).ok();
    env.and_then(|e| serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(e.payload).ok())
        .map(|p| p.face_value_minor)
        .unwrap_or(0)
}

fn derive_holder_entries(rows: &HolderRows, now: u64) -> Vec<EepLogEntry> {
    let parsed_vers = ledger::parse_versions(rows.versions.iter().map(|r| r.envelope.as_str()));
    let parsed_forks: Vec<(&str, ParsedVersion)> = rows
        .forks
        .iter()
        .filter_map(|fork| {
            let parsed = ledger::parse_version_envelope(&fork.envelope)?;
            Some((fork.existing_record_id.as_str(), parsed))
        })
        .collect();
    let mut terms_by_version: BTreeMap<(&str, u32), (String, i64)> = BTreeMap::new();
    for ver in &parsed_vers {
        terms_by_version.insert(
            (ver.payload.eep_id.as_str(), ver.payload.version),
            (ver.payload.currency.clone(), ver.payload.face_value_minor),
        );
    }
    let parsed_demands = parse_holder_demands(&rows.demands, &terms_by_version);
    let empty_rounds = BTreeSet::new();

    let facts = LogFacts {
        role: EepRole::Holder,
        versions: parsed_vers
            .iter()
            .map(|v| VersionFact {
                record_id: &v.record_id,
                issued_at_secs: v.issued_at_secs,
                payload: &v.payload,
                caught_up: false,
            })
            .collect(),
        forks: parsed_forks
            .iter()
            .map(|(existing, other)| ForkFact {
                existing_record_id: existing,
                other: VersionFact {
                    record_id: &other.record_id,
                    issued_at_secs: other.issued_at_secs,
                    payload: &other.payload,
                    caught_up: false,
                },
            })
            .collect(),
        open_rounds: &empty_rounds,
        demands: parsed_demands.iter().map(ParsedIssuerDemand::as_fact).collect(),
    };
    derive(&facts, now)
}

struct ParsedIssuerDemand {
    demand_record_id: String,
    signed_at_secs: u64,
    eep_id: String,
    version: u32,
    counterparty_did: String,
    currency: String,
    face_value_minor: i64,
    answer_by_secs: u64,
    answer: Option<ParsedDemandAnswer>,
}

struct ParsedDemandAnswer {
    quoted: bool,
    record_id: String,
    at_secs: u64,
}

impl ParsedIssuerDemand {
    fn as_fact(&self) -> DemandFact<'_> {
        DemandFact {
            demand_record_id: &self.demand_record_id,
            signed_at_secs: self.signed_at_secs,
            eep_id: &self.eep_id,
            version: self.version,
            counterparty_did: &self.counterparty_did,
            currency: &self.currency,
            face_value_minor: self.face_value_minor,
            answer_by_secs: self.answer_by_secs,
            answer: self.answer.as_ref().map(|a| DemandAnswerFact {
                quoted: a.quoted,
                record_id: &a.record_id,
                at_secs: a.at_secs,
            }),
        }
    }
}

fn parse_issuer_demands(
    demands: &[(String, IssuerDemandRow)],
    declines: &[(String, DeclineRow)],
) -> Vec<ParsedIssuerDemand> {
    let mut decl_by_demand: BTreeMap<&str, &DeclineRow> = BTreeMap::new();
    for (id, decl) in declines {
        if let Some(dmd_id) = id.strip_prefix("decline:") {
            decl_by_demand.insert(dmd_id, decl);
        }
    }
    demands
        .iter()
        .map(|(id, dmd)| {
            let demand_id = id.strip_prefix("dmd:").unwrap_or(id.as_str());
            let decl = decl_by_demand.get(demand_id).copied();
            parse_one_issuer_demand(id, dmd, decl)
        })
        .collect()
}

fn parse_one_issuer_demand(
    id: &str,
    dmd: &IssuerDemandRow,
    decl: Option<&DeclineRow>,
) -> ParsedIssuerDemand {
    let demand_record_id = id.strip_prefix("dmd:").unwrap_or(id).to_string();
    let signed_at_secs =
        Envelope::from_json(&dmd.envelope).map(|e| e.issued_at_secs).unwrap_or(dmd.reached_at_secs);
    let (currency, face_value_minor) = store::eep_terms(&dmd.version_envelope)
        .map_or_else(|| (String::new(), 0), |t| (t.currency, t.face_value_minor));
    let answer = issuer_demand_answer(dmd, decl);
    ParsedIssuerDemand {
        demand_record_id,
        signed_at_secs,
        eep_id: dmd.eep_id.clone(),
        version: dmd.version,
        counterparty_did: dmd.holder_did.clone(),
        currency,
        face_value_minor,
        answer_by_secs: dmd.answer_by_secs,
        answer,
    }
}

fn issuer_demand_answer(
    dmd: &IssuerDemandRow,
    decl: Option<&DeclineRow>,
) -> Option<ParsedDemandAnswer> {
    if dmd.state == "quoted" {
        let quote_id = dmd.quote_record_id.as_ref()?;
        let at_secs = dmd.answered_at_secs?;
        return Some(ParsedDemandAnswer { quoted: true, record_id: quote_id.clone(), at_secs });
    }
    if dmd.state == "declined" {
        let decl = decl?;
        if decl.coded {
            return None;
        }
        let env = Envelope::from_json(&decl.envelope).ok()?;
        let record_id = env.record_id().ok()?;
        return Some(ParsedDemandAnswer { quoted: false, record_id, at_secs: env.issued_at_secs });
    }
    None
}

fn parse_holder_demands(
    demands: &[(String, HolderDemandRow)],
    terms_by_version: &BTreeMap<(&str, u32), (String, i64)>,
) -> Vec<ParsedIssuerDemand> {
    demands
        .iter()
        .map(|(id, dmd)| {
            let demand_record_id = id.strip_prefix("demand:").unwrap_or(id.as_str()).to_string();
            let signed_at_secs =
                Envelope::from_json(&dmd.envelope).map(|e| e.issued_at_secs).unwrap_or(0);
            let (currency, face_value_minor) = terms_by_version
                .get(&(dmd.eep_id.as_str(), dmd.version))
                .cloned()
                .unwrap_or_default();
            let answer = dmd.answer.as_ref().and_then(|ans| {
                if ans.kind == "quote" {
                    Some(ParsedDemandAnswer {
                        quoted: true,
                        record_id: ans.record_id.clone(),
                        at_secs: ans.at_secs,
                    })
                } else if ans.kind == "decline" {
                    let is_coded = ans
                        .envelope
                        .as_deref()
                        .and_then(|raw| Envelope::from_json(raw).ok())
                        .and_then(|env| {
                            serde_json::from_value::<EepDeclinePayload>(env.payload).ok()
                        })
                        .is_some_and(|p| p.code.is_some());
                    if is_coded {
                        None
                    } else {
                        Some(ParsedDemandAnswer {
                            quoted: false,
                            record_id: ans.record_id.clone(),
                            at_secs: ans.at_secs,
                        })
                    }
                } else {
                    None
                }
            });
            ParsedIssuerDemand {
                demand_record_id,
                signed_at_secs,
                eep_id: dmd.eep_id.clone(),
                version: dmd.version,
                counterparty_did: dmd.issuer_did.clone(),
                currency,
                face_value_minor,
                answer_by_secs: dmd.answer_by_secs,
                answer,
            }
        })
        .collect()
}

async fn existing_entry_ids<H: AppHost>(host: &H) -> Reply<HashSet<String>> {
    let ids = paging::filter_map(host, EEP_LOG, None, |row| Some(row.id))
        .await
        .map_err(Response::internal_error)?;
    Ok(ids.into_iter().collect())
}

async fn insert_entries<H: AppHost>(
    host: &H,
    mut entries: Vec<EepLogEntry>,
    now: u64,
) -> Reply<u32> {
    let mut made = 0u32;
    for entry in &mut entries {
        if entry.recorded_at_secs == 0 {
            entry.recorded_at_secs = now;
        }
    }
    for chunk in entries.chunks(MAX_BATCH_SIZE) {
        let mut writes = Vec::with_capacity(chunk.len());
        for entry in chunk {
            let payload =
                serde_json::to_vec(entry).map_err(|e| Response::internal_error(e.to_string()))?;
            writes.push(RecordWriteValue { id: entry.id.clone(), payload });
        }
        match AppDataLayer::create(host, EEP_LOG.to_string(), writes).await {
            Ok(None) => made = made.saturating_add(chunk.len() as u32),
            Ok(Some(_)) => {
                // Another derive raced on this batch; insert one by one and
                // skip only existing ids.
                for entry in chunk {
                    let payload = serde_json::to_vec(entry)
                        .map_err(|e| Response::internal_error(e.to_string()))?;
                    let single = vec![RecordWriteValue { id: entry.id.clone(), payload }];
                    match AppDataLayer::create(host, EEP_LOG.to_string(), single).await {
                        Ok(None) => made = made.saturating_add(1),
                        Ok(Some(_)) => {}
                        Err(e) => return Err(Response::internal_error(e.to_string())),
                    }
                }
            }
            Err(e) => return Err(Response::internal_error(e.to_string())),
        }
    }
    Ok(made)
}
