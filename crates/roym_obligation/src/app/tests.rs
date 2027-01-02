//! Shared fixtures for the obligation service's in-crate tests.

use std::sync::{Arc, atomic::AtomicUsize};

use serde_json::json;
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    revocations::AnchorRevocations,
    signing::{Principal, SigningIdentity},
};
use syneroym_identity::{
    Identity,
    substrate::{canonicalize_json_value, derive_did_key},
};
use syneroym_roym_core::{
    clock, eep,
    envelope::Response,
    method::obligation::{ClaimInput, IssueInput, IssueOutput},
    record::{Envelope, RecordDraft as CoreRecordDraft},
    signing::{
        CERTIFICATE_ID, CERTIFICATES, DelegationCertificate, MAX_CERTIFICATE_LIFETIME_SECS,
        SCOPE_RECORD_SIGNING, StoredCertificate,
    },
    testing::TestHost,
};

use crate::app::store::{AckRow, EEPS, HELD, OutRow, VersionRow};

pub(crate) const AGREEMENT: &str = "rec_agreement_1";
pub(crate) const COMMITMENT: &str = "c1";
pub(crate) const CURRENCY: &str = "INR";
pub(crate) const FACE: i64 = 20_000;
pub(crate) const LIFE: u64 = 7 * 24 * 60 * 60;

/// One person's signing host: a master key, a service key and its
/// record-signing certificate.
pub(crate) struct Person {
    pub(crate) host: TestHost,
    pub(crate) master_did: String,
    pub(crate) service_did: String,
    pub(crate) service_key: Arc<Identity>,
    pub(crate) cert_json: String,
    pub(crate) signs: Arc<AtomicUsize>,
}

pub(crate) fn person() -> Person {
    person_from(0, None)
}

/// A person whose signing clock runs `offset_secs` ahead of the wall clock,
/// as the parity harness's fixed clock does.
pub(crate) fn person_with_offset(offset_secs: u64) -> Person {
    person_from(offset_secs, None)
}

/// A person whose record-signing certificate was issued at `cert_issued_at`,
/// so tests can sign records in the past before `backup_at_secs`.
pub(crate) fn person_cert_at(cert_issued_at: u64) -> Person {
    person_from(0, Some(cert_issued_at))
}

fn person_from(offset_secs: u64, cert_issued_at: Option<u64>) -> Person {
    let master = Arc::new(Identity::generate().unwrap());
    let master_did = derive_did_key(&master.public_key());
    let service_key = Arc::new(Identity::generate().unwrap());
    let service_did = derive_did_key(&service_key.public_key());
    let cert = match cert_issued_at {
        Some(issued_at_secs) => {
            let expires_at_secs = issued_at_secs + MAX_CERTIFICATE_LIFETIME_SECS;
            let payload = canonicalize_json_value(&json!({
                "master_did": master_did,
                "temporary_did": service_did,
                "issued_at_secs": issued_at_secs,
                "expires_at_secs": expires_at_secs,
                "scope": SCOPE_RECORD_SIGNING,
            }));
            let bytes = serde_json::to_vec(&payload).unwrap();
            let signature = z32::encode(&master.sign(&bytes).to_bytes());
            DelegationCertificate {
                master_did: master_did.clone(),
                temporary_did: service_did.clone(),
                issued_at_secs,
                expires_at_secs,
                scope: SCOPE_RECORD_SIGNING.to_string(),
                signature,
            }
        }
        None => DelegationCertificate::issue(
            &master,
            service_key.public_key(),
            MAX_CERTIFICATE_LIFETIME_SECS,
            SCOPE_RECORD_SIGNING.to_string(),
        )
        .unwrap(),
    };
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_now(clock::now_secs() + offset_secs);
    host.set_signing_id(SigningIdentity {
        signing_did: service_did.clone(),
        pubkey_hex: String::new(),
        owner_did: Some(master_did.clone()),
    });
    host.set_storage_row(
        CERTIFICATES,
        CERTIFICATE_ID,
        &StoredCertificate {
            signing_did: service_did.clone(),
            master_did: master_did.clone(),
            issued_at_secs: cert.issued_at_secs,
            expires_at_secs: cert.expires_at_secs,
            certificate: cert.to_json().unwrap(),
        },
    );
    let person = Person {
        host,
        master_did,
        service_did,
        service_key,
        cert_json: cert.to_json().unwrap(),
        signs: Arc::new(AtomicUsize::new(0)),
    };
    install_signer(&person, Arc::new(|_call| 0));
    person
}

/// Installs the record signer. `extra_secs` maps the call number to an
/// extra delay, so a test can make the host's stamp move between two
/// signatures of one issue.
pub(crate) fn install_signer<F>(person: &Person, extra_secs: Arc<F>)
where
    F: Fn(u64) -> u64 + Send + Sync + 'static,
{
    let counter = person.signs.clone();
    let master_did = person.master_did.clone();
    let service_did = person.service_did.clone();
    let cert_json = person.cert_json.clone();
    let key = person.service_key.clone();
    person.host.set_record_signer(move |draft, principal, now| {
        let call = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) as u64;
        let (issuer, delegation) = match principal {
            Principal::Service => (service_did.clone(), None),
            Principal::Delegated(_) => (master_did.clone(), Some(cert_json.clone())),
        };
        let payload = serde_json::from_str(&draft.payload).unwrap();
        let core = CoreRecordDraft {
            version: draft.version,
            record_type: draft.record_type,
            subject: draft.subject,
            payload,
            expires_at_secs: draft.expires_at_secs,
            supersedes: draft.supersedes,
        };
        let at = now + extra_secs(call);
        let (mut env, bytes) = Envelope::unsigned(core, issuer, delegation, at).unwrap();
        env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
        Ok(env.to_json().unwrap())
    });
}

