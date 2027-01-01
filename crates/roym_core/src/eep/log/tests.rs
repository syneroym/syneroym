use std::collections::BTreeSet;

use super::{
    DemandAnswerFact, DemandFact, EepLogEntry, EepLogEvent, ForkFact, ForkPositionSource, LogFacts,
    PositionSource, VersionFact, derive, positions, statement_events,
};
use crate::{
    eep::{Cause, EepPayload, EepStatus, SplitPartRef},
    statement::EepRole,
};

fn sample_payload(
    eep_id: &str,
    version: u32,
    status: EepStatus,
    cause: Cause,
    expires_at_secs: u64,
) -> EepPayload {
    EepPayload {
        eep_id: eep_id.to_string(),
        version,
        prior: (version > 1).then(|| format!("rec_prior_{eep_id}_{}", version - 1)),
        status,
        issuer_did: "did:key:issuer".to_string(),
        holder_did: "did:key:holder".to_string(),
        issuer_address: "addr_issuer".to_string(),
        currency: "INR".to_string(),
        face_value_minor: 5000,
        expires_at_secs,
        transferable: false,
        home_exchange: None,
        cause,
    }
}

fn version_fact<'a>(
    record_id: &'a str,
    issued_at_secs: u64,
    payload: &'a EepPayload,
    caught_up: bool,
) -> VersionFact<'a> {
    VersionFact { record_id, issued_at_secs, payload, caught_up }
}

fn cause_payloads() -> Vec<EepPayload> {
    vec![
        sample_payload(
            "eep_1",
            1,
            EepStatus::Live,
            Cause::Issued { agreement: "rec_agr1".to_string(), commitment_id: "c1".to_string() },
            9000,
        ),
        sample_payload(
            "eep_1",
            2,
            EepStatus::Live,
            Cause::Reinstated {
                agreement: "rec_agr2".to_string(),
                commitment_id: "c2".to_string(),
            },
            9000,
        ),
        sample_payload(
            "eep_1",
            3,
            EepStatus::Closed,
            Cause::Returned { agreement: "rec_agr3".to_string(), commitment_id: "c3".to_string() },
            9000,
        ),
        sample_payload(
            "eep_2",
            2,
            EepStatus::Closed,
            Cause::Split {
                request: "rec_sreq".to_string(),
                parts: vec![SplitPartRef {
                    eep_id: "eep_3".to_string(),
                    face_value_minor: 2500,
                    holder_did: "did:key:holder".to_string(),
                }],
                endorsement: None,
            },
            9000,
        ),
        sample_payload(
            "eep_3",
            1,
            EepStatus::Live,
            Cause::SplitPart { parent: "eep_2".to_string(), parent_version: 1, part: 1, parts: 2 },
            9000,
        ),
        sample_payload(
            "eep_4",
            2,
            EepStatus::Live,
            Cause::Reinstated {
                agreement: "rec_agr4".to_string(),
                commitment_id: "c4".to_string(),
            },
            9000,
        ),
    ]
}

#[test]
fn derive_names_each_version_by_its_cause_for_both_roles() {
    let ps = cause_payloads();
    let versions = vec![
        version_fact("rec_v1", 100, &ps[0], false),
        version_fact("rec_v2", 200, &ps[1], false),
        version_fact("rec_v3", 300, &ps[2], false),
        version_fact("rec_vs", 400, &ps[3], false),
        version_fact("rec_vp", 401, &ps[4], false),
        version_fact("rec_vc", 500, &ps[5], true),
    ];
    let rounds = BTreeSet::new();

    let issuer_entries = derive(
        &LogFacts {
            role: EepRole::Issuer,
            versions,
            forks: vec![],
            open_rounds: &rounds,
            demands: vec![],
        },
        1000,
    );
    let by_id = |id: &str| issuer_entries.iter().find(|e| e.id == id).cloned().unwrap();
    assert_eq!(issuer_entries.len(), 6);
    assert_eq!(by_id("eep_1:1:eep-issued").event, EepLogEvent::EepIssued);
    assert_eq!(by_id("eep_1:1:eep-issued").counterparty_did, "did:key:holder");
    assert_eq!(by_id("eep_1:1:eep-issued").agreement.as_deref(), Some("rec_agr1"));
    assert_eq!(by_id("eep_1:1:eep-issued").occurred_at_secs, 100);
    assert_eq!(by_id("eep_1:1:eep-issued").records, vec!["rec_v1"]);
    assert_eq!(by_id("eep_1:2:eep-reinstated").event, EepLogEvent::EepReinstated);
    assert_eq!(by_id("eep_1:3:eep-returned").event, EepLogEvent::EepReturned);
    assert_eq!(by_id("eep_2:2:eep-split").agreement, None);
    assert_eq!(by_id("eep_3:1:eep-split-part").event, EepLogEvent::EepSplitPart);
    assert_eq!(by_id("eep_4:2:eep-caught-up").event, EepLogEvent::EepCaughtUp);
    assert_eq!(by_id("eep_4:2:eep-caught-up").agreement.as_deref(), Some("rec_agr4"));

    let holder_entries = derive(
        &LogFacts {
            role: EepRole::Holder,
            versions: vec![version_fact("rec_v1", 100, &ps[0], false)],
            forks: vec![],
            open_rounds: &rounds,
            demands: vec![],
        },
        1000,
    );
    assert_eq!(holder_entries[0].id, "eep_1:1:eep-received");
    assert_eq!(holder_entries[0].event, EepLogEvent::EepReceived);
    assert_eq!(holder_entries[0].counterparty_did, "did:key:issuer");
}

