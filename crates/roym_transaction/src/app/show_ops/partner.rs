//! Whether the signer of a shown card is clearly not the person who sent it.
//!
//! A card names its chat, but anyone can sign one for a chat that they are in:
//! a second identity, or a friend with a good record. The node refuses the
//! cases that it can see. For every other sender it cannot tell, and the Hub
//! says so.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::Direction,
    method::{
        call_sibling,
        profile::{ContactRow, ContactsListInput},
    },
    paging, services,
};

use crate::app::{CARDS, CardRow};

/// The code of the refusal.
pub(crate) const NOT_THE_SENDER: &str = "signer-not-sender";

/// How many contacts one question to `profile` asks for.
const CONTACTS_PER_PAGE: u64 = 500;

/// Whether what this node holds says that `signer` is not the person who sends
/// from `author` in `conversation`.
pub(crate) async fn is_another_person<H: AppHost>(
    host: &H,
    signer: &str,
    author: &str,
    conversation: &str,
) -> Result<bool, String> {
    Ok(contacts_say_so(host, signer, author).await?
        || chat_says_so(host, signer, conversation).await?)
}

/// The signer is a contact who sends from another address, or the address of
/// the sender is the one of a contact who is somebody else.
async fn contacts_say_so<H: AppHost>(host: &H, signer: &str, author: &str) -> Result<bool, String> {
    let mut offset = 0;
    loop {
        let input = ContactsListInput {
            offset: Some(offset),
            limit: Some(CONTACTS_PER_PAGE),
            ..ContactsListInput::default()
        };
        let page: Vec<ContactRow> = call_sibling(host, services::PROFILE, "contacts.list", &input)
            .await
            .map_err(|e| e.to_string())?;
        // Each of the two tests is one side of "this contact is the sender".
        if page.iter().any(|c| (c.person_did == signer) != (c.conversation_address == author)) {
            return Ok(true);
        }
        if (page.len() as u64) < CONTACTS_PER_PAGE {
            return Ok(false);
        }
        offset += CONTACTS_PER_PAGE;
    }
}

/// An enquiry or a quote that the other side sent here, and that this node
/// checked, has another signer.
async fn chat_says_so<H: AppHost>(
    host: &H,
    signer: &str,
    conversation: &str,
) -> Result<bool, String> {
    let filter = json!({ "conversation": conversation }).to_string();
    let cards: Vec<CardRow> = paging::query_all(host, CARDS, Some(filter)).await?;
    Ok(cards.iter().any(|card| {
        card.direction == Direction::Incoming
            && card.verified
            && matches!(card.card_type.as_str(), "enquiry" | "quote")
            && card.issuer.as_deref() != Some(signer)
    }))
}
