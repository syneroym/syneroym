//! Answers that carry friend exchanges' results.

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    browse::{BrowseOutput, BrowseQuery, BrowseResult, SourceError},
    membership::{MembershipLabel, MembershipPair},
    method::exchange::{
        FriendRef,
        friends::{PartOutcome, SearchPart},
    },
};

use super::helpers::{
    FakeProxy, build_max_evidence, canned_browse_result, canned_pair, sign_offering_with_version,
    sign_test_offering, sign_test_offering_with_issuer,
};
use crate::{Gathered, Source, TrustedIssuer, find};

const OWN: &str = "did:key:zOwn";
const OTHER: &str = "did:key:zOther";
const BOB: &str = "did:key:zBob";
const CARA: &str = "did:key:zCara";
const DAN: &str = "did:key:zDan";
const EVE: &str = "did:key:zEve";
const FRIENDS: [&str; 4] = [BOB, CARA, DAN, EVE];
const NOW: u64 = 1_800_000_000;

struct Offer {
    intent_id: String,
    record_id: String,
    envelope: String,
}

impl Offer {
    fn new(n: usize) -> Self {
        let slug = format!("offer-{n}");
        let (intent_id, record_id, envelope) = sign_test_offering(&slug, "Hedge", NOW);
        Self { intent_id, record_id, envelope }
    }

    /// One copy of this offering, held by the named exchanges.
    fn held_by(&self, names: &[&str]) -> BrowseResult {
        let mut result =
            canned_browse_result(&self.intent_id, &self.record_id, &self.envelope, NOW);
        result.sources = names.iter().map(ToString::to_string).collect();
        result
    }

    /// A copy a friend claims is newer, with an envelope that fails.
    fn bad_copy(&self, friend: &str) -> BrowseResult {
        let mut result = self.held_by(&[friend]);
        result.issued_at_secs = NOW + 100;
        result.envelope = "{}".to_string();
        result
    }
}

fn part(friend: &str) -> SearchPart {
    SearchPart {
        source: friend.to_string(),
        outcome: PartOutcome::Ok,
        next_cursor: None,
        memberships: Vec::new(),
        parts: Vec::new(),
    }
}

fn answer(results: Vec<BrowseResult>, friends: &[&str]) -> BrowseOutput {
    BrowseOutput { results, parts: friends.iter().map(|f| part(f)).collect(), ..Default::default() }
}

async fn run(answers: Vec<(&str, BrowseOutput)>, trusted: &[TrustedIssuer]) -> Gathered {
    let sources: Vec<Source> =
        answers.iter().map(|(address, _)| Source { address: (*address).to_string() }).collect();
    let replies = answers
        .into_iter()
        .map(
            |(_, output)| Ok(json!({ "jsonrpc": "2.0", "result": output, "id": null }).to_string()),
        )
        .collect();
    let proxy = FakeProxy::new(Ok(replies));
    find(&proxy, None, &sources, &BrowseQuery::default(), 1, trusted, NOW).await.unwrap()
}

fn source_names(gathered: &Gathered, hit: usize) -> Vec<(&str, Option<&str>)> {
    gathered.page.hits[hit]
        .sources
        .iter()
        .map(|source| (source.source.as_str(), source.via.as_deref()))
        .collect()
}

fn parts_of(gathered: &Gathered) -> Vec<(&str, u32, u32, bool)> {
    gathered.page.outcomes[0]
        .parts
        .iter()
        .map(|p| (p.source.as_str(), p.verified, p.refused, p.truncated))
        .collect()
}

#[tokio::test]
async fn a_result_names_the_exchange_that_answered_before_its_friend() {
    let (both, far) = (Offer::new(1), Offer::new(2));
    let mut output = answer(vec![both.held_by(&[OWN, BOB]), far.held_by(&[BOB])], &[BOB, CARA]);
    output.parts[0].next_cursor = Some("more".to_string());
    output.parts[1].outcome = PartOutcome::TimedOut;
    let gathered = run(vec![(OWN, output)], &[]).await;

    assert_eq!(source_names(&gathered, 0), vec![(OWN, None), (BOB, Some(OWN))]);
    assert_eq!(source_names(&gathered, 1), vec![(BOB, Some(OWN))]);
    assert_eq!(gathered.page.outcomes[0].verified, 1);
    assert_eq!(parts_of(&gathered), vec![(BOB, 1, 0, false), (CARA, 0, 0, false)]);
    let report = &gathered.page.outcomes[0];
    assert_eq!(report.parts[0].next_cursor.as_deref(), Some("more"));
    assert_eq!(report.parts[1].outcome, PartOutcome::TimedOut);
}