#[test]
fn expired_waits_for_a_free_claim_on_the_issuer() {
    let p_live = sample_payload(
        "eep_1",
        1,
        EepStatus::Live,
        Cause::Issued { agreement: "rec_agr1".to_string(), commitment_id: "c1".to_string() },
        500,
    );
    let p_closed = sample_payload(
        "eep_2",
        2,
        EepStatus::Closed,
        Cause::Returned { agreement: "rec_agr2".to_string(), commitment_id: "c2".to_string() },
        500,
    );
    let mut open_rounds = BTreeSet::new();
    open_rounds.insert(("eep_1".to_string(), 1));

    let issuer_claimed = derive(
        &LogFacts {
            role: EepRole::Issuer,
            versions: vec![
                VersionFact {
                    record_id: "rec_1",
                    issued_at_secs: 100,
                    payload: &p_live,
                    caught_up: false,
                },
                VersionFact {
                    record_id: "rec_2",
                    issued_at_secs: 200,
                    payload: &p_closed,
                    caught_up: false,
                },
            ],
            forks: vec![],
            open_rounds: &open_rounds,
            demands: vec![],
        },
        600,
    );
    assert!(!issuer_claimed.iter().any(|e| e.event == EepLogEvent::EepExpired));

    let holder_expired = derive(
        &LogFacts {
            role: EepRole::Holder,
            versions: vec![VersionFact {
                record_id: "rec_1",
                issued_at_secs: 100,
                payload: &p_live,
                caught_up: false,
            }],
            forks: vec![],
            open_rounds: &open_rounds,
            demands: vec![],
        },
        600,
    );
    let holder_exp = holder_expired.iter().find(|e| e.event == EepLogEvent::EepExpired).unwrap();
    assert_eq!(holder_exp.occurred_at_secs, 500);

    let empty = BTreeSet::new();
    let issuer_freed = derive(
        &LogFacts {
            role: EepRole::Issuer,
            versions: vec![
                VersionFact {
                    record_id: "rec_1",
                    issued_at_secs: 100,
                    payload: &p_live,
                    caught_up: false,
                },
                VersionFact {
                    record_id: "rec_2",
                    issued_at_secs: 200,
                    payload: &p_closed,
                    caught_up: false,
                },
            ],
            forks: vec![],
            open_rounds: &empty,
            demands: vec![],
        },
        600,
    );
    let exp: Vec<_> = issuer_freed.iter().filter(|e| e.event == EepLogEvent::EepExpired).collect();
    assert_eq!(exp.len(), 1);
    assert_eq!(exp[0].id, "eep_1:1:eep-expired");
    assert_eq!(exp[0].occurred_at_secs, 500);
}

