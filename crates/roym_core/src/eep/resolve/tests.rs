use crate::{
    deal::{
        Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind,
        transition::{self, CommitmentState},
    },
    eep::{self, resolve::Resolution},
    lang::LangTag,
    progress::CommitmentProgress,
    transaction::DealRole,
};

fn lang() -> LangTag {
    LangTag::parse("en").expect("valid tag")
}

fn commitment(id: &str, kind: CommitmentKind) -> Commitment {
    let (resource_kind, declared_value_minor) = match kind {
        CommitmentKind::Fulfilment => (ResourceKind::GoodsOrService, 100),
        CommitmentKind::Currency => (ResourceKind::Currency, 100),
        CommitmentKind::EepIssue => (ResourceKind::Eep, 100),
        CommitmentKind::EepReturn | CommitmentKind::EepTransfer => (ResourceKind::Eep, 100),
    };
    Commitment {
        commitment_id: id.to_string(),
        giver: DealRole::QuoteAuthor,
        resource_kind,
        kind,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "item"),
        declared_value_minor,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: (kind == CommitmentKind::EepReturn)
            .then(|| {
                serde_json::json!({
                    "eep_id": "eep_1",
                    "version": 1,
                    "eep_record": "rec_1",
                    "face_value_minor": 100,
                })
            })
            .or_else(|| {
                (kind == CommitmentKind::EepTransfer).then(|| {
                    serde_json::json!({
                        "eep_id": "eep_1",
                        "version": 1,
                        "eep_record": "rec_1",
                        "issuer_did": "did:key:zI",
                        "face_value_minor": 100,
                        "version_envelope": "{}",
                        "refusals": [],
                    })
                })
            }),
    }
}

fn deal(commitments: Vec<Commitment>) -> DealTerms {
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: 2_000_000,
        home_exchange: None,
        category: None,
        commitments,
        intent_id: None,
        scope: LocalText::plain(lang(), "Scope"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    }
}

fn progress(id: &str, state: CommitmentState, claimed: Option<bool>) -> CommitmentProgress {
    CommitmentProgress {
        commitment_id: id.to_string(),
        state,
        reason: None,
        claimed,
        halves: Vec::new(),
    }
}

/// An independent statement of the rule for the table below.
fn expected(
    items: &[(CommitmentKind, CommitmentState, Option<bool>)],
    last_resort: bool,
    own_half: impl Fn(&str) -> bool,
) -> Resolution {
    let mut not_final = false;
    let mut not_claimed = false;
    for (index, (kind, state, claimed)) in items.iter().enumerate() {
        if matches!(state, CommitmentState::Failed | CommitmentState::Cancelled) {
            return Resolution::NotReached;
        }
        let final_now = transition::is_final(*state);
        not_final |= !final_now;
        let unconfirmed =
            *state == CommitmentState::EndedUnconfirmed || (last_resort && !final_now);
        if !unconfirmed {
            continue;
        }
        let unclaimed = if *kind == CommitmentKind::EepIssue {
            true
        } else if last_resort {
            !own_half(&format!("c{index}"))
        } else {
            *claimed == Some(false)
        };
        not_claimed |= unclaimed;
    }
    if not_final && !last_resort {
        Resolution::NotYet
    } else if not_claimed {
        Resolution::Reinstate
    } else {
        Resolution::Close
    }
}

#[test]
fn resolve_follows_the_rule_for_each_combination_of_states() {
    let states = [
        CommitmentState::Promised,
        CommitmentState::Claimed,
        CommitmentState::Fulfilled,
        CommitmentState::Acknowledged,
        CommitmentState::Issued,
        CommitmentState::Closed,
        CommitmentState::Reinstated,
        CommitmentState::EndedUnconfirmed,
        CommitmentState::Failed,
        CommitmentState::Cancelled,
    ];
    let kinds = [CommitmentKind::Fulfilment, CommitmentKind::Currency, CommitmentKind::EepIssue];
    let claims = [None, Some(false), Some(true)];

    for kind in kinds {
        for state in states {
            for claimed in claims {
                for last_resort in [false, true] {
                    let terms = deal(vec![commitment("c0", kind)]);
                    let progress = [progress("c0", state, claimed)];
                    let own = |_: &str| claimed == Some(true);
                    let items = [(kind, state, claimed)];
                    assert_eq!(
                        eep::resolve::resolve(
                            &terms,
                            DealRole::QuoteAuthor,
                            &progress,
                            last_resort,
                            own
                        ),
                        expected(&items, last_resort, own),
                        "{kind:?} {state:?} claimed={claimed:?} last_resort={last_resort}"
                    );
                }
            }
        }
    }
}

