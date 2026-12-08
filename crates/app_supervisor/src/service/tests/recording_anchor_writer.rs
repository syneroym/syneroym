use std::sync::Mutex;

use syneroym_core::dht_registry::Revocation;
use syneroym_identity::{Identity, substrate};

use super::super::*;

/// An `AnchorWriter` that records what it was asked to publish and can
/// be made to fail, so both the schedule and the revocation write are
/// testable with no registry.
#[derive(Debug, Default)]
pub(super) struct RecordingAnchorWriter {
    pub(super) refreshed: Mutex<Vec<String>>,
    pub(super) revoked: Mutex<Vec<(String, String, Revocation)>>,
    pub(super) fail: bool,
}

#[async_trait::async_trait]
impl AnchorWriter for RecordingAnchorWriter {
    async fn refresh(&self, master: &Identity) -> Result<(), String> {
        if self.fail {
            return Err("registry unreachable".to_string());
        }
        self.refreshed.lock().unwrap().push(substrate::derive_did_key(&master.public_key()));
        Ok(())
    }

    async fn revoke_instance(
        &self,
        master: &Identity,
        instance_did: &str,
        revocation: &Revocation,
    ) -> Result<(), String> {
        if self.fail {
            return Err("registry unreachable".to_string());
        }
        let master_did = substrate::derive_did_key(&master.public_key());
        self.revoked.lock().unwrap().push((master_did, instance_did.into(), *revocation));
        Ok(())
    }
}
