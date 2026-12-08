use serde_json::json;
use syneroym_app_host::types::revocations::{
    AnchorRevocations as WitAnchorRevocations, RevocationReadError, RevocationReason as WitReason,
    RevokedKey as WitRevokedKey,
};
use syneroym_identity::{Identity, substrate};

use super::*;
use crate::{
    record::{
        Envelope, KeyCheck, RecordDraft, RevocationSource, RevocationStatus, VerifyError,
        VerifyOptions, verify,
    },
    testing::TestHost,
};

fn identity() -> (Identity, String) {
    let key = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&key.public_key());
    (key, did)
}

fn signed_record(key: &Identity, did: &str, issued_at_secs: u64) -> Envelope {
    let draft = RecordDraft {
        version: 1,
        record_type: "test".to_string(),
        subject: "subject".to_string(),
        payload: json!({"value": 1}),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, did.to_string(), None, issued_at_secs).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env
}

#[tokio::test]
async fn a_failed_or_missing_read_leaves_the_master_unknown() {
    let now = 5_000;
    let (key, did) = identity();
    let (_, failed) = identity();
    let (_, missing) = identity();
    let host = TestHost::default();
    host.set_anchor(
        &did,
        Ok(WitAnchorRevocations {
            entries: vec![WitRevokedKey {
                key: did.clone(),
                revoked_at_secs: 2_000,
                effective_from_secs: 1_000,
                reason: WitReason::Retired,
            }],
            signed_at_secs: now,
        }),
    );
    host.set_anchor(&failed, Err(RevocationReadError::Unreadable("no anchor".to_string())));

    let set = load(&host, &[&did, &failed, &missing, &did], now).await;
    assert!(matches!(set.check_key(&did, &did), KeyCheck::Listed(_)));
    assert_eq!(set.check_key(&failed, &failed), KeyCheck::Unknown);
    assert_eq!(set.check_key(&missing, &missing), KeyCheck::Unknown);

    let before = signed_record(&key, &did, 999);
    assert_eq!(
        verify(&before, &VerifyOptions::new(now).with_revocations(&set)).unwrap().revocation_status,
        RevocationStatus::Good
    );

    let after = signed_record(&key, &did, 1_000);
    assert!(matches!(
        verify(&after, &VerifyOptions::new(now).with_revocations(&set)),
        Err(VerifyError::KeyRetired { .. })
    ));
}