#[test]
fn two_forks_of_one_version_give_two_entries() {
    let p_a = sample_payload(
        "eep_1",
        2,
        EepStatus::Live,
        Cause::Reinstated { agreement: "rec_a".to_string(), commitment_id: "c1".to_string() },
        9000,
    );
    let p_b = sample_payload(
        "eep_1",
        2,
        EepStatus::Live,
        Cause::Reinstated { agreement: "rec_b".to_string(), commitment_id: "c1".to_string() },
        9000,
    );
    let p_stale = sample_payload(
        "eep_2",
        3,
        EepStatus::Live,
        Cause::Reinstated { agreement: "rec_c".to_string(), commitment_id: "c1".to_string() },
        9000,
    );
    let empty = BTreeSet::new();
    let entries = derive(
        &LogFacts {
            role: EepRole::Issuer,
            versions: vec![],
            forks: vec![
                ForkFact {
                    existing_record_id: "rec_orig",
                    other: VersionFact {
                        record_id: "rec_fork_1",
                        issued_at_secs: 210,
                        payload: &p_a,
                        caught_up: false,
                    },
                },
                ForkFact {
                    existing_record_id: "rec_orig",
                    other: VersionFact {
                        record_id: "rec_fork_2",
                        issued_at_secs: 220,
                        payload: &p_b,
                        caught_up: false,
                    },
                },
                ForkFact {
                    existing_record_id: "rec_post_restore",
                    other: VersionFact {
                        record_id: "rec_stale_3",
                        issued_at_secs: 230,
                        payload: &p_stale,
                        caught_up: false,
                    },
                },
            ],
            open_rounds: &empty,
            demands: vec![],
        },
        500,
    );
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].id, "eep_1:2:eep-forked:rec_fork_1");
    assert_eq!(entries[0].records, vec!["rec_orig", "rec_fork_1"]);
    assert_eq!(entries[1].id, "eep_1:2:eep-forked:rec_fork_2");
    assert_eq!(entries[2].id, "eep_2:3:eep-forked:rec_stale_3");
    assert_eq!(entries[2].version, 3);
}

#[test]
fn demand_events_follow_the_answer() {
    let empty = BTreeSet::new();
    let demands = vec![
        DemandFact {
            demand_record_id: "rec_d1",
            signed_at_secs: 100,
            eep_id: "eep_1",
            version: 1,
            counterparty_did: "did:key:holder",
            currency: "INR",
            face_value_minor: 5000,
            answer_by_secs: 700,
            answer: Some(DemandAnswerFact { quoted: true, record_id: "rec_q1", at_secs: 300 }),
        },
        DemandFact {
            demand_record_id: "rec_d2",
            signed_at_secs: 110,
            eep_id: "eep_1",
            version: 1,
            counterparty_did: "did:key:holder",
            currency: "INR",
            face_value_minor: 5000,
            answer_by_secs: 710,
            answer: Some(DemandAnswerFact { quoted: false, record_id: "rec_dec2", at_secs: 400 }),
        },
        DemandFact {
            demand_record_id: "rec_d3",
            signed_at_secs: 120,
            eep_id: "eep_1",
            version: 1,
            counterparty_did: "did:key:holder",
            currency: "INR",
            face_value_minor: 5000,
            answer_by_secs: 720,
            answer: None,
        },
        DemandFact {
            demand_record_id: "rec_d4",
            signed_at_secs: 130,
            eep_id: "eep_1",
            version: 1,
            counterparty_did: "did:key:holder",
            currency: "INR",
            face_value_minor: 5000,
            answer_by_secs: 730,
            answer: Some(DemandAnswerFact { quoted: true, record_id: "rec_q4", at_secs: 900 }),
        },
    ];

    let issuer_entries = derive(
        &LogFacts {
            role: EepRole::Issuer,
            versions: vec![],
            forks: vec![],
            open_rounds: &empty,
            demands,
        },
        1000,
    );
    let ids: Vec<&str> = issuer_entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "rec_d1:demand-quoted",
            "rec_d1:demand-received",
            "rec_d2:demand-declined",
            "rec_d2:demand-received",
            "rec_d3:demand-received",
            "rec_d3:demand-unanswered",
            "rec_d4:demand-quoted",
            "rec_d4:demand-received",
            "rec_d4:demand-unanswered",
        ]
    );
    let holder_entries = derive(
        &LogFacts {
            role: EepRole::Holder,
            versions: vec![],
            forks: vec![],
            open_rounds: &empty,
            demands: vec![DemandFact {
                demand_record_id: "rec_d_coded",
                signed_at_secs: 100,
                eep_id: "eep_1",
                version: 1,
                counterparty_did: "did:key:issuer",
                currency: "INR",
                face_value_minor: 5000,
                answer_by_secs: 800,
                answer: None,
            }],
        },
        500,
    );
    assert_eq!(holder_entries.len(), 1);
    assert_eq!(holder_entries[0].id, "rec_d_coded:demand-sent");
}

