//! What a party's node shows of a home exchange's answer about one deal. The
//! exchange here answers whatever the test tells it to.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    method::exchange::{
        opinions::{
            DealToWatch, DealWatchesInput, EarlierOpinion, MAX_STATE_ANSWER_BYTES, OpinionItem,
            OpinionStateOutput, ReadOpinionStateInput, ReadOpinionStateOutput, WatchDealsInput,
            WindowSetBy,
        },
        reputation::{AttachedItem, CheckState},
    },
    reputation::{check, records::agreement_key, windows::OpinionState},
    testing::{
        TestHost,
        deal::{DealFixture, OpinionOptions, Party},
    },
    transaction::DealRole,
};

use super::read_opinion_state;
use crate::app::{
    TRUSTED_AUTHORITIES,
    reputation_client::{
        read::tests::opinions::{credential_of, listed},
        watches,
    },
};

const HOME: &str = "did:key:zHome";
const ASKER: &str = "did:key:zAsker";

struct Asker {
    host: TestHost,
    deal: DealFixture,
    answer: Arc<Mutex<Value>>,
    /// The params of each question.
    asked: Arc<Mutex<Vec<String>>>,
}

/// The node of the quote author of a deal, and the exchange it asks.
fn asker() -> Asker {
    let host = TestHost::default();
    host.set_service_id(ASKER);
    host.set_now(clock::now_secs());
    let deal = DealFixture::new(
        HOME,
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    );
    deal.author.install_on(&host);
    let (answer, asked) = (Arc::new(Mutex::new(Value::Null)), Arc::default());
    let (held, seen): (Arc<Mutex<Value>>, Arc<Mutex<Vec<String>>>) =
        (answer.clone(), Arc::clone(&asked));
    host.on_call(HOME, "exchange.opinion-state", move |params| {
        seen.lock().unwrap().push(params);
        Ok(held.lock().unwrap().to_string())
    });
    Asker { host, deal, answer, asked }
}

impl Asker {
    fn answers(&self, output: &OpinionStateOutput) {
        *self.answer.lock().unwrap() = serde_json::to_value(output).unwrap();
    }

    async fn read(&self) -> ReadOpinionStateOutput {
        self.read_asking(false).await
    }

    async fn read_with_text(&self) -> ReadOpinionStateOutput {
        self.read_asking(true).await
    }

    async fn read_asking(&self, with_signed_text: bool) -> ReadOpinionStateOutput {
        let input = ReadOpinionStateInput {
            agreement: self.deal.agreement.clone(),
            home_exchange: HOME.to_string(),
            with_signed_text,
        };
        read_opinion_state(&self.host, input).await.unwrap()
    }

    fn opinion(&self, author: DealRole, rating: Option<u8>) -> OpinionItem {
        let records = vec![self.deal.snapshot(2, &self.deal.all(CommitmentState::Fulfilled))];
        let options = OpinionOptions { rating, records, ..OpinionOptions::default() };
        let envelope = self.deal.opinion(author, options);
        let writer = match author {
            DealRole::QuoteAuthor => &self.deal.author.did,
            DealRole::Counterparty => &self.deal.counterparty.did,
        };
        listed(&envelope, writer)
    }

    /// Both opinions, open to read.
    fn revealed(&self) -> OpinionStateOutput {
        OpinionStateOutput {
            mine: Some(self.opinion(DealRole::QuoteAuthor, Some(2))),
            theirs: Some(self.opinion(DealRole::Counterparty, Some(1))),
            other_wrote: true,
            ..OpinionStateOutput::bare(OpinionState::Revealed)
        }
    }
}

fn codes(read: &ReadOpinionStateOutput) -> [(CheckState, Option<&str>); 2] {
    [&read.mine, &read.theirs].map(|item| {
        let item = item.as_ref().unwrap();
        (item.state, item.code.as_deref())
    })
}

#[tokio::test]
async fn the_question_is_signed_by_the_owner_and_names_the_deal_by_its_key() {
    let asker = asker();
    asker.answers(&OpinionStateOutput::bare(OpinionState::Unknown));

    asker.read().await;

    let params: Value = serde_json::from_str(&asker.asked.lock().unwrap()[0]).unwrap();
    let request = params["request"].as_str().unwrap();
    let opened = check::check_state_request(request, HOME, ASKER, clock::now_secs()).unwrap();
    assert_eq!(opened.signer_did, asker.deal.author.did);
    let key = agreement_key(&asker.deal.agreement, &asker.deal.author.did);
    assert_eq!(opened.payload.agreement_key, key);
}

#[tokio::test]
async fn both_opinions_are_checked_and_their_authors_labelled() {
    let asker = asker();
    let authority = Party::new();
    let row = json!({ "issuer_did": authority.did, "address": HOME, "name": "Guild" });
    asker.host.set_storage_row(TRUSTED_AUTHORITIES, &authority.did, &row);
    let mut output = asker.revealed();
    // Each person has as many records as one answer may carry for them.
    for did in [&asker.deal.author.did, &asker.deal.counterparty.did] {
        let mut pair = credential_of(&authority, did);
        pair.evidence.credentials = vec![pair.evidence.credentials[0].clone(); 90];
        output.memberships.push(pair);
    }
    asker.answers(&output);

    let read = asker.read().await;

    assert_eq!(read.standing.state, OpinionState::Revealed);
    assert_eq!(codes(&read), [(CheckState::Checked, None), (CheckState::Checked, None)]);
    assert!(read.mine.unwrap().membership.is_some());
    assert!(read.theirs.unwrap().membership.is_some());
}

