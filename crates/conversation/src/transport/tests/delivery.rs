//! Inbound delivery through the real `peer_deliver` path: signature check,
//! storage, the admission question to the app, and the answer to the sender.

use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use async_trait::async_trait;
use ed25519_dalek::SigningKey;
use syneroym_rpc::{
    Admission, ConversationDeliveryState, ConversationError, ConversationHost, ConversationMessage,
    ConversationNotifier, DropAnswer, NotifyOutcome,
};
use tokio::{task, time};

use super::{test_service, test_service_with, test_store};
use crate::{
    ConversationConfig, ConversationService,
    crypto::{self, Envelope, PrekeyBundle, Session, SessionCrypto, X3dhDoubleRatchetCrypto},
    dag::{
        DELETION_REQUEST_CONTENT_TYPE, REFUSAL_NOTICE_CONTENT_TYPE, deletion_request_body,
        refusal_notice_body,
    },
    envelope::{self, DeliveryPayload},
    ids::derive_conversation_id,
    store::{self, ConversationConfig as StoreConfig, ConversationStore, StoredMessage},
    transport::DeliveryAck,
};

const SVC: &str = "svc:receiver";

/// A remote peer that signs and encrypts the way a real sender does.
struct Sender {
    crypto: X3dhDoubleRatchetCrypto,
    session: Session,
    key: SigningKey,
    address: String,
}

impl Sender {
    async fn connect(service: &ConversationService, address: &str) -> Self {
        let bundle_bytes = service.prekey_bundle(SVC, address).await.unwrap();
        let bundle: PrekeyBundle = serde_json::from_slice(&bundle_bytes).unwrap();
        let store: ConversationStore = test_store();
        let crypto = X3dhDoubleRatchetCrypto::new();
        let session = crypto.begin_session(&store, address, SVC, &bundle).await.unwrap();
        let identity = store.local_identity_or_generate(crypto::generate_identity_bytes).unwrap();
        let secret: [u8; 32] = identity.sig_secret.as_slice().try_into().unwrap();
        Self { crypto, session, key: SigningKey::from_bytes(&secret), address: address.to_string() }
    }

    fn conversation(&self) -> String {
        derive_conversation_id(SVC, &self.address)
    }

    /// Delivers one message and returns the reason the receiver refused it,
    /// if it told the sender.
    async fn deliver_with_languages(
        &mut self,
        service: &ConversationService,
        id: &str,
        content_type: &str,
        languages: &[String],
        body: &[u8],
    ) -> Result<Option<String>, ConversationError> {
        let conversation = self.conversation();
        let ts = store::now_ms();
        let payload = DeliveryPayload {
            message_id: id.to_string(),
            conversation_id: conversation.clone(),
            author: self.address.clone(),
            sender_timestamp_ms: ts,
            content_type: content_type.to_string(),
            languages: languages.to_vec(),
            body: body.to_vec(),
            signature: envelope::sign(
                &self.key,
                id,
                &conversation,
                &self.address,
                ts,
                content_type,
                languages,
                body,
            ),
        };
        let env = self.crypto.encrypt(&mut self.session, &payload).unwrap();
        let ack =
            service.peer_deliver(SVC, &self.address, serde_json::to_vec(&env).unwrap()).await?;
        let ack: DeliveryAck = serde_json::from_slice(&ack).unwrap();
        Ok(ack.refused)
    }

    async fn deliver(
        &mut self,
        service: &ConversationService,
        id: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<Option<String>, ConversationError> {
        self.deliver_with_languages(service, id, content_type, &[], body).await
    }
}

/// Answers every admission question with a fixed outcome and counts them.
#[derive(Debug)]
struct Scripted {
    asked: AtomicUsize,
    answer: fn() -> NotifyOutcome,
    delay: Duration,
}

impl Scripted {
    fn new(answer: fn() -> NotifyOutcome) -> Arc<Self> {
        Arc::new(Self { asked: AtomicUsize::new(0), answer, delay: Duration::ZERO })
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl ConversationNotifier for Scripted {
    async fn notify_message(&self, _service_id: &str, _msg: ConversationMessage) -> NotifyOutcome {
        self.asked.fetch_add(1, Ordering::SeqCst);
        time::sleep(self.delay).await;
        (self.answer)()
    }

    async fn notify_delivery_state(&self, _: &str, _: String, _: ConversationDeliveryState) {}
}

fn accept() -> NotifyOutcome {
    NotifyOutcome::Answered(Admission::Accept)
}

fn drop_and_report() -> NotifyOutcome {
    NotifyOutcome::Answered(Admission::Drop(DropAnswer {
        reason: "rate-limited".to_string(),
        report: true,
    }))
}

fn register(service: &ConversationService, notifier: &Arc<Scripted>) {
    service.register_service_notifier(
        SVC.to_string(),
        Arc::downgrade(notifier) as Weak<dyn ConversationNotifier>,
    );
}

async fn stored(service: &ConversationService, id: &str) -> StoredMessage {
    service.store_for(SVC).await.unwrap().get_message(id).unwrap().unwrap()
}

#[tokio::test]
async fn a_repeated_delivery_does_not_ask_the_app_twice() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let notifier = Scripted::new(accept);
    register(&service, &notifier);
    let mut sender = Sender::connect(&service, "svc:sender").await;

    sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();
    sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();

    assert_eq!(notifier.asked(), 1);
    assert_eq!(stored(&service, "m:1").await.admission, "accepted");
}

#[tokio::test]
async fn a_message_with_no_app_listening_stays_undecided() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let mut sender = Sender::connect(&service, "svc:sender").await;

    sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();

    assert_eq!(stored(&service, "m:1").await.admission, "undecided");
}

#[tokio::test]
async fn an_app_without_a_handler_has_its_messages_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let notifier = Scripted::new(|| NotifyOutcome::NoHandler);
    register(&service, &notifier);
    let mut sender = Sender::connect(&service, "svc:sender").await;

    sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();

    assert_eq!(stored(&service, "m:1").await.admission, "accepted");
}

#[tokio::test]
async fn a_slow_app_does_not_hold_back_the_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let config = ConversationConfig {
        store: StoreConfig { admission_ask_timeout_ms: 50, ..StoreConfig::default() },
    };
    let service = test_service_with(dir.path(), config).await;
    let notifier = Arc::new(Scripted {
        asked: AtomicUsize::new(0),
        answer: accept,
        delay: Duration::from_secs(30),
    });
    register(&service, &notifier);
    let mut sender = Sender::connect(&service, "svc:sender").await;

    let started = Instant::now();
    let refused = sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();

    assert!(started.elapsed() < Duration::from_secs(5), "the ask must be cut short");
    assert_eq!(refused, None);
    assert_eq!(stored(&service, "m:1").await.admission, "undecided");
}

#[tokio::test]
async fn a_reported_drop_tells_the_sender_and_a_resend_hears_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let notifier = Scripted::new(drop_and_report);
    register(&service, &notifier);
    let mut sender = Sender::connect(&service, "svc:sender").await;

    let first = sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();
    assert_eq!(first.as_deref(), Some("rate-limited"));

    // The receipt was lost, so the sender delivers the same message again.
    let again = sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();
    assert_eq!(again.as_deref(), Some("rate-limited"));
    assert_eq!(notifier.asked(), 1, "the app is not asked a second time");
}

#[tokio::test]
async fn a_system_message_is_stored_as_accepted_and_never_put_to_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let notifier = Scripted::new(accept);
    register(&service, &notifier);
    let mut sender = Sender::connect(&service, "svc:sender").await;
    sender.deliver(&service, "m:1", "text/plain", b"hello").await.unwrap();

    let body = deletion_request_body("m:1");
    sender.deliver(&service, "m:del", DELETION_REQUEST_CONTENT_TYPE, &body).await.unwrap();

    let system = stored(&service, "m:del").await;
    assert!(system.system);
    assert_eq!(system.admission, "accepted");
    let store = service.store_for(SVC).await.unwrap();
    assert!(store.undecided_messages(i64::MAX).unwrap().is_empty());
    assert_eq!(notifier.asked(), 1, "only the ordinary message was asked about");
}

#[tokio::test]
async fn a_refusal_notice_is_capped_and_only_the_peer_may_send_it() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let store = service.store_for(SVC).await.unwrap();
    let mut peer = Sender::connect(&service, "svc:peer").await;
    let mut stranger = Sender::connect(&service, "svc:stranger").await;
    let conversation = peer.conversation();
    store.get_or_create_direct("svc:peer", &conversation, 1_000).unwrap();
    store
        .insert_outgoing_and_enqueue(
            &conversation,
            "m:mine",
            SVC,
            1_000,
            "text/plain",
            &[],
            b"to peer",
            &[0u8; 64],
            "svc:peer",
            1_000,
            false,
        )
        .unwrap();

    // A stranger names a message that is not in the stranger's conversation.
    let fake = refusal_notice_body("m:mine", "fake");
    stranger.deliver(&service, "m:fake", REFUSAL_NOTICE_CONTENT_TYPE, &fake).await.unwrap();
    assert_eq!(stored(&service, "m:mine").await.refused, None);

    let long = "r".repeat(500);
    let real = refusal_notice_body("m:mine", &long);
    peer.deliver(&service, "m:real", REFUSAL_NOTICE_CONTENT_TYPE, &real).await.unwrap();
    assert_eq!(stored(&service, "m:mine").await.refused.map(|r| r.chars().count()), Some(120));
}

