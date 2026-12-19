use syneroym_identity::Identity;
use syneroym_roym_core::{
    membership::{MembershipEvidence, ModerationScope},
    testing::TestHost,
};

use super::{cache_row, signed_credential, signed_suspension, test_settings};
use crate::app::{
    STATUS_CACHE, put_json,
    status_cache::{
        cache_key, ensure_status_cache, listed_window_for, load_views, tests::member_did,
    },
};

#[tokio::test]
async fn listed_window_for_keeps_a_suspension_start_and_skips_windows_not_started_yet() {
    let now = 1_000_000u64;
    let host = TestHost::default();
    ensure_status_cache(&host).await.unwrap();
    let member_key = Identity::generate().unwrap();
    let member = member_did(&member_key);
    let key_a = Identity::generate().unwrap();
    let issuer_a = member_did(&key_a);
    let key_b = Identity::generate().unwrap();
    let issuer_b = member_did(&key_b);

    let suspended = MembershipEvidence {
        credentials: vec![signed_credential(&key_a, &issuer_a, &member, now + 300, now - 20)],
        decisions: vec![signed_suspension(
            &key_a,
            &issuer_a,
            &member,
            ModerationScope::Membership,
            Some(now + 50),
            now - 10,
        )],
        ..Default::default()
    };
    put_json(
        &host,
        STATUS_CACHE,
        &cache_key(&issuer_a, &member),
        &cache_row(&issuer_a, &member, suspended, now - 1),
    )
    .await
    .unwrap();
    let settings = test_settings(false, &[issuer_a.as_str()]);
    let views = load_views(&host, &settings, now).await.unwrap();
    assert_eq!(
        listed_window_for(&host, &settings, &views, &member, "int_1", now).await.unwrap(),
        ((now + 50, now + 300), None),
        "a window that starts later is kept and not picked as listed_by at this time"
    );
    assert_eq!(
        listed_window_for(&host, &settings, &views, &member, "int_1", now + 50).await.unwrap(),
        ((now + 50, now + 300), Some(issuer_a.clone()))
    );

    // A second authority is valid now with a shorter window; the first opens
    // later with the longer one, so listed_by must stay with the one valid now.
    let valid_now = MembershipEvidence {
        credentials: vec![signed_credential(&key_b, &issuer_b, &member, now + 40, now - 20)],
        ..Default::default()
    };
    put_json(
        &host,
        STATUS_CACHE,
        &cache_key(&issuer_b, &member),
        &cache_row(&issuer_b, &member, valid_now, now - 1),
    )
    .await
    .unwrap();
    let both = test_settings(false, &[issuer_a.as_str(), issuer_b.as_str()]);
    let views = load_views(&host, &both, now).await.unwrap();
    assert_eq!(
        listed_window_for(&host, &both, &views, &member, "int_1", now).await.unwrap(),
        ((0, now + 300), Some(issuer_b.clone()))
    );
    let views = load_views(&host, &both, now + 50).await.unwrap();
    assert_eq!(
        listed_window_for(&host, &both, &views, &member, "int_1", now + 50).await.unwrap(),
        ((now + 50, now + 300), Some(issuer_a))
    );
}
