use syneroym_roym_core::method::{NoParams, inbox::MuteInput};

use super::{is_muted, mute, mutes, unmute};
use crate::app::tests::{actor, owner_host};

#[tokio::test]
async fn mute_is_idempotent_and_mutes_lists_sorted_intent_ids() {
    let host = owner_host(&actor(1));
    for id in ["int_b", "int_a", "int_b"] {
        mute(&host, MuteInput { intent_id: id.to_string() }).await.unwrap();
    }
    assert!(is_muted(&host, "int_b").await.unwrap());
    assert!(is_muted(&host, "int_a").await.unwrap());
    assert!(!is_muted(&host, "int_missing").await.unwrap());
    let out = mutes(&host, NoParams {}).await.unwrap();
    assert_eq!(out.mutes, vec!["int_a".to_string(), "int_b".to_string()]);
}

#[tokio::test]
async fn unmute_removes_a_mute_and_ignores_an_unknown_id() {
    let host = owner_host(&actor(1));
    mute(&host, MuteInput { intent_id: "int_a".to_string() }).await.unwrap();
    unmute(&host, MuteInput { intent_id: "int_a".to_string() }).await.unwrap();
    unmute(&host, MuteInput { intent_id: "int_unknown".to_string() }).await.unwrap();
    assert!(!is_muted(&host, "int_a").await.unwrap());
    assert!(mutes(&host, NoParams {}).await.unwrap().mutes.is_empty());
}
