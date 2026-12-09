//! `syneroym:proxy/queued`: a queued call whose outcome the service reads
//! later, and the status read itself.

use super::{
    capabilities_proxy::{QueuedCallParts, map_proxy_error},
    *,
};

impl queued::Host for HostState {
    async fn enqueue_tracked(
        &mut self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
        queue: WitQueueOptions,
    ) -> Result<(), proxy::ProxyError> {
        let service_proxy = self.outbox_proxy()?;
        let retry_until_ms = queue
            .retry_until_secs
            .map(|secs| i64::try_from(secs.saturating_mul(1000)).unwrap_or(i64::MAX));
        let call = self.queued_call(QueuedCallParts {
            target,
            interface,
            method,
            params,
            options,
            tracked: true,
            deposit_first: queue.deposit_first,
            retry_until_ms,
        })?;
        service_proxy.enqueue(call).await.map_err(map_proxy_error)
    }

    async fn queued_status(
        &mut self,
        idempotency_key: String,
    ) -> Result<Option<WitCallStatus>, proxy::ProxyError> {
        // A read: a read-only instance may make it.
        let service_proxy = self
            .service_proxy
            .upgrade()
            .ok_or_else(|| proxy::ProxyError::Internal("proxy unavailable".to_string()))?;
        let status = service_proxy
            .queued_status(&self.component_id, &idempotency_key)
            .await
            .map_err(map_proxy_error)?;
        Ok(status.map(convert_status))
    }
}

fn convert_status(status: RpcQueuedStatus) -> WitCallStatus {
    WitCallStatus {
        state: convert_state(status.state),
        receiver_mailbox: convert_mailbox(status.receiver_mailbox),
        deposit_proofs: status.deposit_proofs,
    }
}

fn convert_state(state: RpcQueuedState) -> WitQueuedState {
    match state {
        RpcQueuedState::Pending => WitQueuedState::Pending,
        RpcQueuedState::Deposited => WitQueuedState::Deposited,
        RpcQueuedState::Delivered => WitQueuedState::Delivered,
        RpcQueuedState::Rejected { code, signed } => {
            WitQueuedState::Rejected(WitRejection { code, signed })
        }
        RpcQueuedState::GivenUp => WitQueuedState::GivenUp,
    }
}

fn convert_mailbox(mailbox: RpcReceiverMailbox) -> WitReceiverMailbox {
    match mailbox {
        RpcReceiverMailbox::Mailbox(did) => WitReceiverMailbox::Mailbox(did),
        RpcReceiverMailbox::NoMailbox => WitReceiverMailbox::NoMailbox,
        RpcReceiverMailbox::Unknown => WitReceiverMailbox::Unknown,
    }
}
