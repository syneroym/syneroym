//! Row ids and typed rows of the obligation service.
//!
//! Issuer-side rows live in `eeps`, holder-side rows in `held`, as the
//! design says. The keys are the whole record: a fence row is never deleted
//! while its EEP lives.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{CollectionSchema, IndexDefinition, IndexType, RecordWriteValue},
};
use syneroym_roym_core::{
    eep::{
        AcknowledgedType, EepPayload,
        requests::{DeclineCode, PriceCheck},
    },
    method::obligation::ReleaseWhy,
    record::Envelope,
};

pub const EEPS: &str = "eeps";
pub const HELD: &str = "held";
pub const OPEN_CLAIMS: &str = "open_claims";
pub const OUTBOX: &str = "outbox";
pub const SETTINGS: &str = "settings";
pub const COUNTERS: &str = "counters";
pub const EEP_LOG: &str = "eep_log";

pub const SALT_ID: &str = "salt";
pub const RESTORE_LATEST_ID: &str = "restore:latest";

fn is_false(value: &bool) -> bool {
    !*value
}

/// One signed version the issuer wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRow {
    pub envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    pub status: String,
    pub expires_at_secs: u64,
    pub issued_at_secs: u64,
    /// `good` or `unknown`: the status the verification gave when the
    /// version was admitted. Opening the wallet reads no anchor.
    pub revocation: String,
    /// True when this row was restored from a holder's copy during catch-up.
    #[serde(default, skip_serializing_if = "is_false")]
    pub caught_up: bool,
}

/// One acknowledgement this issuer received and stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceivedAckRow {
    pub ack_envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub received_at_secs: u64,
}

/// The marker that the queue accepted an `out:` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentRow {
    pub sent_at_secs: u64,
}

/// What the last status read taught this node about one issuer's mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxOfRow {
    /// `none` or a mailbox DID. `unknown` is never stored, so a failed
    /// lookup never shows a false warning and never erases a known value.
    pub value: String,
    pub read_at_secs: u64,
}

/// One recorded restore of an old backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreRow {
    pub backup_at_secs: u64,
    pub restored_at_secs: u64,
}

/// One version this node holds but did not issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldRow {
    pub envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub issuer_address: String,
    pub status: String,
    pub expires_at_secs: u64,
    pub revocation: String,
}

/// One acknowledgement this node signed and queued, and its send state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AckRow {
    pub ack_envelope: String,
    #[serde(flatten)]
    pub send: SendState,
}

/// One demand this node signed and queued against an offering, holder side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolderDemandRow {
    /// `demand`: the indexed field the list filters on, so it never scans
    /// every row of `held`.
    pub kind: String,
    pub envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub intent_envelope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub answer_by_secs: u64,
    pub send: SendState,
    #[serde(default)]
    pub answer: Option<DemandAnswer>,
    #[serde(default)]
    pub price_check: Option<PriceCheck>,
}

/// Answer recorded on a holder's demand row: a quote id or a signed decline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandAnswer {
    pub kind: String,
    pub record_id: String,
    pub at_secs: u64,
    #[serde(default)]
    pub envelope: Option<String>,
}

/// One record this node signed and still has to hand to the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutRow {
    pub target: String,
    pub method: String,
    pub request: String,
    pub retry_until_secs: u64,
    pub deposit_first: bool,
}

fn default_acknowledged_type() -> AcknowledgedType {
    AcknowledgedType::EepDecline
}

/// An acknowledgement a wire call could not sign: `deliver` runs under the
/// sender's session, and this node signs only its own records. The drive
/// signs it later, under this node's own session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAckRow {
    pub decline_record_id: String,
    #[serde(default = "default_acknowledged_type")]
    pub record_type: AcknowledgedType,
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub holder_did: String,
    pub issuer_address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_envelope: Option<String>,
}

/// Shared queued-send status fields on outbound answer and request rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendState {
    pub idempotency_key: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_mailbox: Option<String>,
    #[serde(default)]
    pub last_read_at_secs: u64,
    #[serde(default)]
    pub proofs: Vec<String>,
    #[serde(default)]
    pub final_read: bool,
}

impl SendState {
    /// A row just handed to the queue, with no status read yet.
    pub(crate) fn new(idempotency_key: String) -> Self {
        Self {
            idempotency_key,
            state: "sent".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
        }
    }
}

/// Index entry in `outbox` for an unsent `out:` row in `eeps`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingOutboxRow {
    pub collection: String,
    pub answer_row_id: String,
    pub created_at_secs: u64,
}