#[tokio::test]
async fn direct_message_with_languages_is_stored_and_non_canonical_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let service = test_service(dir.path()).await;
    let mut peer = Sender::connect(&service, "svc:peer").await;

    let langs = vec!["ta".to_string(), "en".to_string()];
    peer.deliver_with_languages(&service, "m:langs", "text/plain", &langs, b"vanakkam")
        .await
        .unwrap();

    let msg = stored(&service, "m:langs").await;
    assert_eq!(msg.languages, langs);

    let non_canon = vec!["HI".to_string()];
    let res = peer
        .deliver_with_languages(&service, "m:bad-lang", "text/plain", &non_canon, b"hello")
        .await;
    assert!(matches!(res, Err(ConversationError::InvalidArgument(_))));

    let store = service.store_for(SVC).await.unwrap();
    assert!(store.get_message("m:bad-lang").unwrap().is_none());
}

fn signed_outbound_message(
    store: &ConversationStore,
    id: &str,
    conv: &str,
    author: &str,
    body: &[u8],
) -> StoredMessage {
    let ident = store.local_identity_or_generate(crypto::generate_identity_bytes).unwrap();
    let secret: [u8; 32] = ident.sig_secret.as_slice().try_into().unwrap();
    let key = SigningKey::from_bytes(&secret);
    let ts = store::now_ms();
    let sig = envelope::sign(&key, id, conv, author, ts, "text/plain", &[], body);
    StoredMessage {
        id: id.to_string(),
        conversation_id: conv.to_string(),
        author: author.to_string(),
        sender_timestamp_ms: ts,
        received_at_ms: ts,
        content_type: "text/plain".to_string(),
        languages: Vec::new(),
        body: body.to_vec(),
        signature: sig,
        outgoing: true,
        verified: true,
        state: ConversationDeliveryState::Pending,
        last_error: None,
        system: false,
        entry_id: None,
        admission: "accepted".to_string(),
        admission_reason: None,
        admission_changed_at: None,
        notify_attempts: 0,
        next_notify_at: None,
        report_refusal: false,
        refused: None,
        deleted_at: None,
        restored: false,
        visible_seq: 1,
    }
}

async fn seal_test_envelope(
    svc: &ConversationService,
    store: &ConversationStore,
    from: &str,
    to: &str,
    conv_id: &str,
    msg_id: &str,
    body: &[u8],
) -> Envelope {
    let msg = signed_outbound_message(store, msg_id, conv_id, from, body);
    let value = svc.sealed_envelope(from, store, to, &msg).await.unwrap();
    serde_json::from_value(value).unwrap()
}

struct TestPair {
    svc_a: Arc<ConversationService>,
    store_a: Arc<ConversationStore>,
    svc_b: Arc<ConversationService>,
    store_b: Arc<ConversationStore>,
    _dir_a: tempfile::TempDir,
    _dir_b: tempfile::TempDir,
}

