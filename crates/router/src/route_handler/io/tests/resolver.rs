use super::*;

pub(super) fn revoked_key(did: &str) -> RevokedKey {
    RevokedKey::new(did.to_string(), 0, 0, RevocationReason::Retired).unwrap()
}

/// A `MasterAnchorResolver` double whose `revoked_keys` are configured
/// per-issuer, mirroring `handshake.rs`'s own test `MockResolver`.
#[derive(Debug)]
pub(super) struct MockResolver {
    pub(super) revoked: HashMap<String, Vec<RevokedKey>>,
}

#[async_trait::async_trait]
impl MasterAnchorResolver for MockResolver {
    async fn resolve_master_anchor(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        let revoked_keys = self.revoked.get(master_id).cloned().unwrap_or_default();
        Ok(MasterAnchorPayload { revoked_keys, ..Default::default() })
    }
}
