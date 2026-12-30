//! The collections that hold questions, answers and the setting.

use syneroym_app_host::{AppHost, types::data_layer::IndexType};

use crate::app::{ensure_coll, idx};

/// One row for each question that the owner sent.
pub(crate) const SENT: &str = "contact_questions_sent";
/// One row for each question that the owner got.
pub(crate) const RECEIVED: &str = "contact_questions_received";
/// One row for each accepted answer.
pub(crate) const ANSWERS: &str = "contact_answers";
/// The one row of the setting.
pub(crate) const SETTINGS: &str = "contact_settings";

pub(crate) async fn ensure_collections<H: AppHost>(host: &H) -> Result<(), String> {
    let expiry = idx("expires_at_secs", IndexType::Numeric);
    let done = idx("cards_done", IndexType::Boolean);
    let subject = idx("subject_did", IndexType::String);
    ensure_coll(host, SENT, &[subject, expiry.clone(), done.clone()]).await?;
    let asker = idx("asker_did", IndexType::String);
    ensure_coll(host, RECEIVED, &[asker, expiry, done]).await?;
    ensure_coll(host, ANSWERS, &[idx("question_id", IndexType::String)]).await?;
    ensure_coll(host, SETTINGS, &[]).await
}
