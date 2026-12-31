//! Whether the node files a question that a contact asks its owner.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, method::Reply};

use super::store::SETTINGS;
use crate::app::{ensure_collections, get_row, put_row};

pub(crate) const SETTINGS_ROW: &str = "settings";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnswerContacts {
    /// A question of a contact waits for the owner to choose.
    #[default]
    Ask,
    /// A question of a contact is not filed.
    Off,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SettingsRow {
    pub(crate) answer_contacts: AnswerContacts,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactSettingsInput {
    #[serde(default)]
    pub answer_contacts: Option<AnswerContacts>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactSettingsOutput {
    pub answer_contacts: AnswerContacts,
}

pub(crate) async fn answer_contacts<H: AppHost>(host: &H) -> Result<AnswerContacts, String> {
    let row: Option<SettingsRow> = get_row(host, SETTINGS, SETTINGS_ROW).await?;
    Ok(row.unwrap_or_default().answer_contacts)
}

/// Reads the setting, and writes it first when the call names a value.
pub async fn contact_settings<H: AppHost>(
    host: &H,
    input: ContactSettingsInput,
) -> Reply<ContactSettingsOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    if let Some(answer_contacts) = input.answer_contacts {
        put_row(host, SETTINGS, SETTINGS_ROW, &SettingsRow { answer_contacts })
            .await
            .map_err(Response::internal_error)?;
    }
    let answer_contacts = answer_contacts(host).await.map_err(Response::internal_error)?;
    Ok(ContactSettingsOutput { answer_contacts })
}
