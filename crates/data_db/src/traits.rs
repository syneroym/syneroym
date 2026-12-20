use std::sync::Arc;

use async_trait::async_trait;
use syneroym_data_keystore::KeyStore;
use zeroize::Zeroizing;

use crate::{
    auth::{QueryAuth, ReadOutcome},
    host_store,
};

#[async_trait]
pub trait StorageProvider: Send + Sync {
    /// Opens (and optionally creates/initializes) the isolated, encrypted
    /// SQLite database for a given service.
    async fn open_service_db(
        &self,
        service_id: &str,
        key_store: &Arc<KeyStore>,
    ) -> anyhow::Result<Box<dyn ServiceStore>>;

    /// Rotates the KEK, re-encrypting all DEKs in substrate.db.
    async fn rotate_kek(&self, key_store: &Arc<KeyStore>, new_kek: [u8; 32]) -> anyhow::Result<()>;

    /// Resolves (generating on first use) the DEK for `service_id`, without
    /// opening its `ServiceStore`. `Ok(None)` means encryption is disabled
    /// -- a deliberate per-deployment mode, not an error. Lets callers that
    /// need a raw DEK for something other than SQL storage (e.g. blob
    /// content encryption) resolve one without depending on `rusqlite`.
    async fn load_service_dek(
        &self,
        service_id: &str,
        key_store: &Arc<KeyStore>,
    ) -> anyhow::Result<Option<Zeroizing<[u8; 32]>>>;

    /// Returns whether a service's database already exists on disk, without
    /// creating it. Used to decide whether a deploy is a first deploy (no
    /// existing state) or a re-deploy (existing state), which in turn decides
    /// whether the guest's `init()` or `migrate()` lifecycle hook is invoked.
    async fn service_exists(&self, service_id: &str) -> anyhow::Result<bool>;

    /// The directory this provider keeps `service_id`'s own databases in,
    /// validated and guarded against path traversal, without touching the
    /// filesystem. Exposed so a host-owned sibling database -- one that
    /// must sit beside `state.db` and be protected by the same DEK, but
    /// must not be reachable through the guest's own read surface -- can be
    /// opened at the right path without re-deriving (and re-validating) it
    /// at the call site.
    ///
    /// The default body refuses: a provider with no on-disk per-service
    /// layout has no such directory, and inventing one would be worse than
    /// saying so.
    fn service_db_dir(&self, service_id: &str) -> anyhow::Result<std::path::PathBuf> {
        Err(anyhow::anyhow!(
            "this storage provider keeps no per-service directory (service '{service_id}')"
        ))
    }

    /// Saves a new configuration generation for a service.
    async fn save_config_generation(
        &self,
        service_id: &str,
        config_blob: &str,
    ) -> anyhow::Result<u64>;

    /// Deletes a specific configuration generation for a service.
    async fn delete_config_generation(
        &self,
        service_id: &str,
        generation: u64,
    ) -> anyhow::Result<()>;

    /// Gets a specific configuration generation for a service.
    async fn get_config_generation(
        &self,
        service_id: &str,
        generation: u64,
    ) -> anyhow::Result<Option<String>>;

    /// Gets the latest configuration generation and its blob for a service.
    async fn get_latest_config_generation(
        &self,
        service_id: &str,
    ) -> anyhow::Result<Option<(u64, String)>>;

    /// Records a guest messaging subscription so it survives a substrate
    /// restart (see `messaging_subscriptions`, ADR-0010). Idempotent:
    /// re-subscribing to the same topic is a no-op, not an error.
    async fn save_messaging_subscription(
        &self,
        service_id: &str,
        topic: &str,
    ) -> anyhow::Result<()>;

    /// Removes one guest messaging subscription. Idempotent: deleting a
    /// non-existent row is not an error.
    async fn delete_messaging_subscription(
        &self,
        service_id: &str,
        topic: &str,
    ) -> anyhow::Result<()>;

    /// Removes every messaging subscription for a service (called from
    /// `ControlPlaneService::undeploy`'s cleanup).
    async fn delete_all_messaging_subscriptions_for_service(
        &self,
        service_id: &str,
    ) -> anyhow::Result<()>;

    /// Lists every persisted `(service_id, topic)` subscription, replayed
    /// into the broker on substrate startup.
    async fn list_all_messaging_subscriptions(&self) -> anyhow::Result<Vec<(String, String)>>;

    /// Saves (replacing) the validated FDAE policy document for a service.
    /// Last-write-wins -- unlike config generations, a policy has no
    /// generation ladder (ADR-0017: a grant that names a policy binds late by
    /// design, so tightening a deployed policy must take effect immediately).
    async fn save_fdae_policy(&self, service_id: &str, policy_json: &str) -> anyhow::Result<()>;

