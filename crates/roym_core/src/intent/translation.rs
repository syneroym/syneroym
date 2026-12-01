//! An author's translation of an offering's title, summary and service lists.

use serde::{Deserialize, Serialize};

use crate::{
    intent::{
        IntentError, IntentPayload, MAX_SERVICE_LIST_ITEM_LEN, MAX_SUMMARY_LEN, MAX_TITLE_LEN,
    },
    lang::{LangTag, check_text, check_translation_langs},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentTranslation {
    pub lang: LangTag,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// `None` leaves the list out; `Some` must have the original's number of
    /// items, in the same order, so a client can show item n in any language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excludes: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prerequisites: Option<Vec<String>>,
}

impl IntentPayload {
    pub(crate) fn validate_translations(&self) -> Result<(), IntentError> {
        if self.translations.is_empty() {
            return Ok(());
        }
        check_translation_langs(&self.lang, self.translations.iter().map(|t| &t.lang))?;
        for translation in &self.translations {
            check_text(&translation.lang, "title", &translation.title, MAX_TITLE_LEN, true)?;
            check_text(&translation.lang, "summary", &translation.summary, MAX_SUMMARY_LEN, false)?;
            for (name, list) in [
                ("includes", &translation.includes),
                ("excludes", &translation.excludes),
                ("prerequisites", &translation.prerequisites),
            ] {
                if let Some(list) = list {
                    self.validate_translated_list(name, list)?;
                }
            }
        }
        Ok(())
    }

    fn validate_translated_list(
        &self,
        name: &'static str,
        list: &[String],
    ) -> Result<(), IntentError> {
        if list.len() != self.original_list_len(name) {
            return Err(IntentError::ServiceListTranslation);
        }
        for item in list {
            if item.len() > MAX_SERVICE_LIST_ITEM_LEN {
                return Err(IntentError::ServiceListItemTooLong(name));
            }
        }
        Ok(())
    }

    /// The number of items in the original list. An absent list has zero.
    fn original_list_len(&self, name: &'static str) -> usize {
        let Some(service) = &self.service else {
            return 0;
        };
        match name {
            "includes" => service.includes.len(),
            "excludes" => service.excludes.len(),
            "prerequisites" => service.prerequisites.len(),
            _ => 0,
        }
    }
}