/// Index entry in `outbox` for a sent issuer row awaiting final status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollOutboxRow {
    pub answer_row_id: String,
}

/// Index entry in `outbox` for a pending decline or split row in `eeps`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRowIndex {
    pub row_id: String,
}

/// Wire split request waiting for the system drive pass to sign and send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingSplitRow {
    pub request_record_id: String,
    pub round: u32,
    pub request_envelope: String,
    pub version_envelope: String,
    pub created_at_secs: u64,
}

/// Coded decline waiting for the system drive pass to sign and queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDeclineRow {
    pub record_id: String,
    pub holder_did: String,
    pub eep_id: String,
    pub version: u32,
    pub reply_to: String,
    pub answer_by_secs: u64,
    pub code: DeclineCode,
    pub created_at_secs: u64,
}

/// One limit counter, for one key and one time bucket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterRow {
    pub n: u64,
}

/// The node salt the per-caller slot is keyed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaltRow {
    pub salt_hex: String,
}

/// One demand received on the issuer's side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuerDemandRow {
    /// `demand`: the indexed field the list filters on, so it never scans
    /// every row of `eeps`.
    pub kind: String,
    pub envelope: String,
    pub version_envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    pub intent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub reply_to: String,
    pub conversation_address: String,
    pub answer_by_secs: u64,
    pub reached_at_secs: u64,
    #[serde(default)]
    pub via_mailbox: Option<String>,
    pub state: String,
    #[serde(default)]
    pub answered_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_record_id: Option<String>,
}

/// One decline the issuer signed and queued against a holder's request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclineRow {
    #[serde(default)]
    pub kind: String,
    pub envelope: String,
    pub coded: bool,
    pub answer_by_secs: u64,
    #[serde(flatten)]
    pub send: SendState,
}

/// One issuer-side split request handled by this node (`req:<request>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitReqRow {
    pub request_record_id: String,
    pub eep_id: String,
    pub version: u32,
    pub parts_count: usize,
    pub created_at_secs: u64,
}

/// Tracks one outbound `obligation.deliver` batch of split records
/// (`reqsend:<request>:<chunk>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReqSendRow {
    pub request_record_id: String,
    pub chunk: usize,
    #[serde(flatten)]
    pub send: SendState,
}

/// One holder-side split request sent to an issuer (`split:<request>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolderSplitRow {
    pub kind: String,
    pub request_record_id: String,
    pub envelope: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    pub issuer_did: String,
    pub parts: Vec<i64>,
    #[serde(flatten)]
    pub send: SendState,
    #[serde(default)]
    pub answer: Option<DemandAnswer>,
}

/// One issuer-side holdings request handled by this node (`holdreq:<request>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingsReqRow {
    #[serde(default)]
    pub kind: String,
    pub request_record_id: String,
    pub holder_did: String,
    pub version_count: usize,
    pub created_at_secs: u64,
}

/// Tracks one outbound `obligation.deliver` batch of holdings versions
/// (`holdingsend:<request>:<chunk>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingSendRow {
    pub request_record_id: String,
    pub chunk: usize,
    #[serde(flatten)]
    pub send: SendState,
}

/// One holder-side holdings request sent to an issuer (`holdings:<request>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolderHoldingsRow {
    pub kind: String,
    pub request_record_id: String,
    pub envelope: String,
    pub holder_did: String,
    pub issuer_did: String,
    pub issuer_address: String,
    #[serde(flatten)]
    pub send: SendState,
}

/// Conflicting version seen at the same `(eep_id, version)` with a different
/// `record_id` (`fork:<eep_id>:<version>:<other_record_id>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkRow {
    /// `fork`: the indexed field the list filters on, so it never scans
    /// every row of `eeps` or `held`.
    pub kind: String,
    pub eep_id: String,
    /// The version the other record names. A rule 5 row pairs a stale
    /// holder version with the issuer's newer chain, so this can differ from
    /// `existing_version`; two records of one version share both.
    pub version: u32,
    pub existing_record_id: String,
    /// The version of the stored record this row names.
    pub existing_version: u32,
    pub other_record_id: String,
    pub envelope: String,
    pub detected_at_secs: u64,
}

/// Reverse lookup from a decline record id to the demand it answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclRecRow {
    pub demand_record_id: String,
}

/// One claim round on a live EEP version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimRow {
    pub agreement: String,
    pub commitment_id: String,
    pub quote_expires_at_secs: u64,
    pub created_at_secs: u64,
}

/// Why a claim round was freed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FreeWhy {
    DealEnded,
    CommitmentCancelled,
    Lapsed,
}

