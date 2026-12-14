//! The native authority host. It calls the same `HostState` implementation
//! the WASM build reaches.

use syneroym_app_host::{AppDepositProofs, types::deposit_proofs::CheckedDeposit};
use syneroym_wit_interfaces::signing_host::syneroym::signing::deposit_proofs::Host as HostDepositProofs;

use super::NativeAppHost;
use crate::convert;

impl AppDepositProofs for NativeAppHost {
    async fn check_deposit_proof(
        &self,
        proof: String,
        interface_name: String,
    ) -> Result<CheckedDeposit, String> {
        let mut state = self.0.state_mutex().await.lock().await;
        HostDepositProofs::check(&mut *state, proof, interface_name)
            .await
            .map(convert::checked_deposit_guest)
    }
}
