use serde_json::{Value, json};
use syneroym_app_host::types::{
    proxy::{CallTarget, ProxyError},
    signing::SigningIdentity,
};
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    membership::{self, MembershipEvidence},
    method::{exchange::ExchangeSettings, membership::StatusOutput},
    testing::{HostCallKind, TestHost},
};

use super::admit_publish;
use crate::app::{
    AUTHORITY_STATE, SETTINGS, SETTINGS_KEY, STATUS_CACHE, ensure_coll, put_json,
    search_ops::tests::sample_payload,
    status_cache::{
        AuthorityState, CacheRow, cache_key, ensure_status_cache,
        tests::{member_did, signed_credential},
    },
};

/// An exchange with its own authority and one remote authority, and a
/// publisher who may or may not be a member of either.
struct Fixture {
    host: TestHost,
    own_key: Identity,
    own: String,
    remote_key: Identity,
    remote: String,
    publisher: String,
    now: u64,
}

const REMOTE_ADDRESS: &str = "remote-address";

fn settings(mode: &str, authorities: &[(&str, &str)]) -> ExchangeSettings {
    let authorities: Vec<Value> = authorities
        .iter()
        .map(|(address, issuer)| json!({ "address": address, "issuer_did": issuer, "label": "G" }))
        .collect();
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": ["gardening"],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": mode, "authorities": authorities },
        "status_cache_secs": 900,
    }))
    .unwrap()
}

impl Fixture {
    /// Policy order: the remote authority first, the own authority second,
    /// so a read order that follows the policy would show.
    async fn new(mode: &str) -> Self {
        let own_key = Identity::generate().unwrap();
        let remote_key = Identity::generate().unwrap();
        let publisher_key = Identity::generate().unwrap();
        let own = member_did(&own_key);
        let remote = member_did(&remote_key);
        let host = TestHost::default();
        let now = clock::now_secs();
        host.set_now(now);
        host.set_signing_id(SigningIdentity {
            signing_did: "did:key:zSigning".to_string(),
            pubkey_hex: String::new(),
            owner_did: Some(own.clone()),
        });
        ensure_coll(&host, SETTINGS, &[]).await.unwrap();
        let policy = settings(mode, &[(REMOTE_ADDRESS, &remote), ("own-address", &own)]);
        put_json(&host, SETTINGS, SETTINGS_KEY, &policy).await.unwrap();
        ensure_status_cache(&host).await.unwrap();
        Self { host, own_key, own, remote_key, remote, publisher: member_did(&publisher_key), now }
    }

    fn settings(&self, mode: &str) -> ExchangeSettings {
        settings(mode, &[(REMOTE_ADDRESS, &self.remote), ("own-address", &self.own)])
    }

    fn evidence(&self, key: &Identity, issuer: &str) -> MembershipEvidence {
        MembershipEvidence {
            credentials: vec![signed_credential(
                key,
                issuer,
                &self.publisher,
                self.now + 10_000,
                self.now - 10,
            )],
            ..Default::default()
        }
    }

    /// Makes one authority answer `membership.status` with this evidence.
    fn answer(&self, service: &str, issuer: &str, evidence: MembershipEvidence) {
        let out = StatusOutput {
            issuer_did: Some(issuer.to_string()),
            member_did: self.publisher.clone(),
            evidence,
            answered_at_secs: self.now,
        };
        let raw = json!({ "result": out }).to_string();
        self.host.on_call(service, "membership.status", move |_params: String| Ok(raw.clone()));
    }

    fn not_a_member(&self, service: &str, issuer: &str) {
        self.answer(service, issuer, MembershipEvidence::default());
    }

    async fn mark_answered(&self, issuer: &str, at: u64) {
        let mut state = AuthorityState::new("a", at);
        state.last_ok_secs = Some(at);
        put_json(&self.host, AUTHORITY_STATE, issuer, &state).await.unwrap();
    }

    async fn cache(&self, issuer: &str, evidence: MembershipEvidence) {
        let summary =
            membership::listed_window_summary(&evidence, issuer, &self.publisher, self.now);
        let row = CacheRow {
            issuer_did: issuer.to_string(),
            member_did: self.publisher.clone(),
            evidence,
            authority_updated_at_secs: self.now,
            read_at_secs: self.now,
            listed_windows_synced: true,
            valid_from_secs: summary.valid_from_secs,
            valid_until_secs: summary.valid_until_secs,
            intent_suspensions: summary.intent_suspensions,
        };
        put_json(&self.host, STATUS_CACHE, &cache_key(issuer, &self.publisher), &row)
            .await
            .unwrap();
    }

    async fn publish(&self, mode: &str) -> Result<(), Value> {
        let mut payload = sample_payload();
        payload.categories = vec!["gardening".to_string()];
        admit_publish(&self.host, &self.settings(mode), &self.publisher, &payload, self.now)
            .await
            .map_err(|response| serde_json::to_value(response).unwrap())
    }

    fn targets(&self) -> Vec<String> {
        let log = self.host.call_log();
        assert!(log.iter().all(|call| call.kind == HostCallKind::Single), "{log:?}");
        log.iter()
            .flat_map(|call| call.calls.iter())
            .map(|call| match &call.target {
                CallTarget::Service(address) | CallTarget::Dependency(address) => address.clone(),
            })
            .collect()
    }

    fn state_rows(&self) -> usize {
        self.host.stored_rows(AUTHORITY_STATE).len()
    }
}