impl From<ReleaseWhy> for FreeWhy {
    fn from(why: ReleaseWhy) -> Self {
        match why {
            ReleaseWhy::DealEnded => Self::DealEnded,
            ReleaseWhy::CommitmentCancelled => Self::CommitmentCancelled,
        }
    }
}

/// Marker that a claim round is no longer held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeRow {
    pub why: FreeWhy,
    pub at_secs: u64,
}

/// Marker that a claim round belongs to a formed agreement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmedRow {
    pub at_secs: u64,
}

/// Links one `(agreement, commitment_id)` generation to its claim round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRow {
    pub eep_id: String,
    pub version: u32,
    pub round: u32,
}

/// Index entry for an open unconfirmed claim, deleted when confirmed or freed
/// so `obligation.drive` never scans `eeps`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenClaimRow {
    pub quote_expires_at_secs: u64,
}

/// The EEP fields a demand's or a version's view reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EepTerms {
    pub(crate) currency: String,
    pub(crate) face_value_minor: i64,
    pub(crate) issuer_did: String,
    pub(crate) holder_did: String,
}

/// One EEP version's own terms, or `None` when the envelope is not one.
pub(crate) fn eep_terms(envelope: &str) -> Option<EepTerms> {
    let env = Envelope::from_json(envelope).ok()?;
    let payload = serde_json::from_value::<EepPayload>(env.payload).ok()?;
    Some(EepTerms {
        currency: payload.currency,
        face_value_minor: payload.face_value_minor,
        issuer_did: payload.issuer_did,
        holder_did: payload.holder_did,
    })
}

#[must_use]
pub fn version_key(eep_id: &str, version: u32) -> String {
    format!("ver:{eep_id}:{version}")
}

#[must_use]
pub fn received_ack_key(record_id: &str) -> String {
    format!("ackin:{record_id}")
}

#[must_use]
pub fn restore_key(n: u32) -> String {
    format!("restore:{n}")
}

#[must_use]
pub fn held_key(eep_id: &str, version: u32) -> String {
    format!("held:{eep_id}:{version}")
}

#[must_use]
pub fn sent_key(idempotency_key: &str) -> String {
    format!("sent:{idempotency_key}")
}

#[must_use]
pub fn mailbox_of_key(issuer_did: &str) -> String {
    format!("mailbox_of:{issuer_did}")
}

#[must_use]
pub fn ack_key(record_id: &str) -> String {
    format!("ack:{record_id}")
}

#[must_use]
pub fn pending_ack_key(record_id: &str) -> String {
    format!("pendingack:{record_id}")
}

#[must_use]
pub fn demand_key(record_id: &str) -> String {
    format!("demand:{record_id}")
}

#[must_use]
pub fn issuer_demand_key(record_id: &str) -> String {
    format!("dmd:{record_id}")
}

#[must_use]
pub fn decline_key(demand_record_id: &str) -> String {
    format!("decline:{demand_record_id}")
}

#[must_use]
pub fn decline_rec_key(decline_record_id: &str) -> String {
    format!("declrec:{decline_record_id}")
}

#[must_use]
pub fn req_key(request_record_id: &str) -> String {
    format!("req:{request_record_id}")
}

#[must_use]
pub fn req_send_key(request_record_id: &str, chunk: usize) -> String {
    format!("reqsend:{request_record_id}:{chunk}")
}

#[must_use]
pub fn holder_split_key(request_record_id: &str) -> String {
    format!("split:{request_record_id}")
}

#[must_use]
pub fn holdings_req_key(request_record_id: &str) -> String {
    format!("holdreq:{request_record_id}")
}

#[must_use]
pub fn holding_send_key(request_record_id: &str, chunk: usize) -> String {
    format!("holdingsend:{request_record_id}:{chunk}")
}

#[must_use]
pub fn holder_holdings_key(request_record_id: &str) -> String {
    format!("holdings:{request_record_id}")
}

#[must_use]
pub fn fork_key(eep_id: &str, version: u32, other_record_id: &str) -> String {
    format!("fork:{eep_id}:{version}:{other_record_id}")
}

#[must_use]
pub fn out_key(idempotency_key: &str) -> String {
    format!("out:{idempotency_key}")
}

#[must_use]
pub fn pending_outbox_key(idempotency_key: &str) -> String {
    format!("pending:{idempotency_key}")
}

#[must_use]
pub fn poll_outbox_key(idempotency_key: &str) -> String {
    format!("poll:{idempotency_key}")
}

#[must_use]
pub fn gc_key(idempotency_key: &str) -> String {
    format!("gc:{idempotency_key}")
}

