use bytes::Bytes;
use pkarr::{Client, PublicKey, ResolvePolicy, SignedPacket, dns::rdata::RData};
use reqwest::Client as ReqwestClient;
use syneroym_identity::{Identity, substrate};

use super::{
    master_anchor::{MASTER_ANCHOR_SCHEMA_V1, MasterAnchorPayload, Revocation, SignedMasterAnchor},
    types::{EndpointInfo, EndpointType, PKARR_DNS_NAME, SignedEndpointInfo},
};
use crate::registry_http;

#[derive(Debug)]
pub struct RegistryClient {
    dht_client: Option<Client>,
    registry_url: Option<String>,
    /// Built once and reused across every request this client makes, rather
    /// than a fresh `ReqwestClient::new()` per call: cheaper (connection
    /// pooling) and the only place the timeout needs to be set.
    http_client: ReqwestClient,
}

async fn do_publish(dht: Client, signed_packet: SignedPacket, context: &'static str) {
    if let Err(e) = dht.publish(&signed_packet).await {
        tracing::warn!("Failed to publish {} to DHT: {}", context, e);
    } else {
        tracing::debug!("Successfully published {} to Mainline DHT", context);
    }
}

async fn publish_dht_packet(
    dht: Client,
    signed_packet: SignedPacket,
    sync_dht: bool,
    context: &'static str,
) {
    if sync_dht {
        do_publish(dht, signed_packet, context).await;
    } else {
        tokio::spawn(async move {
            do_publish(dht, signed_packet, context).await;
        });
    }
}

/// Pulls `id`'s `EndpointInfo` out of a resolved DHT packet and re-verifies
/// it before returning it. pkarr's own `resolve` already authenticated the
/// packet's signature against the queried pubkey, so the only thing this
/// re-parse actually checks is `not_after` -- a signer that stopped
/// renewing must eventually stop resolving on the DHT too, not just on the
/// HTTP registry's `verify()` call. `None` covers both "no matching TXT
/// record" and "found one, but it no longer verifies."
pub(crate) fn extract_verified_endpoint_from_packet(
    id: &str,
    signed_packet: &SignedPacket,
) -> Option<SignedEndpointInfo> {
    let mut found_info = None;
    for answer in signed_packet.resource_records(PKARR_DNS_NAME) {
        if let RData::TXT(txt) = &answer.rdata
            && let Ok(full_string) = String::try_from(txt.clone())
            && let Ok(parsed_info) = serde_json::from_str::<EndpointInfo>(&full_string)
            && parsed_info.service_id == id
        {
            found_info = Some(parsed_info);
            break;
        }
    }

    let info = found_info?;
    let pkarr_packet_hex = hex::encode(signed_packet.to_relay_payload());
    let candidate = SignedEndpointInfo { info, pkarr_packet_hex };
    candidate.verify().ok().map(|_| candidate)
}

