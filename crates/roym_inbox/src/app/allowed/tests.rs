use syneroym_roym_core::method::inbox::SetAllowedInput;

use super::{load, set_allowed};
use crate::app::tests::{actor, owner_host};

#[tokio::test]
async fn set_allowed_replaces_the_list_sorted_and_deduped() {
    let host = owner_host(&actor(1));
    let first = "did:key:hFirst".to_string();
    let second = "did:key:hSecond".to_string();
    set_allowed(&host, SetAllowedInput { exchanges: vec![second.clone(), first.clone()] })
        .await
        .unwrap();
    assert_eq!(load(&host).await.unwrap(), vec![first.clone(), second.clone()]);
    set_allowed(&host, SetAllowedInput { exchanges: vec![first.clone(), first.clone()] })
        .await
        .unwrap();
    assert_eq!(load(&host).await.unwrap(), vec![first]);
}

#[tokio::test]
async fn set_allowed_refuses_more_than_the_cap() {
    let host = owner_host(&actor(1));
    let exchanges: Vec<String> = (0..257).map(|i| format!("did:key:hExchange{i}")).collect();
    let err = set_allowed(&host, SetAllowedInput { exchanges }).await.unwrap_err();
    assert_eq!(err.error.unwrap().message, "too-many-exchanges");
    assert!(load(&host).await.unwrap().is_empty());
}