async fn setup_pair() -> TestPair {
    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let svc_a = test_service(dir_a.path()).await;
    let svc_b = test_service(dir_b.path()).await;
    let store_a = svc_a.store_for("svc:a").await.unwrap();
    let store_b = svc_b.store_for("svc:b").await.unwrap();

    // Establish session A -> B.
    let bundle_b_bytes = svc_b.prekey_bundle("svc:b", "svc:a").await.unwrap();
    let bundle_b: PrekeyBundle = serde_json::from_slice(&bundle_b_bytes).unwrap();
    let s_ab = svc_a.crypto.begin_session(&store_a, "svc:a", "svc:b", &bundle_b).await.unwrap();
    svc_a.crypto.commit(&store_a, &s_ab).await.unwrap();

    TestPair { svc_a, store_a, svc_b, store_b, _dir_a: dir_a, _dir_b: dir_b }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_send_and_receive_never_desynchronizes_ratchet() {
    let pair = setup_pair().await;
    let (svc_a, store_a, svc_b, store_b) = (pair.svc_a, pair.store_a, pair.svc_b, pair.store_b);
    let conv_ab = derive_conversation_id("svc:a", "svc:b");
    let conv_ba = derive_conversation_id("svc:b", "svc:a");

    let e_a1 = seal_test_envelope(&svc_a, &store_a, "svc:a", "svc:b", &conv_ab, "a1", b"a1").await;
    svc_b.peer_deliver_impl("svc:b", "svc:a", e_a1).await.unwrap();

    // B replies with r2 (so A steps to a new receiving ratchet) and prepares p.
    let e_r2 = seal_test_envelope(&svc_b, &store_b, "svc:b", "svc:a", &conv_ba, "r2", b"r2").await;
    svc_a.peer_deliver_impl("svc:a", "svc:b", e_r2).await.unwrap();
    let e_p = seal_test_envelope(&svc_b, &store_b, "svc:b", "svc:a", &conv_ba, "p", b"p").await;

    // Pause A between decrypting p and committing it, then start an outbound seal
    // on A.
    let (entered, release) = svc_a.arm_after_decrypt_pause("svc:a");
    let svc_a_recv = Arc::clone(&svc_a);
    let recv_task =
        tokio::spawn(async move { svc_a_recv.peer_deliver_impl("svc:a", "svc:b", e_p).await });
    entered.await.unwrap();

    let svc_a_send = Arc::clone(&svc_a);
    let store_a_send = Arc::clone(&store_a);
    let m_mf = signed_outbound_message(&store_a, "mf", &conv_ab, "svc:a", b"mf");
    let send_task = tokio::spawn(async move {
        svc_a_send.sealed_envelope("svc:a", &store_a_send, "svc:b", &m_mf).await
    });
    task::yield_now().await;
    time::sleep(Duration::from_millis(20)).await;
    assert!(!send_task.is_finished(), "per-peer session lock must block outbound sealing");

    let _ = release.send(());
    let (mf_res, p_res) = tokio::join!(send_task, recv_task);
    let e_mf: Envelope = serde_json::from_value(mf_res.unwrap().unwrap()).unwrap();
    p_res.unwrap().unwrap();

    svc_b.peer_deliver_impl("svc:b", "svc:a", e_mf).await.unwrap();

    // Later A -> B and B -> A messages must both decrypt cleanly.
    let e_adv =
        seal_test_envelope(&svc_a, &store_a, "svc:a", "svc:b", &conv_ab, "adv", b"adv").await;
    svc_b.peer_deliver_impl("svc:b", "svc:a", e_adv).await.unwrap();

    let e_garden =
        seal_test_envelope(&svc_b, &store_b, "svc:b", "svc:a", &conv_ba, "garden", b"garden").await;
    svc_a.peer_deliver_impl("svc:a", "svc:b", e_garden).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_inbound_deliveries_preserve_ratchet_state() {
    let pair = setup_pair().await;
    let (svc_a, store_a, svc_b) = (pair.svc_a, pair.store_a, pair.svc_b);
    let conv_ab = derive_conversation_id("svc:a", "svc:b");

    let e1 = seal_test_envelope(&svc_a, &store_a, "svc:a", "svc:b", &conv_ab, "m1", b"m1").await;
    let e2 = seal_test_envelope(&svc_a, &store_a, "svc:a", "svc:b", &conv_ab, "m2", b"m2").await;
    let e3 = seal_test_envelope(&svc_a, &store_a, "svc:a", "svc:b", &conv_ab, "m3", b"m3").await;

    // Pause B after decrypting m2 (out of order, so m1 needs its skipped key) and
    // start m1.
    let (entered, release) = svc_b.arm_after_decrypt_pause("svc:b");
    let svc_b2 = Arc::clone(&svc_b);
    let d2 = tokio::spawn(async move { svc_b2.peer_deliver_impl("svc:b", "svc:a", e2).await });
    entered.await.unwrap();

    let svc_b1 = Arc::clone(&svc_b);
    let d1 = tokio::spawn(async move { svc_b1.peer_deliver_impl("svc:b", "svc:a", e1).await });
    task::yield_now().await;
    time::sleep(Duration::from_millis(20)).await;
    assert!(!d1.is_finished(), "per-peer session lock must serialize inbound deliveries");

    let _ = release.send(());
    let (r1, r2) = tokio::join!(d1, d2);
    r1.unwrap().unwrap();
    r2.unwrap().unwrap();

    svc_b.peer_deliver_impl("svc:b", "svc:a", e3).await.unwrap();
}
