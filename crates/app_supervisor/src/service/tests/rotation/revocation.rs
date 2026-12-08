use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use syneroym_core::dht_registry::{MasterAnchorPayload, Revocation, RevocationReason};
use syneroym_identity::{Identity, substrate};

use super::*;

/// An `AnchorWriter` that applies each revocation to the master's stored
/// payload, so a repeated verb meets the real rule instead of a recorder.
#[derive(Debug, Default)]
struct StoringAnchorWriter {
    anchors: Mutex<BTreeMap<String, MasterAnchorPayload>>,
}

#[async_trait::async_trait]
impl AnchorWriter for StoringAnchorWriter {
    async fn refresh(&self, _master: &Identity) -> Result<(), String> {
        Ok(())
    }

    async fn revoke_instance(
        &self,
        master: &Identity,
        instance_did: &str,
        revocation: &Revocation,
    ) -> Result<(), String> {
        let master_did = substrate::derive_did_key(&master.public_key());
        let now_secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let mut anchors = self.anchors.lock().unwrap();
        let payload = anchors.remove(&master_did).unwrap_or_default();
        let payload = payload
            .with_revocation(instance_did, revocation, now_secs)
            .map_err(|e| e.to_string())?;
        anchors.insert(master_did, payload);
        Ok(())
    }
}

#[tokio::test]
async fn a_repeated_revoke_instance_still_succeeds_and_stores_one_retired_entry() {
    let writer = Arc::new(StoringAnchorWriter::default());
    let s = Fixture { anchor_writer: Some(writer.clone()), ..Fixture::default() }.build();
    let master_did = seeded_member(&s, "backend").await;

    for _ in 0..2 {
        s.record_revocation("inst-1", "inst-1/backend", "backend", 0, "did:key:zInstanceKey")
            .await
            .expect("a repeated revoke-instance must succeed");
    }

    let anchors = writer.anchors.lock().unwrap();
    let entries = &anchors.get(&master_did).unwrap().revoked_keys;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].key, "did:key:zInstanceKey");
    assert_eq!(entries[0].reason, RevocationReason::Retired);
    assert_eq!(entries[0].effective_from_secs, entries[0].revoked_at_secs);
}
