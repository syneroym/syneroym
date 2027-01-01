//! A node whose owner has a formed deal with a person, and a question of a
//! contact about that person, with the chat and the home exchange faked.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_identity::Identity;
pub(crate) use syneroym_roym_core::reputation::contact::AnswerKind;
use syneroym_roym_core::{
    backup::ImportInput,
    card,
    deal::{CommitmentKind, DealTerms, LocalText},
    lang::LangTag,
    method::{
        NoParams,
        exchange::{
            opinions::{
                OpinionStanding, OpinionStateOutput, ReadOpinionItem, ReadOpinionStateOutput,
            },
            reputation::CheckState,
        },
    },
    record::Envelope,
    reputation::windows::OpinionState,
    testing::{
        TestHost,
        deal::{CONVERSATION, DealFixture, OpinionOptions, Party},
    },
    transaction::{DealRole, ReceiptHalf},
};

use crate::app::{
    AGREEMENTS, AgreementRow, OUTCOMES,
    backup::{export, import},
    contact_ops::{
        answer::{AnswerContactInput, AnswerItem, answer_at},
        choose::{ContactQuestionOutput, QuestionKey, contact_question},
    },
    delete_row,
    outcome_ops::state::{OpinionWords, OutcomeKind, OutcomeRow, OutcomeState, row_id},
    put_row,
    tests::{
        contact_fixture::{ContactFixture, payload_about, question_from, with_contacts},
        fixture_with_master,
    },
};

/// What the faked chat does with a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chat {
    Delivers,
    /// The send fails and it is not clear whether the card went.
    Breaks,
    Refuses,
}

/// Fakes the send of `conversation`: it takes the card, breaks or refuses, as
/// `chat` says.
pub(crate) fn fake_chat(host: &TestHost, chat: Arc<Mutex<Chat>>, cards: Arc<Mutex<Vec<String>>>) {
    host.on_call("conversation", "conversation.send", move |params| match *chat.lock().unwrap() {
        Chat::Breaks => Err(ProxyError::Transport("the chat is down".to_string())),
        Chat::Refuses => Ok(json!({
            "error": { "code": -32602, "message": "the peer is blocked" }
        })
        .to_string()),
        Chat::Delivers => {
            let input: Value = serde_json::from_str(&params).unwrap();
            let mut cards = cards.lock().unwrap();
            cards.push(input["body"].as_str().unwrap().to_string());
            let result = json!({
                "message_id": format!("out_{}", cards.len()),
                "state": "delivered",
                "sender_timestamp_ms": 1,
            });
            Ok(json!({ "result": result }).to_string())
        }
    });
}

/// Holds `deal`, with both halves, under the id `agreement`.
pub(crate) async fn hold_deal(host: &TestHost, deal: &DealFixture, agreement: &str) {
    let half = |role| {
        let envelope = deal.half(role);
        let parsed = Envelope::from_json(&envelope).unwrap();
        ReceiptHalf {
            record_id: parsed.record_id().unwrap(),
            issuer: parsed.issuer,
            issued_at_secs: parsed.issued_at_secs,
            envelope,
        }
    };
    let row = AgreementRow {
        quote_record_id: agreement.to_string(),
        quote_id: "quote_1".to_string(),
        conversation: CONVERSATION.to_string(),
        counterparty_did: deal.counterparty.did.clone(),
        quote_author_did: deal.author.did.clone(),
        terms: row_terms(deal),
        state: None,
        state_reason: None,
        cancel_reason: None,
        seq: None,
        commitments: Vec::new(),
        agreed_at_secs: None,
        counterparty: Some(half(DealRole::Counterparty)),
        quote_author: Some(half(DealRole::QuoteAuthor)),
        formed_as: None,
        updated_at_secs: host.now(),
    };
    put_row(host, AGREEMENTS, agreement, &row).await.unwrap();
}

fn row_terms(deal: &DealFixture) -> DealTerms {
    let text = text();
    DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: 9_999_999_999,
        home_exchange: (!deal.home_exchange.is_empty()).then(|| deal.home_exchange.clone()),
        category: None,
        commitments: Vec::new(),
        intent_id: None,
        scope: text.clone(),
        cancellation_terms: text.clone(),
        refund_terms: text.clone(),
        dispute_path: text,
    }
}

pub(crate) struct Sender {
    pub(crate) node: ContactFixture,
    pub(crate) deal: DealFixture,
    pub(crate) asker: Party,
    pub(crate) question_id: String,
    pub(crate) chat: Arc<Mutex<Chat>>,
    /// The card bodies that the chat took.
    pub(crate) cards: Arc<Mutex<Vec<String>>>,
    /// What the node reads from the home exchange. `None` is no answer.
    pub(crate) exchange: Arc<Mutex<Option<ReadOpinionStateOutput>>>,
}

fn text() -> LocalText {
    LocalText::plain(LangTag::parse("en").unwrap(), "They were good to work with.")
}

impl Sender {
    /// `home` is false for a deal that names no exchange.
    pub(crate) async fn new(home: bool) -> Self {
        let master = Arc::new(Identity::generate().unwrap());
        let node = with_contacts(fixture_with_master(Arc::clone(&master)));
        let exchange = if home { Party::new().did } else { String::new() };
        let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
        let deal = DealFixture::between(Party::of(&master), Party::new(), &exchange, &owed, 1);
        let sender = Self {
            node,
            deal,
            asker: Party::new(),
            question_id: String::new(),
            chat: Arc::new(Mutex::new(Chat::Delivers)),
            cards: Arc::default(),
            exchange: Arc::default(),
        };
        sender.fake_chat();
        sender.fake_exchange();
        sender.hold_agreement(&sender.deal.agreement).await;
        sender.node.add_contact(&sender.asker);
        let payload = payload_about(&sender.deal.counterparty.did, 1);
        let filed = question_from(&sender.asker, "q1", &payload);
        sender.node.deliver(&filed, DealFixture::now()).await;
        Self { question_id: payload.question_id, ..sender }
    }