#[tokio::test]
async fn an_author_whose_records_were_left_out_has_no_label() {
    let asker = asker();
    let mut output = asker.revealed();
    output.memberships_left_out = vec![asker.deal.counterparty.did.clone()];
    asker.answers(&output);

    let read = asker.read().await;

    assert_eq!(codes(&read), [(CheckState::Checked, None), (CheckState::Checked, None)]);
    assert_eq!(read.theirs.unwrap().membership, None);
}

#[tokio::test]
async fn an_opinion_of_another_deal_or_person_fails() {
    let asker = asker();
    let other = DealFixture::new(HOME, &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)]);
    let elsewhere = other.opinion(DealRole::Counterparty, OpinionOptions::default());
    let cases = [
        // About another deal.
        (asker.revealed().mine, Some(listed(&elsewhere, &other.counterparty.did))),
        // The owner's opinion offered as the other party's, and the reverse.
        (asker.revealed().theirs, asker.revealed().mine),
    ];
    for (mine, theirs) in cases {
        let output = OpinionStateOutput { mine, theirs, ..asker.revealed() };
        asker.answers(&output);

        let read = asker.read().await;

        let refused = (CheckState::Failed, Some("record-refused"));
        assert_eq!(codes(&read)[1], refused);
    }
}

#[tokio::test]
async fn a_current_version_with_a_lower_rating_than_the_first_fails() {
    let asker = asker();
    let first = asker.opinion(DealRole::Counterparty, Some(2));
    let mut output = asker.revealed();
    let theirs = output.theirs.as_mut().unwrap();
    theirs.first = Some(EarlierOpinion {
        record_id: first.record_id,
        envelope: first.envelope.unwrap(),
        received_at_secs: clock::now_secs(),
    });
    asker.answers(&output);

    let read = asker.read().await;

    assert_eq!(codes(&read)[1], (CheckState::Failed, Some("rating-lowered")));
}

#[tokio::test]
async fn an_answer_over_the_limit_is_refused() {
    let asker = asker();
    let spaces = " ".repeat(MAX_STATE_ANSWER_BYTES);
    *asker.answer.lock().unwrap() = json!({ "state": "unknown", "other": spaces });
    let input = ReadOpinionStateInput {
        agreement: asker.deal.agreement.clone(),
        home_exchange: HOME.to_string(),
        with_signed_text: false,
    };

    let refused = read_opinion_state(&asker.host, input).await.unwrap_err();

    let data = refused.error.unwrap().data.unwrap();
    assert_eq!(data, json!({ "code": "evidence-answer-too-large" }));
}

#[tokio::test]
async fn what_a_person_reads_is_kept_in_the_watch_of_the_deal() {
    let asker = asker();
    let deal = DealToWatch {
        agreement: asker.deal.agreement.clone(),
        home_exchange: HOME.to_string(),
        formed_at_secs: clock::now_secs(),
    };
    watches::watch_deals(&asker.host, WatchDealsInput { deals: vec![deal] }).await.unwrap();
    let mut output = OpinionStateOutput::bare(OpinionState::Sealed);
    output.other_wrote = true;
    output.window_ends_at_secs = Some(clock::now_secs() + 100_000);
    output.window_set_by = Some(WindowSetBy::Cap);
    asker.answers(&output);

    asker.read().await;

    let input = DealWatchesInput { agreements: vec![asker.deal.agreement.clone()] };
    let kept = watches::deal_watches(&asker.host, input).await.unwrap().watches.remove(0);
    assert!(kept.final_proof_wanted);
    assert!(kept.asked_at_secs.is_some() && kept.next_ask_at_secs.is_some());
    assert_eq!(kept.standing.unwrap().state, OpinionState::Sealed);
}

#[tokio::test]
async fn the_signed_text_comes_only_for_a_published_opinion_that_stands() {
    let asker = asker();
    let published = |change: fn(&mut OpinionItem)| {
        let mut output = OpinionStateOutput { state: OpinionState::Published, ..asker.revealed() };
        change(output.mine.as_mut().unwrap());
        output
    };
    let text = published(|_| {}).mine.unwrap().envelope.unwrap();

    asker.answers(&published(|_| {}));
    assert_eq!(asker.read().await.mine_signed_text, None, "not asked for");
    assert_eq!(asker.read_with_text().await.mine_signed_text, Some(text));

    for state in [OpinionState::Sealed, OpinionState::Revealed] {
        asker.answers(&OpinionStateOutput { state, ..asker.revealed() });
        assert_eq!(asker.read_with_text().await.mine_signed_text, None, "{state:?}");
    }

    let cases: [fn(&mut OpinionItem); 3] = [
        |mine| mine.removed_at_secs = Some(1),
        |mine| {
            mine.withdrawal = Some(AttachedItem {
                record_id: "rec_w".to_string(),
                envelope: None,
                received_at_secs: 1,
                for_record_id: mine.record_id.clone(),
                removed_at_secs: None,
            });
        },
        // Signed by another person, so the check of the owner's opinion fails.
        |mine| mine.envelope = Some("{}".to_string()),
    ];
    for (index, change) in cases.into_iter().enumerate() {
        asker.answers(&published(change));
        assert_eq!(asker.read_with_text().await.mine_signed_text, None, "case {index}");
    }
}
