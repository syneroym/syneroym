use std::{collections::BTreeMap, sync::Arc};

use syneroym_core::dht_registry::{
    MasterAnchorPayload, MasterAnchorResolver, RevocationReader, RevocationReason, RevokedKey,
};
use syneroym_identity::{Identity, substrate};

use super::helpers::*;

#[derive(Debug)]
struct Anchors {
    by_master: BTreeMap<String, MasterAnchorPayload>,
}

#[async_trait::async_trait]
impl MasterAnchorResolver for Anchors {
    async fn resolve_master_anchor(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Err(anyhow::anyhow!("live-key reads are not used here"))
    }

    async fn resolve_master_anchor_any_age(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.by_master
            .get(master_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no anchor for {master_id}"))
    }
}

#[tokio::test]
async fn both_builds_answer_revoked_keys_the_same() {
    let h = harness().await;
    let master = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let missing = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let anchor = MasterAnchorPayload {
        revoked_keys: vec![
            RevokedKey::new(master.clone(), 2_000, 1_000, RevocationReason::Compromised).unwrap(),
        ],
        timestamp: 1_700_000_000_000_000,
        ..Default::default()
    };
    let resolver = Arc::new(Anchors { by_master: BTreeMap::from([(master.clone(), anchor)]) });

    let wasm_signer = h.wasm_engine.record_signer.get().expect("the wasm stack has a signer");
    wasm_signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver.clone())));
    let native_signer = h.native_factory.record_signer().expect("the native stack has a signer");
    native_signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver)));

    for target in [master.clone(), missing] {
        let request = json!({ "op": "revoked-keys", "master": target }).to_string();
        let wasm = h.wasm.run(&request).await.unwrap();
        let native = h.native.run(&request).await.unwrap();
        assert_eq!(wasm, native, "revoked-keys must match across builds for {target}");
        let value: Value = serde_json::from_str(&wasm).unwrap();
        if target == master {
            let entry = &value["ok"]["anchor"]["entries"][0];
            assert_eq!(entry["key"], json!(master), "{value}");
            assert_eq!(
                entry["reason"].as_str().map(str::to_lowercase),
                Some("compromised".to_string()),
                "{value}"
            );
        } else {
            let err = value["ok"]["err"].to_string().to_lowercase();
            assert!(err.contains("unreadable"), "{value}");
        }
    }
}