    fn fake_chat(&self) {
        fake_chat(&self.node.fix.host, Arc::clone(&self.chat), Arc::clone(&self.cards));
    }

    fn fake_exchange(&self) {
        let held = Arc::clone(&self.exchange);
        self.node.fix.host.on_call("exchange", "exchange.read-opinion-state", move |_| match held
            .lock()
            .unwrap()
            .as_ref()
        {
            Some(read) => Ok(json!({ "result": read }).to_string()),
            None => Err(ProxyError::Transport("no answer".to_string())),
        });
    }

    /// Replaces the node with a new one of the same owner that imported its
    /// backup. The deal is held there again, as a restored deal would be.
    pub(crate) async fn restore(&mut self) {
        // An import checks a deal against its quote, which this node never
        // had.
        let host = &self.node.fix.host;
        delete_row(host, AGREEMENTS, &self.deal.agreement).await.unwrap();
        let bundle = export(host, NoParams {}).await.expect("export");
        self.node = with_contacts(fixture_with_master(Arc::clone(&self.node.fix.master)));
        import(&self.node.fix.host, ImportInput { bundle }).await.expect("import");
        self.fake_chat();
        self.fake_exchange();
        self.hold_agreement(&self.deal.agreement).await;
    }

    /// A deal of the owner with the person, under the id `agreement`.
    pub(crate) async fn hold_agreement(&self, agreement: &str) {
        hold_deal(&self.node.fix.host, &self.deal, agreement).await;
    }

    /// The row of an opinion that went to the home exchange, in `state`.
    pub(crate) async fn hold_opinion(&self, state: OutcomeState) {
        self.hold_outcome(OutcomeKind::Opinion, state).await;
    }

    /// The row of one record about the deal that went to the home exchange.
    pub(crate) async fn hold_outcome(&self, kind: OutcomeKind, state: OutcomeState) {
        let agreement = self.deal.agreement.clone();
        let row = OutcomeRow {
            agreement: agreement.clone(),
            kind,
            record_id: "rec_o".to_string(),
            home_exchange: Some(self.deal.home_exchange.clone()),
            state,
            code: None,
            envelope: None,
            receipt: None,
            issuer_did: None,
            stored_record_id: None,
            already_withdrawn: false,
            latest_record_id: None,
            updated_at_secs: 1,
            words: Some(OpinionWords { rating: Some(2), text: text(), step: None }),
            new_words: None,
        };
        let id = row_id(&agreement, kind);
        put_row(&self.node.fix.host, OUTCOMES, &id, &row).await.unwrap();
    }

    /// What the home exchange says of the owner's opinion, with its text.
    pub(crate) fn exchange_says(&self, state: OpinionState) {
        let envelope = self.deal.opinion(DealRole::QuoteAuthor, OpinionOptions::default());
        let mine = ReadOpinionItem {
            record_id: "rec_o".to_string(),
            author_did: self.deal.author.did.clone(),
            received_at_secs: 1,
            first_received_at_secs: 1,
            removed_at_secs: None,
            state: CheckState::Checked,
            code: None,
            membership: None,
            label: None,
            opinion: None,
            first: None,
            response: None,
            withdrawal: None,
        };
        let published = state == OpinionState::Published;
        *self.exchange.lock().unwrap() = Some(ReadOpinionStateOutput {
            standing: OpinionStanding::from(&OpinionStateOutput::bare(state)),
            mine: Some(mine),
            theirs: None,
            mine_signed_text: published.then_some(envelope),
        });
    }

    /// Changes what the home exchange said last.
    pub(crate) fn exchange_changes(&self, change: impl FnOnce(&mut ReadOpinionStateOutput)) {
        change(self.exchange.lock().unwrap().as_mut().expect("the exchange said something"));
    }

    pub(crate) async fn answer(
        &self,
        kind: AnswerKind,
        agreement: &str,
        of: u32,
    ) -> Result<(u32, u32, bool), String> {
        self.answer_at(kind, agreement, of, DealFixture::now()).await
    }

    pub(crate) async fn answer_at(
        &self,
        kind: AnswerKind,
        agreement: &str,
        of: u32,
        now: u64,
    ) -> Result<(u32, u32, bool), String> {
        let input = AnswerContactInput {
            asker_did: self.asker.did.clone(),
            question_id: self.question_id.clone(),
            item: AnswerItem { kind, agreement: agreement.to_string() },
            of,
        };
        let answered = answer_at(&self.node.fix.host, input, now).await;
        answered.map(|a| (a.part, a.of, a.sent)).map_err(|response| {
            let data = response.error.and_then(|e| e.data).unwrap_or(Value::Null);
            data["code"].as_str().unwrap_or_default().to_string()
        })
    }

    pub(crate) fn key(&self) -> QuestionKey {
        QuestionKey { asker_did: self.asker.did.clone(), question_id: self.question_id.clone() }
    }

    pub(crate) async fn question(&self) -> ContactQuestionOutput {
        contact_question(&self.node.fix.host, self.key()).await.unwrap()
    }

    /// The payloads of the answer cards that the chat took.
    pub(crate) fn payloads(&self) -> Vec<Value> {
        let cards = self.cards.lock().unwrap();
        cards
            .iter()
            .map(|body| {
                let card = card::parse_card(body).unwrap();
                Envelope::from_json(&card.envelope).unwrap().payload
            })
            .collect()
    }
}