#[test]
fn resolve_reads_every_pair_and_triple_of_issuer_given_commitments() {
    let states = [
        CommitmentState::Promised,
        CommitmentState::Fulfilled,
        CommitmentState::EndedUnconfirmed,
        CommitmentState::Failed,
        CommitmentState::Cancelled,
    ];
    let kinds = [CommitmentKind::Fulfilment, CommitmentKind::Currency, CommitmentKind::EepIssue];

    for (a_kind, a_state) in kinds.iter().flat_map(|k| states.iter().map(move |s| (*k, *s))) {
        for (b_kind, b_state) in kinds.iter().flat_map(|k| states.iter().map(move |s| (*k, *s))) {
            for last_resort in [false, true] {
                let terms = deal(vec![commitment("c0", a_kind), commitment("c1", b_kind)]);
                let progress =
                    [progress("c0", a_state, Some(false)), progress("c1", b_state, Some(false))];
                let items = [(a_kind, a_state, Some(false)), (b_kind, b_state, Some(false))];
                let own = |_: &str| false;
                assert_eq!(
                    eep::resolve::resolve(
                        &terms,
                        DealRole::QuoteAuthor,
                        &progress,
                        last_resort,
                        own
                    ),
                    expected(&items, last_resort, own),
                    "{a_kind:?} {a_state:?} + {b_kind:?} {b_state:?} last_resort={last_resort}"
                );
            }
        }
    }

    // One triple, so a mix of three states is covered too.
    let terms = deal(vec![
        commitment("c0", CommitmentKind::Fulfilment),
        commitment("c1", CommitmentKind::Currency),
        commitment("c2", CommitmentKind::EepIssue),
    ]);
    let progress = [
        progress("c0", CommitmentState::Fulfilled, None),
        progress("c1", CommitmentState::EndedUnconfirmed, Some(false)),
        progress("c2", CommitmentState::Promised, None),
    ];
    let items = [
        (CommitmentKind::Fulfilment, CommitmentState::Fulfilled, None),
        (CommitmentKind::Currency, CommitmentState::EndedUnconfirmed, Some(false)),
        (CommitmentKind::EepIssue, CommitmentState::Promised, None),
    ];
    let own = |_: &str| false;
    assert_eq!(
        eep::resolve::resolve(&terms, DealRole::QuoteAuthor, &progress, false, own),
        expected(&items, false, own)
    );
    assert_eq!(
        eep::resolve::resolve(&terms, DealRole::QuoteAuthor, &progress, true, own),
        expected(&items, true, own)
    );
}

#[test]
fn resolve_ignores_returns_and_the_other_partys_commitments() {
    let terms = deal(vec![commitment("c0", CommitmentKind::EepReturn), {
        let mut c = commitment("c1", CommitmentKind::Fulfilment);
        c.giver = DealRole::Counterparty;
        c
    }]);
    assert_eq!(
        eep::resolve::resolve(&terms, DealRole::QuoteAuthor, &[], false, |_| false),
        Resolution::Close
    );
}

#[test]
fn resolve_closes_a_pure_set_off() {
    let terms = deal(vec![commitment("c0", CommitmentKind::EepReturn)]);
    assert_eq!(
        eep::resolve::resolve(&terms, DealRole::QuoteAuthor, &[], false, |_| false),
        Resolution::Close
    );
    assert_eq!(
        eep::resolve::resolve(&terms, DealRole::QuoteAuthor, &[], true, |_| false),
        Resolution::Close
    );
}

#[test]
fn a_return_beside_a_transfer_follows_its_end() {
    let terms = |_state: CommitmentState| {
        deal(vec![
            commitment("c0", CommitmentKind::EepReturn),
            commitment("c1", CommitmentKind::EepTransfer),
        ])
    };
    let progress_for =
        |state| vec![progress("c0", CommitmentState::Promised, None), progress("c1", state, None)];
    let t = terms(CommitmentState::Promised);
    assert_eq!(
        super::resolve(
            &t,
            DealRole::QuoteAuthor,
            &progress_for(CommitmentState::Reissued),
            false,
            |_| false
        ),
        Resolution::Close
    );
    assert_eq!(
        super::resolve(
            &t,
            DealRole::QuoteAuthor,
            &progress_for(CommitmentState::Refused),
            false,
            |_| false
        ),
        Resolution::NotReached
    );
    assert_eq!(
        super::resolve(
            &t,
            DealRole::QuoteAuthor,
            &progress_for(CommitmentState::EndedUnconfirmed),
            false,
            |_| false
        ),
        Resolution::Reinstate
    );
    assert_eq!(
        super::resolve(
            &t,
            DealRole::QuoteAuthor,
            &progress_for(CommitmentState::Cancelled),
            false,
            |_| false
        ),
        Resolution::NotReached
    );
}
