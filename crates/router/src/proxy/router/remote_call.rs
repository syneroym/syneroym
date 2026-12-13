//! Remote calls: resolving a peer and passing the mailbox fact its record
//! carries into the tracked call's status.

use syneroym_rpc::ReceiverMailbox;

use super::*;

impl ProxyRouter {
    pub(super) async fn invoke_remote_with_mailbox(
        &self,
        req: &ProxyRequest,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox) {
        self.invoke_rehoming_with_mailbox(req, || {
            self.resolve_peer_target_with_mailbox(&req.target_service)
        })
        .await
    }

    pub(super) async fn resolve_peer_target_with_mailbox(
        &self,
        target: &str,
    ) -> Result<(RemotePeer, ReceiverMailbox), ProxyError> {
        let peer =
            net_iroh::resolve_peer(&self.registry_client, self.peer_records.as_deref(), target)
                .await
                .map_err(|_| ProxyError::ServiceNotFound(target.to_string()))?;
        let mailbox = super::mailbox::receiver_mailbox_of(&peer);
        // A peer with a mailbox but no address cannot be called directly.
        let addr = peer.addr.ok_or_else(|| ProxyError::ServiceNotFound(target.to_string()))?;
        Ok((RemotePeer { addr, host_key: peer.host_key }, mailbox))
    }

    pub(super) async fn invoke_rehoming_with_mailbox<F, Fut>(
        &self,
        req: &ProxyRequest,
        mut resolve: F,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox)
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<(RemotePeer, ReceiverMailbox), ProxyError>>,
    {
        let (first, mailbox) = match resolve().await {
            Ok(pair) => pair,
            Err(e) => return (Err(e), ReceiverMailbox::Unknown),
        };
        match self.invoke_remote_at(&first, req).await {
            Err(e) if is_not_hosted_here(&e) || is_host_mismatch(&e) => {
                let (fresh, fresh_mailbox) = match resolve().await {
                    Ok(pair) => pair,
                    Err(e) => return (Err(e), ReceiverMailbox::Unknown),
                };
                let same = fresh.addr.id == first.addr.id && fresh.host_key == first.host_key;
                if same {
                    // A node that is not the host is not "missing": keep the error.
                    let err = if is_not_hosted_here(&e) {
                        ProxyError::ServiceNotFound(req.target_service.clone())
                    } else {
                        e
                    };
                    return (Err(err), fresh_mailbox);
                }
                let res = self.invoke_remote_at(&fresh, req).await.map_err(|e| {
                    if is_not_hosted_here(&e) {
                        ProxyError::ServiceNotFound(req.target_service.clone())
                    } else {
                        e
                    }
                });
                (res, fresh_mailbox)
            }
            other => (other, mailbox),
        }
    }
}
