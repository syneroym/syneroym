//! Friend exchanges that answer what a test set for them.

use std::{collections::BTreeMap, sync::Mutex};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};

static ANSWERS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

pub(crate) fn address(n: u8) -> String {
    derive_did_key(&Identity::from_bytes(&[210 + n; 32]).public_key())
}

/// Makes `address` answer every call with `result`.
pub(crate) fn answers(address: &str, result: &Value) {
    let frame = json!({ "result": result }).to_string();
    ANSWERS.lock().unwrap().insert(address.to_string(), frame);
}

pub(crate) fn answer(target: &str) -> Option<Value> {
    ANSWERS.lock().unwrap().get(target).map(|frame| Value::String(frame.clone()))
}