#[must_use]
pub fn pending_split_key(request_record_id: &str) -> String {
    format!("pendingsplit:{request_record_id}")
}

/// The `eeps` row that keeps a pending split, so a bundle carries it.
#[must_use]
pub fn pending_split_row_key(request_record_id: &str) -> String {
    format!("pendsplit:{request_record_id}")
}

#[must_use]
pub fn pending_decline_key(request_record_id: &str) -> String {
    format!("pendingdecline:{request_record_id}")
}

/// The `eeps` row that keeps a pending coded decline, so a bundle carries it.
#[must_use]
pub fn pending_decline_row_key(request_record_id: &str) -> String {
    format!("penddecl:{request_record_id}")
}

#[must_use]
pub fn claim_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("claim:{eep_id}:{version}:{round}")
}

#[must_use]
pub fn free_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("free:{eep_id}:{version}:{round}")
}

#[must_use]
pub fn confirmed_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("confirmed:{eep_id}:{version}:{round}")
}

#[must_use]
pub fn claim_link_key(agreement: &str, commitment_id: &str, generation: u32) -> String {
    format!("key:{agreement}:{commitment_id}:{generation}")
}

pub(crate) fn index(field: &str, ty: IndexType) -> IndexDefinition {
    IndexDefinition { field_name: field.to_string(), type_: ty }
}

async fn ensure<H: AppHost>(
    host: &H,
    name: &str,
    indexes: &[IndexDefinition],
) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema { name: name.to_string(), indexes: indexes.to_vec(), text_fields: vec![] },
    )
    .await
    .map_err(|e| e.to_string())
}

pub(crate) async fn ensure_eeps<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(
        host,
        EEPS,
        &[
            index("eep_id", IndexType::String),
            index("holder_did", IndexType::String),
            index("kind", IndexType::String),
        ],
    )
    .await
}

pub(crate) async fn ensure_held<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(
        host,
        HELD,
        &[
            index("eep_id", IndexType::String),
            index("issuer_did", IndexType::String),
            index("kind", IndexType::String),
        ],
    )
    .await
}

pub(crate) async fn ensure_settings<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(host, SETTINGS, &[]).await
}

pub(crate) async fn ensure_counters<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(host, COUNTERS, &[]).await
}

pub(crate) async fn ensure_open_claims<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(host, OPEN_CLAIMS, &[]).await
}

pub(crate) async fn ensure_outbox<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(host, OUTBOX, &[]).await
}

pub(crate) async fn ensure_eep_log<H: AppHost>(host: &H) -> Result<(), String> {
    ensure(
        host,
        EEP_LOG,
        &[
            index("recorded_at_secs", IndexType::Numeric),
            index("occurred_at_secs", IndexType::Numeric),
        ],
    )
    .await
}

pub(crate) async fn delete_row<H: AppHost>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<(), String> {
    AppDataLayer::delete(host, collection.to_string(), id.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// One row as its typed value, or `None` when it does not exist.
pub(crate) async fn get_row<H: AppHost, T: DeserializeOwned>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, String> {
    let row = AppDataLayer::get(host, collection.to_string(), id.to_string())
        .await
        .map_err(|e| e.to_string())?;
    let Some(row) = row else { return Ok(None) };
    serde_json::from_slice(&row.payload).map(Some).map_err(|e| e.to_string())
}

/// Writes rows all-or-nothing. `Ok(Some(id))` is the id of the row that
/// already exists, so the caller lost a race and stores nothing.
pub(crate) async fn create_rows<H: AppHost>(
    host: &H,
    collection: &str,
    rows: Vec<(String, Vec<u8>)>,
) -> Result<Option<String>, String> {
    let values = rows.into_iter().map(|(id, payload)| RecordWriteValue { id, payload }).collect();
    AppDataLayer::create(host, collection.to_string(), values).await.map_err(|e| e.to_string())
}

#[must_use]
pub fn counter_key(key: &str, bucket: u64) -> String {
    format!("count:{key}:{bucket}")
}

/// Overwrites one row.
pub(crate) async fn put_row<H: AppHost, T: Serialize>(
    host: &H,
    collection: &str,
    id: &str,
    row: &T,
) -> Result<(), String> {
    let payload = serde_json::to_vec(row).map_err(|e| e.to_string())?;
    AppDataLayer::put(
        host,
        collection.to_string(),
        RecordWriteValue { id: id.to_string(), payload },
    )
    .await
    .map_err(|e| e.to_string())
}

/// Serialises one row for [`create_rows`].
pub(crate) fn row_bytes<T: Serialize>(row: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(row).map_err(|e| e.to_string())
}
