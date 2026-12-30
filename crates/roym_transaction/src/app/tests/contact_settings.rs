//! The setting that says whether questions of contacts are filed.

use crate::app::{
    contact_ops::settings::{AnswerContacts, ContactSettingsInput, contact_settings},
    tests::fixture,
};

#[tokio::test]
async fn the_setting_is_ask_until_the_owner_says_off() {
    let f = fixture();
    let read = || contact_settings(&f.host, ContactSettingsInput { answer_contacts: None });

    assert_eq!(read().await.unwrap().answer_contacts, AnswerContacts::Ask);

    let off = ContactSettingsInput { answer_contacts: Some(AnswerContacts::Off) };
    assert_eq!(contact_settings(&f.host, off).await.unwrap().answer_contacts, AnswerContacts::Off);
    assert_eq!(read().await.unwrap().answer_contacts, AnswerContacts::Off);
}