fn verdict_reasons(refusal: &Value) -> Vec<String> {
    refusal["error"]["data"]["verdicts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["verdict"]["reason"].as_str().unwrap_or("none").to_string())
        .collect()
}

fn verdict_issuers(refusal: &Value) -> Vec<String> {
    refusal["error"]["data"]["verdicts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["authority"]["issuer_did"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn missing_rows_are_read_with_plain_calls_own_first_and_state_stays_untouched() {
    let f = Fixture::new("members").await;
    f.not_a_member("membership", &f.own);
    f.not_a_member(REMOTE_ADDRESS, &f.remote);

    let refusal = f.publish("members").await.unwrap_err();

    assert_eq!(f.targets(), vec!["membership".to_string(), REMOTE_ADDRESS.to_string()]);
    assert_eq!(refusal["error"]["data"]["admission"], "not-admitted");
    assert_eq!(verdict_issuers(&refusal), vec![f.remote.clone(), f.own.clone()]);
    assert_eq!(f.state_rows(), 0, "a publish-time read writes no authority state");
}

#[tokio::test]
async fn a_remote_member_is_admitted_after_the_own_authority_says_no() {
    let f = Fixture::new("members").await;
    f.not_a_member("membership", &f.own);
    f.answer(REMOTE_ADDRESS, &f.remote, f.evidence(&f.remote_key, &f.remote));

    f.publish("members").await.unwrap();

    assert_eq!(f.targets(), vec!["membership".to_string(), REMOTE_ADDRESS.to_string()]);
    assert_eq!(f.state_rows(), 0);
    assert_eq!(f.host.stored_rows(STATUS_CACHE).len(), 1, "the valid answer is cached");
}

#[tokio::test]
async fn the_loop_stops_at_the_first_valid_verdict() {
    let f = Fixture::new("members").await;
    f.answer("membership", &f.own, f.evidence(&f.own_key, &f.own));
    f.not_a_member(REMOTE_ADDRESS, &f.remote);

    f.publish("members").await.unwrap();

    assert_eq!(f.targets(), vec!["membership".to_string()]);
}

#[tokio::test]
async fn a_fresh_valid_row_admits_with_no_call() {
    let f = Fixture::new("members").await;
    f.cache(&f.remote, f.evidence(&f.remote_key, &f.remote)).await;
    f.mark_answered(&f.remote, f.now - 5).await;
    f.mark_answered(&f.own, f.now - 5).await;

    f.publish("members").await.unwrap();

    assert!(f.host.call_log().is_empty());
}

#[tokio::test]
async fn a_stale_authority_gives_a_stale_verdict_and_no_call() {
    let f = Fixture::new("members").await;
    f.mark_answered(&f.remote, f.now - 2 * 86_400).await;
    f.mark_answered(&f.own, f.now - 2 * 86_400).await;

    let refusal = f.publish("members").await.unwrap_err();

    assert!(f.host.call_log().is_empty());
    assert_eq!(verdict_reasons(&refusal), vec!["authority-stale", "authority-stale"]);
}

#[tokio::test]
async fn an_authority_with_a_known_failure_is_not_called_and_reads_as_unreadable() {
    let f = Fixture::new("members").await;
    let mut state = AuthorityState::new(REMOTE_ADDRESS, f.now - 100);
    state.last_ok_secs = Some(f.now - 100);
    state.last_error = Some("timed-out".to_string());
    put_json(&f.host, AUTHORITY_STATE, &f.remote, &state).await.unwrap();
    f.not_a_member("membership", &f.own);

    let refusal = f.publish("members").await.unwrap_err();

    assert_eq!(f.targets(), vec!["membership".to_string()]);
    assert_eq!(verdict_reasons(&refusal)[0], "authority-unreadable");
    let kept: Value = serde_json::from_slice(&f.host.stored_rows(AUTHORITY_STATE)[0].1).unwrap();
    assert_eq!(kept["last_error"], "timed-out", "the read does not clear the error");
}

#[tokio::test]
async fn a_known_failure_does_not_hide_a_fresh_valid_row() {
    let f = Fixture::new("members").await;
    let mut state = AuthorityState::new(REMOTE_ADDRESS, f.now - 100);
    state.last_ok_secs = Some(f.now - 100);
    state.last_error = Some("timed-out".to_string());
    put_json(&f.host, AUTHORITY_STATE, &f.remote, &state).await.unwrap();
    f.cache(&f.remote, f.evidence(&f.remote_key, &f.remote)).await;

    f.publish("members").await.unwrap();

    assert!(f.host.call_log().is_empty());
}

#[tokio::test]
async fn a_dead_remote_authority_reads_as_unreadable_and_the_own_one_still_admits() {
    let f = Fixture::new("members").await;
    f.answer("membership", &f.own, f.evidence(&f.own_key, &f.own));
    f.host
        .on_call(REMOTE_ADDRESS, "membership.status", |_params: String| Err(ProxyError::TimedOut));

    f.publish("members").await.unwrap();
    assert_eq!(f.targets(), vec!["membership".to_string()]);
    assert_eq!(f.state_rows(), 0);
}

#[tokio::test]
async fn a_failed_read_gives_an_unreadable_verdict_and_writes_no_state() {
    let f = Fixture::new("members").await;
    f.not_a_member("membership", &f.own);
    f.host
        .on_call(REMOTE_ADDRESS, "membership.status", |_params: String| Err(ProxyError::TimedOut));

    let refusal = f.publish("members").await.unwrap_err();

    assert_eq!(verdict_reasons(&refusal)[0], "authority-unreadable");
    assert_eq!(f.state_rows(), 0);
}

#[tokio::test]
async fn open_mode_makes_no_call_and_writes_no_state() {
    let f = Fixture::new("open").await;

    f.publish("open").await.unwrap();

    assert!(f.host.call_log().is_empty());
    assert_eq!(f.state_rows(), 0);
}
