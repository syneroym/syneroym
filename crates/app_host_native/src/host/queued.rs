//! The native host's tracked-call surface. It calls the same `HostState`
//! implementation the WASM build reaches.

use syneroym_app_host::{
    AppQueued,
    types::{
        proxy::{CallOptions, CallTarget, ProxyError},
        queued::{CallStatus, QueueOptions},
    },
};
use syneroym_wit_interfaces::host::syneroym::proxy::queued::Host as HostQueued;

use super::NativeAppHost;
use crate::convert;

impl AppQueued for NativeAppHost {
    async fn enqueue_tracked(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
        queue: QueueOptions,
    ) -> Result<(), ProxyError> {
        let mut state = self.0.state_mutex().await.lock().await;
        HostQueued::enqueue_tracked(
            &mut *state,
            convert::call_target_in(target),
            interface,
            method,
            params,
            options.map(convert::call_options_in),
            convert::queue_options_in(queue),
        )
        .await
        .map_err(convert::proxy_error_out)
    }

    async fn queued_status(
        &self,
        idempotency_key: String,
    ) -> Result<Option<CallStatus>, ProxyError> {
        let mut state = self.0.state_mutex().await.lock().await;
        HostQueued::queued_status(&mut *state, idempotency_key)
            .await
            .map(|status| status.map(convert::call_status_out))
            .map_err(convert::proxy_error_out)
    }
}