    /// Loads a service's persisted FDAE policy document, if any.
    async fn load_fdae_policy(&self, service_id: &str) -> anyhow::Result<Option<String>>;

    /// Removes a service's persisted FDAE policy, if any. Idempotent:
    /// deleting an absent row is not an error. Called from `undeploy` and
    /// from a `deploy` whose manifest no longer declares `fdae_policy`
    /// -- without this, a service's `fdae_policies` row outlives the
    /// manifest that declared it, and `AppSandboxEngine::resolve_fdae_policy`
    /// resurrects it from storage on the next cache miss even though native
    /// dispatch has correctly gone unfiltered.
    async fn delete_fdae_policy(&self, service_id: &str) -> anyhow::Result<()>;
}

#[async_trait]
pub trait ServiceStore: Send + Sync {
    /// Inserts a secret value into the service's private vault.
    async fn write_secret(&self, key: &str, secret_bytes: &[u8]) -> anyhow::Result<()>;

    /// Retrieves a secret value from the service's private vault.
    async fn reveal_secret(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>>;

    /// Removes a secret from the service's private vault. Removing a name
    /// that does not exist is not an error.
    async fn delete_secret(&self, key: &str) -> anyhow::Result<()>;

    /// Creates a collection (table) plus any requested field indexes.
    async fn create_collection(
        &self,
        schema: &host_store::CollectionSchema,
    ) -> Result<(), host_store::DataLayerError>;

    /// Drops a collection (table) if it exists.
    async fn drop_collection(&self, name: &str) -> Result<(), host_store::DataLayerError>;

    /// Executes raw DDL. Callers must have already verified the invocation is
    /// happening in a lifecycle (`init`/`migrate`) context -- this method
    /// trusts its caller and always attempts execution after a syntax check.
    async fn execute_ddl(&self, sql: &str) -> Result<(), host_store::DataLayerError>;

    /// Upserts a record. `creator_id` is supplied by the host and is always
    /// authoritative -- the WIT `record-write-value` has no `creator_id`
    /// field, so there is no guest-controlled value to override. `auth: None`
    /// is unfiltered (policy-absent services, lifecycle contexts, benches,
    /// tests); `Some` applies the ADR-0017 §4 Mode-A write check as
    /// `data-layer/write` -- pre-image reachability for an update, post-image
    /// reachability for a create or update (Postgres's `USING`/`WITH CHECK`
    /// split), plus CLS: a masked field may not be authored on create, nor
    /// changed on update. Resulting idempotency change: deleting/patching a
    /// row that does not exist under a policy denies rather than reporting
    /// not-found, since the pre-image check cannot distinguish "absent"
    /// from "present but unreachable" without becoming the existence oracle
    /// CLS-masking already refuses to provide.
    async fn put(
        &self,
        collection: &str,
        value: &host_store::RecordWriteValue,
        creator_id: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<(), host_store::DataLayerError>;

    /// Applies an RFC 7396 JSON merge-patch to an existing record's payload.
    /// See `put`'s doc comment for `auth`'s write-check semantics.
    async fn patch(
        &self,
        collection: &str,
        id: &str,
        patch_json: &[u8],
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<(), host_store::DataLayerError>;

    /// Fetches a record by id. Returns `Ok(None)` if the record does not
    /// exist -- a missing record is a valid state, not an error. `auth`
    /// applies the FDAE pushdown sieve (ADR-0017 Mode A) when present; an
    /// unreachable-but-existing row is indistinguishable from a missing one
    /// (`ReadOutcome::value == None`), per ADR-0007 "no result is a valid
    /// outcome". When the sieve's selected permission opted into the
    /// stage-4 after-step (`CompiledSieve.abac_permissions`), the returned
    /// row is still only the *sieve's* candidate -- `data_db` has no WASM
    /// engine and deliberately does not run the after-step itself; the
    /// ingress (`sandbox_wasm`/`control_plane`) runs it before the row ever
    /// reaches a caller.
    async fn get(
        &self,
        collection: &str,
        id: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<ReadOutcome<Option<host_store::RecordReadValue>>, host_store::DataLayerError>;

    /// Queries records matching an optional MongoDB-style JSON filter, with
    /// cursor pagination. Returns an empty list (not an error) when nothing
    /// matches. `auth` applies the FDAE pushdown sieve (ADR-0017 Mode B) when
    /// present, ANDed with the caller's own filter. Same stage-4 caveat as
    /// `get`: a returned page is the sieve's candidate set, not yet passed
    /// through `authorize-rows` when `abac_permissions` is non-empty -- that
    /// is the ingress's job. A post-hoc after-step denial/redaction can make
    /// a returned page shorter than `limit` even while `next_cursor` is
    /// still `Some`; callers must page until `next_cursor` is `None`, not
    /// stop at a short page.
    async fn query(
        &self,
        collection: &str,
        opts: &host_store::QueryOptions,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<ReadOutcome<host_store::QueryResult>, host_store::DataLayerError>;

    /// Reads the records matching a filter with exactly one `$search` term, in
    /// descending text-score order then `id`, at most `limit` (capped at 1000).
    /// There is no cursor; a short page means fewer rows after host filtering.
    async fn query_ranked(
        &self,
        collection: &str,
        opts: &host_store::RankedOptions,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<ReadOutcome<Vec<host_store::RankedRecord>>, host_store::DataLayerError>;

    /// Runs an aggregation (ADR-0007) over a collection: compiles
    /// the MongoDB-style aggregation document `pipeline` to a parameterized
    /// `GROUP BY`/`HAVING` query and returns the projected columns/rows.
    /// Safe by construction (whitelisted operators, all values bound) -- no
    /// capability gate, same trust level as `query`. `auth` applies the FDAE
    /// RLS sieve to the inner query; a CLS-active policy denies the whole
    /// aggregate rather than attempting a CLS-safe aggregation.
    async fn aggregate(
        &self,
        collection: &str,
        pipeline: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<host_store::RawQueryResult, host_store::DataLayerError>;

    /// Deletes a record by id. Idempotent when `auth` is absent: deleting a
    /// non-existent id is not an error. Under a policy (`auth: Some`), the
    /// pre-image reachability check cannot distinguish "absent" from
    /// "present but unreachable" -- so a missing row denies rather than
    /// staying idempotent; see `put`'s doc comment.
    async fn delete(
        &self,
        collection: &str,
        id: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<(), host_store::DataLayerError>;

    /// Deletes all records matching an optional filter, returning the number
    /// of affected rows. `auth` applies the FDAE pushdown sieve as a
    /// `data-layer/write` operation (deleting is a write, not a read).
    async fn delete_many(
        &self,
        collection: &str,
        filter: Option<&str>,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<u64, host_store::DataLayerError>;

    /// Applies all mutations in a single transaction, rolling back entirely
    /// on the first failure -- including the first unauthorized mutation
    /// when `auth` is `Some`: `batch_mutate` authorizes per mutation,
    /// inside the one transaction. See `put`'s doc comment for
    /// `auth`'s write-check semantics.
    async fn batch_mutate(
        &self,
        collection: &str,
        mutations: &[host_store::Mutation],
        creator_id: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<(), host_store::DataLayerError>;

    /// See the WIT doc on `create`. Returns the first id that already
    /// existed, having written nothing, or `None` when every row was created.
    async fn create(
        &self,
        collection: &str,
        values: &[host_store::RecordWriteValue],
        creator_id: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<Option<String>, host_store::DataLayerError>;

    /// Executes a privileged read-only raw-SQL query (ADR-0011). Callers must
    /// have already verified the `data-layer/admin` capability -- this method
    /// trusts its caller for authorization but enforces two invariants
    /// itself: (1) `params` are bound via `?` placeholders, never
    /// interpolated; (2) the statement is read-only (a mutating statement
    /// returns `permission-denied`).
    ///
    /// **One narrow, deliberate exception**: the `resolve-relation` path
    /// (in `crates/control_plane/src/synsvc_native.rs`) calls this
    /// without an admin check, for a caller holding no relevant capability
    /// at all. Safe there specifically because the SQL/params come from
    /// `syneroym_fdae::resolve_structural`, whose identifiers are
    /// schema-constrained (`sql_identifier`'s `^[A-Za-z_][A-Za-z0-9_]*$`),
    /// and authorization is a *different* gate --
    /// `Definition::resolvable_without_capability`, a policy-author opt-in
    /// -- not this method's own admin check. Not a precedent for other
    /// callers: everywhere else, the `data-layer/admin` precondition holds.
    async fn query_raw(
        &self,
        sql: &str,
        params: &[host_store::SqlValue],
    ) -> Result<host_store::RawQueryResult, host_store::DataLayerError>;

    /// Mode A point-in-time check (ADR-0017 §4): "may `auth`'s caller reach
    /// `id` in `collection` under `operation`?" Fail-closed: a policy-absent
    /// caller falls back to an existence check (D3); any compile/exec error
    /// or watchdog timeout returns `Ok(false)`, never surfaced as an error a
    /// caller could misread as "allowed".
    async fn check_access(
        &self,
        collection: &str,
        id: &str,
        operation: &str,
        auth: Option<&QueryAuth<'_>>,
    ) -> Result<bool, host_store::DataLayerError>;

    /// Lists the service's collections (user tables), excluding SQLite
    /// internals and the host's own `_vault`.
    async fn list_collections(&self) -> Result<Vec<String>, host_store::DataLayerError>;
}
