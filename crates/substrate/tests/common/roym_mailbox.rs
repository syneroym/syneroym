//! A Roym node's `obligation` service behind a mailbox on another node.
//!
//! The mailbox node is a plain substrate node with the mailbox role. The
//! issuer's record names that node and the key its master derives, so the
//! service can register its queue and pull while its own node is down.

use syneroym_core::{config::MailboxRole, dht_registry::EndpointMailbox};
use syneroym_identity::Identity;
use syneroym_mailbox_format::MailboxSecretKey;

use super::{SubstrateNode, mailbox_world::KEK};

/// A mailbox node that a Roym node's `obligation` service can use.
pub struct RoymMailbox {
    node: SubstrateNode,
    _dir: tempfile::TempDir,
}

impl RoymMailbox {
    pub fn did(&self) -> String {
        self.node.did().to_string()
    }

    pub async fn teardown(self) {
        self.node.teardown().await;
    }
}

/// Boots a mailbox node on the registry and relay that `registry_url` and
/// `relay_url` name. Short sweeps make a test notice an expired deposit fast.
pub async fn boot(registry_url: &str, relay_url: &str) -> RoymMailbox {
    boot_with_ttl(registry_url, relay_url, 7 * 24 * 3600).await
}

/// The same node with a chosen deposit lifetime, so a test can watch a
/// message expire in the mailbox.
pub async fn boot_with_ttl(registry_url: &str, relay_url: &str, max_ttl_secs: u64) -> RoymMailbox {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = tempfile::tempdir().unwrap();
    let role = MailboxRole {
        max_ttl_secs,
        visibility_secs: 2,
        sweep_interval_secs: 1,
        republish_interval_secs: 2,
        ..Default::default()
    };
    let node = SubstrateNode::builder()
        .owner(&Identity::generate().unwrap())
        .base_path(dir.path())
        .shared_registry(registry_url)
        .shared_relay(relay_url)
        .configure(move |config| config.roles.mailbox = Some(role.clone()))
        .inject_kek_bytes(KEK)
        .boot()
        .await;
    RoymMailbox { node, _dir: dir }
}

/// The mailbox key and record route for one member of a Roym plan. The
/// `obligation` and `inbox` services accept delivery from a mailbox today.
pub fn member_mailbox(
    service: &str,
    master: &Identity,
    mailbox_node_did: Option<&str>,
) -> Option<(MailboxSecretKey, EndpointMailbox)> {
    if service != "obligation" && service != "inbox" {
        return None;
    }
    let host = mailbox_node_did?;
    let key = MailboxSecretKey::derive_from_master(master);
    let route = EndpointMailbox { service_id: host.to_string(), key: key.public_key() };
    Some((key, route))
}
