//! The two cards that a person and a contact pass in their chat: a question
//! about a third person, and the answer to it.

use serde::{Deserialize, Serialize};

use crate::{image::sha256_hex, presentation::Presentation};

pub const QUESTION_VERSION: u32 = 1;
pub const ANSWER_VERSION: u32 = 1;
/// How long a question can be answered after it was signed.
pub const QUESTION_LIFE_SECS: u64 = 3 * 86_400;
/// How far ahead the clock of the asker's node may be.
pub const QUESTION_CLOCK_TOLERANCE_SECS: u64 = 86_400;
/// The most cards of one answer. Each holds one deal or one opinion.
pub const MAX_ANSWER_PARTS: u32 = 8;
/// The length of the salt, and of a question id, before they are written as
/// hex.
pub const QUESTION_RANDOM_BYTES: usize = 16;

/// Asks a contact whether it had a deal with a person. The person is named only
/// by a hash, so that a contact who had no deal does not learn who is meant.
/// The record names no end time of its own: the end is in this payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReputationQuestionPayload {
    pub question_id: String,
    /// The chat that the question is sent in.
    pub conversation: String,
    /// Lower-case hex of the bytes that go into `subject_hash`.
    pub salt: String,
    /// [`subject_hash`] of the salt and the person.
    pub subject_hash: String,
    pub expires_at_secs: u64,
}

impl ReputationQuestionPayload {
    /// Whether every field has the form that a node makes. Nothing else is
    /// hashed or stored, so that a peer cannot choose how much work a question
    /// costs.
    #[must_use]
    pub fn is_well_formed(&self) -> bool {
        is_question_id(&self.question_id)
            && is_hex_of(&self.salt, QUESTION_RANDOM_BYTES)
            && is_hex_of(&self.subject_hash, 32)
    }
}

/// One deal or one opinion of the contact about the person of the question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReputationAnswerPayload {
    pub question_id: String,
    /// The number of this card, from 1 to `of`.
    pub part: u32,
    /// The number of cards that the contact chose to send.
    pub of: u32,
    /// The two receipt halves of a deal and its latest progress report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<Presentation>,
    /// The signed opinion of the contact about the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinion: Option<String>,
}

/// What one card of an answer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnswerKind {
    Deal,
    Opinion,
}

/// Lower-case hex of the SHA-256 of the salt bytes followed by the person's
/// DID.
#[must_use]
pub fn subject_hash(salt: &[u8], did: &str) -> String {
    sha256_hex([salt, did.as_bytes()].concat().as_slice())
}

#[must_use]
pub fn is_question_id(text: &str) -> bool {
    is_hex_of(text, QUESTION_RANDOM_BYTES)
}

/// Whether `text` is the lower-case hex of `bytes` bytes.
fn is_hex_of(text: &str, bytes: usize) -> bool {
    text.len() == bytes * 2 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