/// An error encountered when registering an endpoint record to the registry.
#[derive(Debug, thiserror::Error)]
pub enum RegisterError {
    /// The registry already holds a newer or equal-timestamp record (HTTP 409
    /// Conflict).
    #[error("registry conflict: newer or equally-recent endpoint record exists (HTTP 409)")]
    Conflict,
    /// HTTP registry returned an error status.
    #[error("HTTP registry returned error status: {0}")]
    HttpStatus(reqwest::StatusCode),
    /// Failed to connect to HTTP registry.
    #[error("failed to connect to HTTP registry: {0}")]
    Connection(#[source] reqwest::Error),
    /// Any other error.
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl RegistryClient {
    pub fn new(enable_dht: bool, registry_url: Option<String>) -> Self {
        let dht_client = if enable_dht { Client::builder().build().ok() } else { None };
        let http_client = ReqwestClient::builder()
            .timeout(registry_http::HTTP_REQUEST_TIMEOUT)
            .build()
            .unwrap_or_else(|_| ReqwestClient::new());
        Self { dht_client, registry_url, http_client }
    }

    /// The HTTP registry URL this client publishes into, if configured.
    /// Lets a substrate report its own registry namespace rather
    /// than a caller having to guess it from config.
    #[must_use]
    pub fn registry_url(&self) -> Option<&str> {
        self.registry_url.as_deref()
    }

    /// Whether this client has a mainline DHT client configured.
    #[must_use]
    pub const fn dht_enabled(&self) -> bool {
        self.dht_client.is_some()
    }

    /// Registers the endpoint to the DHT and optionally the HTTP registry.
    pub async fn register(
        &self,
        signed_info: &SignedEndpointInfo,
        sync_dht: bool,
    ) -> Result<(), RegisterError> {
        let mut http_success = self.registry_url.is_none();
        let mut published = false;

        if let Some(url) = &self.registry_url {
            let client = &self.http_client;
            let register_url = format!("{url}/register");
            tracing::debug!("Registry register: {}", register_url);

            match client.post(&register_url).json(signed_info).send().await {
                Ok(response) if response.status().is_success() => {
                    http_success = true;
                    published = true;
                }
                Ok(response) if response.status() == reqwest::StatusCode::CONFLICT => {
                    tracing::warn!(
                        "HTTP registry returned conflict (409): newer or equal record exists"
                    );
                    return Err(RegisterError::Conflict);
                }
                Ok(response) => {
                    tracing::warn!("HTTP registry returned error status: {}", response.status());
                    return Err(RegisterError::HttpStatus(response.status()));
                }
                Err(e) => {
                    tracing::warn!("Failed to connect to HTTP registry: {}", e);
                    return Err(RegisterError::Connection(e));
                }
            }
        }

        if !http_success {
            return Err(RegisterError::Other(anyhow::anyhow!(
                "Failed to register endpoint via HTTP registry"
            )));
        }

        // Publish to DHT (fire-and-forget in background) if HTTP succeeded or
        // wasn't configured. Every record is self-signed under a key that
        // resolves from its own `service_id`, so unlike an earlier
        // design -- where a delegation-signed record could only ever land
        // under the instance key's own DID on the DHT, never the master's --
        // this always has a home there.
        // ADR-0018 §4: `is_private` means "not propagated beyond this registry".
        // The Mainline DHT is a *wider* channel than a parent registry, so the same
        // flag has to gate it -- otherwise `internal` means "global" on any node
        // with `enable_bep0044_dht` on, which is the opposite of what it declares.
        if let Some(dht) = &self.dht_client
            && !signed_info.info.is_private
        {
            tracing::debug!("Publishing to Mainline DHT (background)");
            let packet_bytes = hex::decode(&signed_info.pkarr_packet_hex)
                .map_err(|e| RegisterError::Other(e.into()))?;
            let bytes_obj = Bytes::from(packet_bytes);
            let pubkey = substrate::resolve_did_key(&signed_info.info.service_id)
                .map_err(RegisterError::Other)?;
            let pkarr_pubkey = PublicKey::try_from(pubkey.as_bytes())
                .map_err(|e| RegisterError::Other(e.into()))?;
            let signed_packet = SignedPacket::from_relay_payload(&pkarr_pubkey, &bytes_obj)
                .map_err(|e| RegisterError::Other(e.into()))?;

            // When `sync_dht` is false, `publish_dht_packet` only *starts*
            // the publish (`tokio::spawn`, fire-and-forget) and returns
            // immediately -- so `published` here means "handed to the DHT
            // publisher", not "confirmed on the DHT". `register`'s `Ok(())`
            // is honest about queuing, not about completion; a caller that
            // needs the latter must pass `sync_dht: true`.
            publish_dht_packet(dht.clone(), signed_packet, sync_dht, "endpoint info").await;
            published = true;
        }

        if !published {
            return Err(RegisterError::Other(if signed_info.info.is_private {
                anyhow::anyhow!(
                    "nothing published for '{}': this node has no HTTP registry configured, and a \
                     record marked private is deliberately not published to the DHT. Configure \
                     `substrate.registry_url`, or declare this service `public`",
                    signed_info.info.service_id
                )
            } else {
                anyhow::anyhow!(
                    "nothing published for '{}': this node has no HTTP registry configured and no \
                     DHT client. Set `substrate.registry_url` or enable \
                     `substrate.enable_bep0044_dht`",
                    signed_info.info.service_id
                )
            }));
        }

        Ok(())
    }

    /// Look up a service or substrate in the community registry.
    /// Handles both full DIDs and shorthash aliases.
    /// If `resolve` is true, it will follow service-to-substrate mappings to
    /// get mechanisms.
    pub async fn lookup(
        &self,
        id: &str,
        resolve: bool,
    ) -> Result<SignedEndpointInfo, anyhow::Error> {
        let mut result = None;

        // Try HTTP registry first
        if let Some(url) = &self.registry_url {
            let client = &self.http_client;
            let lookup_url = format!("{url}/lookup/{id}");
            tracing::debug!("Registry lookup: {}", lookup_url);

            if let Ok(response) = client.get(&lookup_url).send().await
                && response.status().is_success()
                && let Ok(info) = response.json::<SignedEndpointInfo>().await
            {
                if let Err(e) = info.verify() {
                    // FAIL FAST: Don't fall back to DHT if registry returned invalid data
                    return Err(anyhow::anyhow!("Registry returned invalid data for {id}: {e}"));
                }
                // `verify()` only proves the record is validly self-signed
                // under *its own* `service_id` -- it says nothing about
                // whether that is the DID this lookup actually asked for.
                // A compromised or malicious registry could otherwise
                // answer a lookup for A with any other party's perfectly
                // valid record, redirecting the caller. Gated on `id`
                // being a full DID -- same reason the DHT branch below
                // gates on it -- since a shorthash alias lookup cannot be
                // checked this way by construction.
                if substrate::resolve_did_key(id).is_ok() && info.info.service_id != id {
                    return Err(anyhow::anyhow!(
                        "registry returned a record for '{}', not the requested '{id}'",
                        info.info.service_id
                    ));
                }
                result = Some(info);
            }
        }

        // Try DHT if HTTP failed or wasn't configured
        let is_dht_lookup = result.is_none();
        if result.is_none()
            && let Some(dht) = &self.dht_client
        {
            // Note: DHT lookups require a public key, so shorthash aliases won't work
            // purely on DHT
            if let Ok(pubkey) = substrate::resolve_did_key(id) {
                if let Ok(pkarr_pubkey) = PublicKey::try_from(pubkey.as_bytes()) {
                    tracing::debug!("Falling back to DHT lookup for {}", id);
                    if let Ok(signed_packet) =
                        dht.resolve(&pkarr_pubkey, ResolvePolicy::CacheFirst).await
                    {
                        if let Some(candidate) =
                            extract_verified_endpoint_from_packet(id, &signed_packet)
                        {
                            result = Some(candidate);
                        } else {
                            tracing::debug!(
                                "DHT record for {} found but no longer verifies (likely expired)",
                                id
                            );
                        }
                    }
                }
            } else {
                tracing::warn!("Cannot perform DHT lookup for non-DID identifier: {}", id);
            }
        }

        let mut info = result
            .ok_or_else(|| anyhow::anyhow!("Endpoint not found in registry or DHT for ID: {id}"))?;

        // Proactively backfill cache if it was found via DHT
        if is_dht_lookup && self.registry_url.is_some() {
            // we ignore failures on cache backfilling
            let _ = self.register(&info, false).await;
        }

        // Perform local resolution if requested
        if resolve && info.info.endpoint_type == EndpointType::Service {
            tracing::debug!("Resolving substrate mechanisms for service {}", info.info.service_id);
            let sub_info = Box::pin(self.lookup(&info.info.substrate_id, false)).await?;
            info.info.mechanisms = sub_info.info.mechanisms;
        }

        Ok(info)
    }

    /// Resolve a master anchor in the community registry or DHT.
    pub async fn resolve_master_anchor(
        &self,
        master_id: &str,
        cached_timestamp: Option<u64>,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor_with_freshness(master_id, cached_timestamp, Freshness::Fresh24h)
            .await
    }

    async fn resolve_master_anchor_with_freshness(
        &self,
        master_id: &str,
        cached_timestamp: Option<u64>,
        freshness: Freshness,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        let mut result = None;

        // Try HTTP registry first
        if let Some(url) = &self.registry_url {
            let client = &self.http_client;
            let lookup_url = format!("{url}/lookup_master/{master_id}");
            tracing::debug!("Registry Master Anchor lookup: {}", lookup_url);

            if let Ok(response) = client.get(&lookup_url).send().await
                && response.status().is_success()
                && let Ok(body_str) = response.text().await
                && let Ok(signed_anchor) = serde_json::from_str::<SignedMasterAnchor>(&body_str)
                && signed_anchor.payload.schema == MASTER_ANCHOR_SCHEMA_V1
            {
                if signed_anchor.master_id != master_id {
                    return Err(anyhow::anyhow!(
                        "registry returned an anchor for {} when {master_id} was requested",
                        signed_anchor.master_id
                    ));
                }

                let verified = match freshness {
                    Freshness::Fresh24h => signed_anchor.verify(),
                    Freshness::AnySignedAge => signed_anchor.verify_signature(),
                };
                if let Err(e) = verified {
                    return Err(anyhow::anyhow!(
                        "Registry returned invalid Master Anchor for {master_id}: {e}"
                    ));
                }

                // Verification succeeded, we proceed.

                if let Some(cached) = cached_timestamp
                    && signed_anchor.payload.timestamp <= cached
                {
                    return Err(anyhow::anyhow!(
                        "Fetched Master Anchor payload is not newer than locally cached version"
                    ));
                }

                result = Some(signed_anchor.payload);
            }
        }

        // Try DHT if HTTP failed or wasn't configured
        if result.is_none()
            && let Some(dht) = &self.dht_client
            && let Ok(pubkey) = substrate::resolve_did_key(master_id)
            && let Ok(pkarr_pubkey) = PublicKey::try_from(pubkey.as_bytes())
        {
            tracing::debug!("Falling back to DHT lookup for Master Anchor {}", master_id);
            if let Ok(signed_packet) = dht.resolve(&pkarr_pubkey, ResolvePolicy::CacheFirst).await {
                for answer in signed_packet.resource_records(PKARR_DNS_NAME) {
                    if let RData::TXT(txt) = &answer.rdata
                        && let Ok(full_string) = String::try_from(txt.clone())
                        && let Ok(parsed_payload) =
                            serde_json::from_str::<MasterAnchorPayload>(&full_string)
                        && parsed_payload.schema == MASTER_ANCHOR_SCHEMA_V1
                    {
                        if let Some(cached) = cached_timestamp
                            && parsed_payload.timestamp <= cached
                        {
                            tracing::debug!(
                                "DHT returned an older or identical Master Anchor payload, \
                                 ignoring"
                            );
                            break;
                        }
                        result = Some(parsed_payload);
                        break;
                    }
                }
            }
        }

        result.ok_or_else(|| {
            anyhow::anyhow!("Master Anchor not found in registry or DHT for ID: {master_id}")
        })
    }

    /// Registers/publishes a Master Anchor payload to the DHT and optionally
    /// the HTTP registry.
    pub async fn publish_master_anchor(
        &self,
        master_id: &str,
        revoked_keys: Vec<syneroym_signed_record::RevokedKey>,
        revoke_list_registry: Option<String>,
        identity: &Identity,
        sync_dht: bool,
    ) -> anyhow::Result<()> {
        let payload =
            MasterAnchorPayload { revoked_keys, revoke_list_registry, ..Default::default() };
        let signed_anchor = payload.sign(identity)?;
        let mut http_success = self.registry_url.is_none();

        if let Some(url) = &self.registry_url {
            let client = &self.http_client;
            let register_url = format!("{url}/register_master");
            tracing::debug!("Registry register_master_anchor: {}", register_url);

            match client.post(&register_url).json(&signed_anchor).send().await {
                Ok(response) if response.status().is_success() => {
                    http_success = true;
                }
                Ok(response) => {
                    tracing::warn!(
                        "HTTP registry returned error status for master anchor: {}",
                        response.status()
                    );
                }
                Err(e) => {
                    tracing::warn!("Failed to connect to HTTP registry for master anchor: {}", e);
                }
            }
        }

        if !http_success {
            return Err(anyhow::anyhow!("Failed to register Master Anchor via HTTP registry"));
        }

        if let Some(dht) = &self.dht_client {
            tracing::debug!("Publishing Master Anchor to Mainline DHT (background)");
            let packet_bytes = hex::decode(&signed_anchor.pkarr_packet_hex)?;
            let bytes_obj = Bytes::from(packet_bytes);
            let pubkey = substrate::resolve_did_key(master_id)?;
            let pkarr_pubkey = PublicKey::try_from(pubkey.as_bytes())?;
            let signed_packet = SignedPacket::from_relay_payload(&pkarr_pubkey, &bytes_obj)?;

            publish_dht_packet(dht.clone(), signed_packet, sync_dht, "Master Anchor").await;
        }

        Ok(())
    }

    /// The anchor currently published for `master_did`, for a holder of that
    /// master key about to republish it. `Ok(None)` means the registry has no
    /// anchor for this master; `Err` means one exists but could not be read,
    /// which a caller must not treat as "start empty."
    ///
    /// HTTP only. The DHT is a fallback for *finding* an anchor, and a master
    /// republishing its own state should not adopt a payload from a source it
    /// cannot correct.
    async fn fetch_own_master_anchor(
        &self,
        master_did: &str,
    ) -> anyhow::Result<Option<MasterAnchorPayload>> {
        let Some(url) = &self.registry_url else {
            return Ok(None);
        };

        let client = &self.http_client;
        let lookup_url = format!("{url}/lookup_master/{master_did}");
        tracing::debug!("Registry Master Anchor lookup (own): {}", lookup_url);

        let response = match client.get(&lookup_url).send().await {
            Ok(response) if response.status() == reqwest::StatusCode::NOT_FOUND => {
                return Ok(None);
            }
            Ok(response) if response.status().is_success() => response,
            Ok(response) => {
                return Err(anyhow::anyhow!(
                    "registry returned {} fetching master anchor for {master_did}",
                    response.status()
                ));
            }
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "failed to connect to HTTP registry fetching master anchor for {master_did}: \
                     {e}"
                ));
            }
        };

