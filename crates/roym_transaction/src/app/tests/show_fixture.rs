//! A node whose owner shows their own record in a direct chat, with the chat
//! and the EEP totals faked.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    card::{self, Card},
    deal::CommitmentKind,
    envelope::Response,
    method::{NoParams, obligation::OutstandingTotal},
    testing::deal::{CONVERSATION, DealFixture, Party},
    transaction::DealRole,
};

use crate::app::{
    AGREEMENTS, AgreementRow, CARDS, CardRow, get_row, put_row,
    show_ops::{
        read::{
            ShowableDealsInput, ShowableDealsOutput, StandingNumbers, showable_deals, standing_card,
        },
        send::{ShowInput, ShowItem, ShowOutput, show_at},
    },
    tests::{
        TestFixture,
        contact_send_fixture::{Chat, fake_chat, hold_deal},
        fixture_with_master,
    },
};

/// What `obligation.outstanding` answers. `None` is no answer.
type Owed = Arc<Mutex<Option<Vec<OutstandingTotal>>>>;

pub(crate) struct Shower {
    pub(crate) fix: TestFixture,
    pub(crate) owner: Party,
    pub(crate) chat: Arc<Mutex<Chat>>,
    /// The card bodies that the chat took.
    pub(crate) cards: Arc<Mutex<Vec<String>>>,
    pub(crate) owed: Owed,
}

/// A total of `total_minor` in `currency`.
pub(crate) fn owes(currency: &str, total_minor: i64) -> OutstandingTotal {
    OutstandingTotal { currency: currency.to_string(), count: 1, total_minor }
}

pub(crate) fn code_of(response: Response) -> String {
    let data = response.error.and_then(|e| e.data).unwrap_or(Value::Null);
    data["code"].as_str().unwrap_or_default().to_string()
}

impl Shower {
    pub(crate) fn new() -> Self {
        let master = Arc::new(Identity::generate().unwrap());
        let shower = Self {
            owner: Party::of(&master),
            fix: fixture_with_master(master),
            chat: Arc::new(Mutex::new(Chat::Delivers)),
            cards: Arc::default(),
            owed: Arc::new(Mutex::new(Some(vec![owes("INR", 1_500)]))),
        };
        fake_chat(&shower.fix.host, Arc::clone(&shower.chat), Arc::clone(&shower.cards));
        shower.fake_chats_list();
        shower.fake_outstanding();
        shower
    }

    /// One direct chat, under [`CONVERSATION`].
    fn fake_chats_list(&self) {
        self.fix.host.on_call("conversation", "conversation.list", |_| {
            let chats = json!([{ "id": CONVERSATION, "peer_address": "peer" }]);
            Ok(json!({ "result": { "conversations": chats } }).to_string())
        });
    }

    fn fake_outstanding(&self) {
        let owed = Arc::clone(&self.owed);
        self.fix.host.on_call("obligation", "obligation.outstanding", move |_| {
            match owed.lock().unwrap().as_ref() {
                Some(totals) => Ok(json!({ "result": { "totals": totals } }).to_string()),
                None => Err(ProxyError::Transport("no answer".to_string())),
            }
        });
    }

    /// A formed deal with `other`, in which the owner holds `role`.
    pub(crate) async fn deal_with(
        &self,
        other: &Party,
        role: DealRole,
        sequence: u32,
    ) -> DealFixture {
        let deal = self.signed_deal(other, role, sequence);
        hold_deal(&self.fix.host, &deal, &deal.agreement).await;
        deal
    }

    pub(crate) fn signed_deal(&self, other: &Party, role: DealRole, sequence: u32) -> DealFixture {
        let (author, counterparty) = match role {
            DealRole::QuoteAuthor => (self.owner.clone(), other.clone()),
            DealRole::Counterparty => (other.clone(), self.owner.clone()),
        };
        let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
        let exchange = Party::new().did;
        DealFixture::between(author, counterparty, &exchange, &owed, sequence)
    }

    /// The same deal, as it is before the other party signed.
    pub(crate) async fn drop_other_half(&self, deal: &DealFixture) {
        self.drop_other_half_of(&deal.agreement).await;
    }

    pub(crate) async fn drop_other_half_of(&self, agreement: &str) {
        let mut row = self.agreement_row(agreement).await;
        row.counterparty = None;
        put_row(&self.fix.host, AGREEMENTS, agreement, &row).await.unwrap();
    }

    /// Holds `count` more deals like the one under `agreement`.
    pub(crate) async fn copy_deal(&self, agreement: &str, count: u32) {
        let row = self.agreement_row(agreement).await;
        for number in 1..=count {
            let id = format!("rec_{number:04}");
            let copy = AgreementRow { quote_record_id: id.clone(), ..row.clone() };
            put_row(&self.fix.host, AGREEMENTS, &id, &copy).await.unwrap();
        }
    }

    async fn agreement_row(&self, agreement: &str) -> AgreementRow {
        get_row(&self.fix.host, AGREEMENTS, agreement).await.unwrap().expect("a deal")
    }

    pub(crate) async fn numbers(&self) -> Result<StandingNumbers, String> {
        standing_card(&self.fix.host, NoParams {}).await.map_err(code_of)
    }

    pub(crate) async fn showable(
        &self,
        limit: Option<u64>,
        offset: Option<u64>,
    ) -> ShowableDealsOutput {
        showable_deals(&self.fix.host, ShowableDealsInput { limit, offset }).await.unwrap()
    }

    pub(crate) async fn show(&self, item: ShowItem) -> Result<ShowOutput, String> {
        self.show_in(CONVERSATION, item).await
    }

    pub(crate) async fn show_in(
        &self,
        conversation: &str,
        item: ShowItem,
    ) -> Result<ShowOutput, String> {
        let input = ShowInput { conversation: conversation.to_string(), item };
        show_at(&self.fix.host, input, DealFixture::now()).await.map_err(code_of)
    }

    /// The row of the owner's own card under the message id.
    pub(crate) async fn card_row(&self, message_id: &str) -> CardRow {
        get_row(&self.fix.host, CARDS, message_id).await.unwrap().expect("a card row")
    }

    /// The last card that the chat took.
    pub(crate) fn card(&self) -> Card {
        card::parse_card(self.cards.lock().unwrap().last().expect("a card went")).unwrap()
    }
}