#[tokio::test]
async fn one_friends_evidence_never_labels_another_friends_result() {
    let issuer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    let member = Identity::generate().unwrap();
    let member_did = substrate::derive_did_key(&member.public_key());
    let sign = |slug: &str| {
        let (intent_id, record_id, envelope) =
            sign_test_offering_with_issuer(&member, &member_did, slug, "Hedge", NOW);
        Offer { intent_id, record_id, envelope }
    };
    let (bobs, caras) = (sign("bobs"), sign("caras"));
    let evidence = build_max_evidence(&issuer, &issuer_did, &member_did, &bobs.intent_id, NOW);
    let mut output = answer(vec![bobs.held_by(&[BOB]), caras.held_by(&[CARA])], &[BOB, CARA]);
    let pair: MembershipPair = canned_pair(&member_did, &issuer_did, evidence);
    output.parts[0].memberships = vec![pair];
    let trusted = [TrustedIssuer { issuer_did: issuer_did.clone(), label: "Guild".to_string() }];
    let gathered = run(vec![(OWN, output)], &trusted).await;

    let labels: Vec<_> =
        gathered.page.hits.iter().map(|hit| hit.sources[0].membership.clone().unwrap()).collect();
    assert!(matches!(labels[0], MembershipLabel::Verdict { .. }), "{labels:?}");
    assert_eq!(labels[1], MembershipLabel::NoCredential);
    assert!(gathered.evidence.iter().all(|held| held.source == BOB), "{:?}", gathered.evidence);
}

#[tokio::test]
async fn a_friends_false_newer_copy_is_refused_and_the_own_copy_still_shows() {
    let offer = Offer::new(1);
    let output = answer(vec![offer.held_by(&[]), offer.bad_copy(BOB)], &[BOB]);
    let gathered = run(vec![(OWN, output)], &[]).await;

    assert_eq!(gathered.page.hits.len(), 1);
    assert_eq!(source_names(&gathered, 0), vec![(OWN, None)]);
    assert_eq!(gathered.page.refused[0].sources, vec![BOB.to_string()]);
    assert_eq!(gathered.page.outcomes[0].refused, 0);
    assert_eq!(parts_of(&gathered), vec![(BOB, 0, 1, false)]);
}

#[tokio::test]
async fn an_answer_that_breaks_a_limit_is_unreadable_and_the_others_stay() {
    let offer = Offer::new(1);
    let names = |names: &[&str], friends: &[&str]| answer(vec![offer.held_by(names)], friends);
    let five = [BOB, CARA, DAN, EVE, "did:key:zFay"];
    let cases = [
        ("five parts", answer(Vec::new(), &five)),
        ("a part twice", answer(Vec::new(), &[BOB, BOB])),
        ("a part that is no address", answer(Vec::new(), &["bob"])),
        ("the exchange as its own part", answer(Vec::new(), &[OWN])),
        ("six names", names(&[OWN, BOB, CARA, DAN, EVE, "did:key:zFay"], &FRIENDS)),
        ("a name twice", names(&[BOB, BOB], &[BOB])),
        ("a name of no part", names(&[CARA], &[BOB])),
    ];
    for (case, output) in cases {
        let other = Offer::new(2);
        let gathered =
            run(vec![(OWN, output), (OTHER, answer(vec![other.held_by(&[])], &[]))], &[]).await;
        let report = &gathered.page.outcomes[0];
        assert!(matches!(report.error, Some(SourceError::Unreadable { .. })), "{case}");
        assert_eq!(gathered.page.hits.len(), 1, "{case}");
    }
}

#[tokio::test]
async fn a_long_friend_list_is_cut_to_four_entries_with_whole_characters() {
    let mut output = answer(Vec::new(), &[]);
    output.friends = (0..1_000)
        .map(|n| FriendRef { address: format!("did:key:zFriend{n}"), label: "क".repeat(100) })
        .collect();
    let gathered = run(vec![(OWN, output)], &[]).await;
    let friends = &gathered.page.outcomes[0].friends;
    assert_eq!(friends.len(), 4);
    assert_eq!(friends[0].label, "क".repeat(21));
}

#[tokio::test]
async fn envelope_checks_stop_at_seventy() {
    let good = Offer::new(0);
    let mut results: Vec<BrowseResult> = (0..70)
        .map(|n| canned_browse_result(&format!("int_{n}"), &format!("rec_{n}"), "{}", NOW))
        .collect();
    results.push(good.held_by(&[]));
    let gathered = run(vec![(OWN, answer(results, &[]))], &[]).await;
    assert!(gathered.page.hits.is_empty());
    assert!(gathered.page.hits_truncated);
}