        let body_str = response
            .text()
            .await
            .map_err(|e| anyhow::anyhow!("failed to read master anchor response body: {e}"))?;
        let signed_anchor: SignedMasterAnchor = serde_json::from_str(&body_str)
            .map_err(|e| anyhow::anyhow!("failed to parse master anchor response: {e}"))?;

        if signed_anchor.master_id != master_did {
            return Err(anyhow::anyhow!(
                "registry returned an anchor for {} when {master_did} was requested",
                signed_anchor.master_id
            ));
        }

        signed_anchor.verify_signature()?;

        Ok(Some(signed_anchor.payload))
    }

    /// Publishes or refreshes `master`'s anchor, carrying forward every
    /// stateful field the current anchor holds.
    ///
    /// A `DelegationCertificate` is unusable on the wire until its master's
    /// anchor is resolvable: the destination's handshake resolves it to check
    /// revocation and fails closed when it is missing. Anchors also stop
    /// verifying after 24 hours, so this is a refresh as much as a first
    /// publish.
    ///
    /// Read-modify-write, because `publish_master_anchor` overwrites the
    /// whole payload: republishing with defaults would silently un-revoke
    /// every retired instance key of this master, and detach a delegated
    /// revocation list. `schema` and `timestamp` are re-derived by `sign` and
    /// are not carried. Races with a concurrent refresh of the same master;
    /// acceptable for an operator-run command, and what an unattended issuer
    /// has to solve properly.
    ///
    /// Reads through `fetch_own_master_anchor`, not `resolve_master_anchor`:
    /// the latter rejects an anchor older than 24 hours, and the refresh is a
    /// daily duty, so a late operator would land on that path every time and
    /// publish an empty payload over a stale but authentic one. An
    /// unreadable anchor aborts here; it never degrades to "start empty."
    pub async fn republish_master_anchor(
        &self,
        master: &Identity,
        sync_dht: bool,
    ) -> anyhow::Result<()> {
        self.republish_with(master, None, sync_dht).await
    }

    /// Wall-clock refresh of `master`'s anchor without waiting on the DHT.
    ///
    /// The HTTP publish is the operative guarantee: resolution requires a
    /// configured HTTP registry, so the DHT copy is redundant, best-effort
    /// backup. Blocking on a real mainline-DHT publish can take seconds or
    /// hang without connectivity.
    pub async fn refresh_master_anchor(&self, master: &Identity) -> anyhow::Result<()> {
        self.republish_master_anchor(master, false).await
    }

    /// Adds `key_did` to `master`'s revoked-key list and republishes the
    /// anchor.
    ///
    /// Revokes any temporary key the master delegated — an instance key or a
    /// person's device key — never the master's own DID. Revoking the master
    /// itself would repudiate every key it ever delegated.
    ///
    /// Read-modify-write over the same `fetch_own_master_anchor` path
    /// `republish_master_anchor` uses: the publish overwrites the whole
    /// payload, so keys already revoked must be carried forward.
    /// Idempotent: revoking an already-revoked key republishes the same list
    /// rather than duplicating the entry.
    pub async fn revoke_key(
        &self,
        master: &Identity,
        key_did: &str,
        revocation: &Revocation,
        sync_dht: bool,
    ) -> anyhow::Result<()> {
        self.republish_with(master, Some((key_did, revocation)), sync_dht).await
    }

    async fn republish_with(
        &self,
        master: &Identity,
        extra_revoked: Option<(&str, &Revocation)>,
        sync_dht: bool,
    ) -> anyhow::Result<()> {
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let master_did = substrate::derive_did_key(&master.public_key());
        let (mut revoked_keys, revoke_list_registry) = self
            .fetch_own_master_anchor(&master_did)
            .await?
            .map(|prev| (prev.revoked_keys, prev.revoke_list_registry))
            .unwrap_or_default();
        // Repair any entry another writer left with an effective time after
        // the time it was written, so a bad entry never blocks a refresh.
        for entry in &mut revoked_keys {
            entry.effective_from_secs = entry.effective_from();
        }
        if let Some((key_did, revocation)) = extra_revoked {
            let payload = MasterAnchorPayload {
                revoked_keys,
                revoke_list_registry: revoke_list_registry.clone(),
                ..Default::default()
            };
            revoked_keys = payload.with_revocation(key_did, revocation, now_secs)?.revoked_keys;
        }
        self.publish_master_anchor(
            &master_did,
            revoked_keys,
            revoke_list_registry,
            master,
            sync_dht,
        )
        .await
    }
}

/// Which freshness bound an anchor read applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freshness {
    /// The 24-hour bound. A key in use now is refused against a stale anchor.
    Fresh24h,
    /// Any anchor whose signature verifies. For a record verifier, whose only
    /// wrong answer from an old anchor is "not listed".
    AnySignedAge,
}

#[async_trait::async_trait]
pub trait MasterAnchorResolver: std::fmt::Debug + Send + Sync {
    async fn resolve_master_anchor(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error>;

    /// For record verification only: an anchor whose signature verifies,
    /// whatever its age. Live-key checks must use `resolve_master_anchor`.
    async fn resolve_master_anchor_any_age(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor(master_id).await
    }
}

#[async_trait::async_trait]
impl MasterAnchorResolver for RegistryClient {
    async fn resolve_master_anchor(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor(master_id, None).await
    }

    async fn resolve_master_anchor_any_age(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor_with_freshness(master_id, None, Freshness::AnySignedAge).await
    }
}