impl Person {
    pub(crate) fn signs(&self) -> usize {
        self.signs.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// This node's own obligation address, which `invocation.service-id`
    /// answers and every version it signs carries.
    pub(crate) fn address(&self) -> String {
        format!("did:key:roym-obligation-{}", short(&self.master_did))
    }

    pub(crate) fn use_service_id(&self) {
        self.host.set_service_id(self.address());
    }
}

pub(crate) fn address_of(person: &Person) -> String {
    person.address()
}

pub(crate) fn holder_did() -> String {
    derive_did_key(&Identity::generate().unwrap().public_key())
}

fn short(did: &str) -> String {
    did.chars().rev().take(12).collect()
}

/// Answers `catalog.intent.offered-currencies`, so `can-issue` has a
/// `catalog` to ask.
pub(crate) fn stub_catalog(host: &TestHost, currencies: &[&str], active_offers: u32) {
    let currencies: Vec<String> = currencies.iter().map(|c| (*c).to_string()).collect();
    let reply = json!({
        "result": {
            "currencies": currencies,
            "active_offers": active_offers,
        }
    })
    .to_string();
    host.on_call("catalog", "intent.offered-currencies", move |_| Ok(reply.clone()));
}

pub(crate) fn issue_input(holder: &str) -> IssueInput {
    IssueInput {
        agreement: AGREEMENT.to_string(),
        commitment_id: COMMITMENT.to_string(),
        holder_did: holder.to_string(),
        currency: CURRENCY.to_string(),
        face_value_minor: FACE,
        expires_in_secs: LIFE,
        transferable: true,
        home_exchange: None,
        found_card: None,
    }
}

/// Issues one version from `issuer` to `holder` and answers its envelope.
pub(crate) async fn issue_to(issuer: &Person, holder: &str) -> IssueOutput {
    issuer.use_service_id();
    crate::app::issue::issue(&issuer.host, issue_input(holder)).await.unwrap()
}

pub(crate) fn stored_versions(host: &TestHost) -> Vec<VersionRow> {
    host.stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, payload)| {
            id.starts_with("ver:")
                .then(|| serde_json::from_slice::<VersionRow>(&payload).ok())
                .flatten()
        })
        .collect()
}

pub(crate) fn stored_rows_of(host: &TestHost, collection: &str) -> Vec<String> {
    stored_ids(host, collection)
}

pub(crate) fn stored_ids(host: &TestHost, collection: &str) -> Vec<String> {
    host.stored_rows(collection).into_iter().map(|(id, _)| id).collect()
}

/// The claim a `transaction` makes for a returned version.
pub(crate) fn claim_input_for(
    agreement: &str,
    commitment_id: &str,
    envelope: &str,
    quote_expires: u64,
) -> ClaimInput {
    let env = Envelope::from_json(envelope).unwrap();
    let payload = eep::parse_payload(&env.payload).unwrap();
    ClaimInput {
        agreement: agreement.to_string(),
        commitment_id: commitment_id.to_string(),
        eep_id: payload.eep_id,
        version: payload.version,
        eep_record: env.record_id().unwrap(),
        face_value_minor: payload.face_value_minor,
        currency: payload.currency,
        holder_did: payload.holder_did,
        quote_expires_at_secs: quote_expires,
    }
}

pub(crate) fn error_code(resp: &Response) -> String {
    resp.error.as_ref().map(|e| e.message.clone()).unwrap_or_default()
}

pub(crate) fn clock_now() -> u64 {
    clock::now_secs()
}

/// Answers an empty revocation list for `master_did`.
pub(crate) fn set_good_anchor(host: &TestHost, master_did: &str, now: u64) {
    host.set_anchor(master_did, Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: now }));
}

/// Two people whose hosts trust each other's anchors, both with a service id.
pub(crate) fn setup_pair(now: u64) -> (Person, Person) {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);
    set_good_anchor(&bob.host, &alice.master_did, now);
    set_good_anchor(&bob.host, &bob.master_did, now);
    (alice, bob)
}

/// One stored row's payload as text, or `None` when the row is absent.
pub(crate) fn row_json(host: &TestHost, collection: &str, id: &str) -> Option<String> {
    host.stored_rows(collection)
        .into_iter()
        .find(|(key, _)| key == id)
        .and_then(|(_, value)| String::from_utf8(value).ok())
}

/// Every queued `obligation.deliver` row.
pub(crate) fn queued_delivers(host: &TestHost) -> Vec<OutRow> {
    host.stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            if !id.starts_with("out:") {
                return None;
            }
            let out = serde_json::from_slice::<OutRow>(&bytes).ok()?;
            (out.method == "obligation.deliver").then_some(out)
        })
        .collect()
}

/// The row ids a held version makes, as a set.
pub(crate) fn held_ids(host: &TestHost) -> Vec<String> {
    stored_ids(host, HELD)
}

/// The `state` of the latest stored `ack:` row, if any.
pub(crate) fn last_ack_state(host: &TestHost) -> Option<String> {
    host.stored_rows(HELD)
        .into_iter()
        .filter(|(id, _)| id.starts_with("ack:"))
        .filter_map(|(_, payload)| serde_json::from_slice::<AckRow>(&payload).ok())
        .map(|row| row.send.state)
        .next_back()
}