fn offers(count: usize) -> Vec<Offer> {
    (0..count).map(Offer::new).collect()
}

/// Fifty own results and, for each friend, ten copies of its own set made by
/// `copy`.
async fn with_friend_copies(
    own: &[Offer],
    copy: impl Fn(&Offer, &str) -> BrowseResult,
) -> Gathered {
    let mut results: Vec<BrowseResult> = own.iter().map(|offer| offer.held_by(&[])).collect();
    for (index, friend) in FRIENDS.iter().enumerate() {
        results.extend(own[index * 10..(index + 1) * 10].iter().map(|o| copy(o, friend)));
    }
    run(vec![(OWN, answer(results, &FRIENDS))], &[]).await
}

#[tokio::test]
async fn bad_friend_copies_never_take_the_checks_of_own_results() {
    let own = offers(50);
    let gathered = with_friend_copies(&own, |offer, friend| offer.bad_copy(friend)).await;
    assert_eq!(gathered.page.hits.len(), 50);
    for (friend, verified, _, truncated) in parts_of(&gathered) {
        assert_eq!((verified, truncated), (0, true), "{friend}");
    }
}

#[tokio::test]
async fn a_changed_friend_copy_never_replaces_the_own_envelope() {
    let own = offers(50);
    let gathered = with_friend_copies(&own, |offer, friend| {
        let mut envelope: Value = serde_json::from_str(&offer.envelope).unwrap();
        envelope["added"] = json!(1);
        let mut result = offer.held_by(&[friend]);
        result.envelope = envelope.to_string();
        result
    })
    .await;
    assert_eq!(gathered.page.hits.len(), 50);
    let kept: Vec<&str> = gathered.page_envelopes.iter().map(|(_, e)| e.as_str()).collect();
    assert!(own.iter().all(|offer| kept.contains(&offer.envelope.as_str())));
    assert!(parts_of(&gathered).iter().all(|part| !part.3));
}

/// Two signed versions of one offering: the older first.
fn two_versions() -> (Offer, Offer) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let version = |title: &str, at: u64| {
        let area = syneroym_roym_core::area::Area::Circle { lat_e6: 0, lon_e6: 0, radius_m: 1_000 };
        let (intent_id, record_id, envelope) = sign_offering_with_version(
            &key,
            &issuer,
            "mowing",
            title,
            vec!["services".to_string()],
            &area,
            at,
        );
        Offer { intent_id, record_id, envelope }
    };
    (version("Old", NOW - 100), version("New", NOW))
}

#[tokio::test]
async fn an_older_friend_version_is_left_alone_and_a_newer_one_is_shown() {
    let (old, new) = two_versions();
    let mut older = old.held_by(&[BOB]);
    older.issued_at_secs = NOW - 100;
    let gathered = run(vec![(OWN, answer(vec![new.held_by(&[]), older], &[BOB]))], &[]).await;
    assert_eq!(source_names(&gathered, 0), vec![(OWN, None)]);
    assert_eq!(parts_of(&gathered), vec![(BOB, 0, 0, false)]);

    let mut own_older = old.held_by(&[]);
    own_older.issued_at_secs = NOW - 100;
    let results = vec![own_older, new.held_by(&[BOB])];
    let gathered = run(vec![(OWN, answer(results, &[BOB]))], &[]).await;
    assert_eq!(gathered.page.hits[0].title, "New");
    assert_eq!(source_names(&gathered, 0), vec![(OWN, None), (BOB, Some(OWN))]);
}

#[tokio::test]
async fn one_bad_friend_does_not_stop_the_results_of_a_good_one() {
    let bad: Vec<BrowseResult> = (0..10)
        .map(|n| {
            let mut result =
                canned_browse_result(&format!("int_{n}"), &format!("rec_{n}"), "{}", NOW);
            result.sources = vec![BOB.to_string()];
            result
        })
        .collect();
    let good = offers(10);
    let mut results = bad;
    results.extend(good.iter().map(|offer| offer.held_by(&[CARA])));
    let gathered = run(vec![(OWN, answer(results, &[BOB, CARA]))], &[]).await;
    assert_eq!(gathered.page.hits.len(), 10);
    assert_eq!(parts_of(&gathered), vec![(BOB, 0, 5, true), (CARA, 10, 0, false)]);
}