#[test]
fn positions_follow_the_four_rules_and_count_both_fork_versions() {
    let issued_live = |eep_id: &str, agr: &str, exp: u64| {
        sample_payload(
            eep_id,
            1,
            EepStatus::Live,
            Cause::Issued { agreement: agr.to_string(), commitment_id: "c1".to_string() },
            exp,
        )
    };
    let p_at_t = issued_live("eep_at_t", "a1", 2000);
    let p_exp_t = issued_live("eep_exp_t", "a2", 1000);
    let p_closed_v1 = issued_live("eep_closed", "a3", 2000);
    let p_closed_v2 = sample_payload(
        "eep_closed",
        2,
        EepStatus::Closed,
        Cause::Returned { agreement: "a4".to_string(), commitment_id: "c1".to_string() },
        2000,
    );
    let mut p_other_holder = issued_live("eep_other_holder", "a5", 2000);
    p_other_holder.holder_did = "did:key:someone_else".to_string();
    let p_live = issued_live("eep_live", "a6", 2000);
    let p_fork_same = issued_live("eep_live", "a6_fork", 2000);
    let p_fork_stale = sample_payload(
        "eep_live",
        2,
        EepStatus::Live,
        Cause::Reinstated { agreement: "a6_stale".to_string(), commitment_id: "c1".to_string() },
        2000,
    );

    let versions = [
        PositionSource { record_id: "rec_at_t", issued_at_secs: 1000, payload: &p_at_t },
        PositionSource { record_id: "rec_exp_t", issued_at_secs: 500, payload: &p_exp_t },
        PositionSource { record_id: "rec_c1", issued_at_secs: 500, payload: &p_closed_v1 },
        PositionSource { record_id: "rec_c2", issued_at_secs: 800, payload: &p_closed_v2 },
        PositionSource { record_id: "rec_other", issued_at_secs: 500, payload: &p_other_holder },
        PositionSource { record_id: "rec_live", issued_at_secs: 500, payload: &p_live },
    ];
    let forks = [
        ForkPositionSource {
            source: PositionSource {
                record_id: "rec_fork_same",
                issued_at_secs: 500,
                payload: &p_fork_same,
            },
            existing_version: 1,
        },
        ForkPositionSource {
            source: PositionSource {
                record_id: "rec_fork_stale",
                issued_at_secs: 500,
                payload: &p_fork_stale,
            },
            existing_version: 1,
        },
    ];

    let holder_pos = positions(EepRole::Holder, "did:key:holder", &versions, &forks, 1000, 1000);
    let holder_ids: Vec<&str> = holder_pos.iter().map(|p| p.record_id.as_str()).collect();
    assert_eq!(holder_ids, vec!["rec_fork_same", "rec_live"]);

    let issuer_pos = positions(EepRole::Issuer, "did:key:issuer", &versions, &forks, 1000, 1000);
    let issuer_ids: Vec<&str> = issuer_pos.iter().map(|p| p.record_id.as_str()).collect();
    assert_eq!(issuer_ids, vec!["rec_fork_same", "rec_live", "rec_other"]);
}

#[test]
fn statement_events_keep_only_what_no_row_shows() {
    let mk = |id: &str, occurred_at_secs: u64, event: EepLogEvent| EepLogEntry {
        id: id.to_string(),
        occurred_at_secs,
        recorded_at_secs: 999,
        event,
        role: EepRole::Issuer,
        eep_id: "eep_1".to_string(),
        version: 1,
        counterparty_did: "did:key:holder".to_string(),
        currency: "INR".to_string(),
        face_value_minor: 1000,
        agreement: None,
        records: vec!["rec_1".to_string()],
    };
    let entries = vec![
        mk("e_before", 999, EepLogEvent::EepSplit),
        mk("e_issued", 1000, EepLogEvent::EepIssued),
        mk("e_received", 1000, EepLogEvent::EepReceived),
        mk("e_returned", 1000, EepLogEvent::EepReturned),
        mk("e_demand", 1000, EepLogEvent::DemandQuoted),
        mk("e_reinstate", 1000, EepLogEvent::EepReinstated),
        mk("e_split", 1100, EepLogEvent::EepSplit),
        mk("e_part", 1200, EepLogEvent::EepSplitPart),
        mk("e_expired", 1300, EepLogEvent::EepExpired),
        mk("e_caught", 1400, EepLogEvent::EepCaughtUp),
        mk("e_fork", 1500, EepLogEvent::EepForked),
        mk("e_conflict", 1600, EepLogEvent::EepConflict),
        mk("e_at_to", 2000, EepLogEvent::EepExpired),
    ];
    let kept = statement_events(&entries, 1000, 2000);
    let events: Vec<EepLogEvent> = kept.iter().map(|e| e.event).collect();
    assert_eq!(
        events,
        vec![
            EepLogEvent::EepReinstated,
            EepLogEvent::EepSplit,
            EepLogEvent::EepSplitPart,
            EepLogEvent::EepExpired,
            EepLogEvent::EepCaughtUp,
            EepLogEvent::EepForked,
            EepLogEvent::EepConflict,
        ]
    );
}
