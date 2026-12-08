//! The native authority host. It calls the same `HostState` implementation
//! the WASM build reaches.

use syneroym_app_host::{
    AppRevocations,
    types::revocations::{AnchorRevocations, RevocationReadError},
};
use syneroym_wit_interfaces::signing_host::syneroym::signing::revocations::Host as HostRevocations;

use super::NativeAppHost;
use crate::convert;

impl AppRevocations for NativeAppHost {
    async fn revoked_keys(&self, master: String) -> Result<AnchorRevocations, RevocationReadError> {
        let mut state = self.0.state_mutex().await.lock().await;
        HostRevocations::revoked_keys(&mut *state, master)
            .await
            .map(convert::anchor_revocations_guest)
            .map_err(convert::revocation_read_error_guest)
    }
}
