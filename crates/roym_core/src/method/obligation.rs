//! Wire and local types of the `obligation` service.
//!
//! The local methods are called by `transaction` and the Hub. The five wire
//! methods are called by another node's `obligation`, through the queue, so
//! their types must not use `deny_unknown_fields` at the top level: a later
//! version may add a field a stranger's node sends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod ledger;
pub mod transfer;
pub use ledger::{
    EepLogListInput, EepLogListOutput, EepLogRebuildOutput, LimitCheckInput, LimitCheckOutput,
    LimitItem, LimitListOutput, LimitReturnItem, LimitSetInput, OutstandingOutput,
    OutstandingTotal, StatementPartInput,
};
pub use transfer::{
    AskAgainInput, DoubleSpendProofInput, DoubleSpendProofOutput, EndorseInput, EndorseOutput,
    EndorsementView, ForDeal, LockWord, ReissueInput, TakeInput, TakeOutput, TransferAnswer,
    TransferCheckInput, TransferCheckOutput, TransferLockInput, TransferLockOutput, TransferSide,
    TransferStateInput, TransferStateOutput, TransferUnlockInput,
};

use crate::{
    backup::Bundle,
    deal::LocalText,
    eep::{
        EepPayload,
        evidence::EvidenceRow,
        requests::{IssuerGivenLine, NoAnswerLevel, PriceCheck},
    },
    verdict::RecordVerdict,
};

/// `obligation.issue`: sign version 1 for one `eep-issue` commitment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueInput {
    pub agreement: String,
    pub commitment_id: String,
    pub holder_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub expires_in_secs: u64,
    pub transferable: bool,
    #[serde(default)]
    pub home_exchange: Option<String>,
    /// The issuer's own `eep` card found in the conversation after a
    /// restore. When it verifies against the input, it is stored and
    /// nothing is signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_card: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueOutput {
    pub envelope: String,
}

/// `obligation.receive`: store a version from a card and acknowledge it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiveInput {
    pub envelope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiveOutput {
    pub verified: bool,
    /// `good` or `unknown`: the revocation status the verification gave.
    pub revocation: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fork: bool,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde skip_serializing_if predicate")]
fn is_false(value: &bool) -> bool {
    !*value
}

/// `obligation.can-issue`: may this node's person give an EEP in a currency?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanIssueInput {
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanIssueOutput {
    pub ok: bool,
}

/// Why a claim is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseWhy {
    DealEnded,
    CommitmentCancelled,
}

impl ReleaseWhy {
    /// The wire word for this release reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DealEnded => "deal-ended",
            Self::CommitmentCancelled => "commitment-cancelled",
        }
    }
}

/// `obligation.claim` and `obligation.claim-confirm`: lock a returned EEP
/// version for an agreement commitment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimInput {
    pub agreement: String,
    pub commitment_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub face_value_minor: i64,
    pub currency: String,
    pub holder_did: String,
    pub quote_expires_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimOutput {
    pub round: u32,
}

/// `obligation.claim-release`: release the active claim round for one
/// commitment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimReleaseInput {
    pub agreement: String,
    pub commitment_id: String,
    pub why: ReleaseWhy,
}

/// `obligation.held-check`: verify this node holds the returned version live
/// from the named issuer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldCheckInput {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_deal: Option<ForDeal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldCheckOutput {
    pub held: bool,
}

/// What a returned version becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnOutcome {
    Close,
    Reinstate,
}

/// `obligation.resolve-return`: sign version v+1 of a claimed return, or take
/// the issuer's own card from the conversation after a restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolveReturnInput {
    pub agreement: String,
    pub commitment_id: String,
    pub outcome: ReturnOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_card: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolveReturnOutput {
    pub envelope: String,
}

/// `intent.offered-currencies`: the currencies of this node's active
/// offerings, and how many there are. One call decides both refusal codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferedCurrenciesOutput {
    pub currencies: Vec<String>,
    pub active_offers: u32,
}

/// `eep.get`: one EEP this node issued or holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepGetInput {
    pub eep_id: String,
    /// The version wanted. Omitted means the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EepVersionView {
    pub version: u32,
    pub record_id: String,
    pub status: String,
    pub issued_at_secs: u64,
    pub expires_at_secs: u64,
    pub revocation: String,
    /// Why `revocation` is not `good`, when the latest check failed. Absent
    /// when the check passed or the version is only read from stored rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_reason: Option<String>,
    pub envelope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EepGetOutput {
    pub eep_id: String,
    /// `issuer` when this node signed it, `holder` when it only holds it.
    pub role: String,
    /// `live`, `expired` or `closed`.
    pub state: String,
    pub latest: EepVersionView,
    pub versions: Vec<EepVersionView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acknowledgement: Option<AcknowledgementView>,
    /// The mailbox state learned from the issuer: `none` shows the
    /// no-mailbox warning. Absent when no call has taught this node one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_mailbox: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fork: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcknowledgementView {
    /// `pending`, `deposited`, a final send state, or `received` on the
    /// issuer's side.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_mailbox: Option<String>,
    #[serde(default)]
    pub proofs: Vec<String>,
    /// The time the issuer stored the holder's acknowledgement. Absent on the
    /// holder's own view, where the send state is the fact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received_at_secs: Option<u64>,
}

/// `eep.list`: the wallet's two lists.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EepListOutput {
    #[serde(default)]
    pub issued: Vec<EepListItem>,
    #[serde(default)]
    pub held: Vec<EepListItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EepListItem {
    pub eep_id: String,
    pub role: String,
    pub version: u32,
    pub state: String,
    pub status: String,
    pub issuer_did: String,
    pub holder_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub expires_at_secs: u64,
    pub transferable: bool,
    /// The latest version's cause kind (`issued`, `returned`, `reinstated`,
    /// `split`, `split-part`).
    pub cause: String,
    pub record_id: String,
    /// The revocation status stored with the row. Opening the wallet reads
    /// no anchor, so this never costs a network lookup.
    pub revocation: String,
    /// The issuer's obligation address. A holdings request goes there, so a
    /// holder that lost some versions can still reach the issuer.
    #[serde(default)]
    pub issuer_address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_mailbox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acknowledgement: Option<AcknowledgementView>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fork: bool,
}

/// `eep.verify`: verify any EEP version with the revocation rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepVerifyInput {
    pub envelope: String,
}

pub type EepVerifyOutput = RecordVerdict<EepPayload>;

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// `obligation.drive`: one bounded pass of the outbox and the counters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DriveOutput {
    pub sent: u32,
    pub polled: u32,
    pub deleted: u32,
    #[serde(default)]
    pub cleaned: u32,
    /// Cleanup rules that failed in this pass. Any failure makes `again`
    /// false, so a failing row does not cause a rerun loop.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub cleanup_errors: u32,
    /// Transfer rows that failed to process in this pass.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub transfer_errors: u32,
    /// True when a per-run bound stopped the pass early.
    pub again: bool,
}

/// `obligation.acknowledge`: the holder's acknowledgements, with the
/// versions they are about so a restored issuer can catch up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcknowledgeInput {
    pub acknowledgements: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
}

/// `obligation.deliver`: records that answer a request this node sent, or
/// extend a chain it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliverInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    pub records: Vec<String>,
}

/// `obligation.demand`: a holder's demand and the latest version it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandInput {
    pub demand: String,
    pub version: String,
}

/// `obligation.split`: a holder's split request and the version it names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitInput {
    pub request: String,
    pub version: String,
}

/// `obligation.holdings`: a holder asks for the versions it should hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingsInput {
    pub request: String,
}

/// `split.request`: ask the EEP's issuer to split one live held version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRequestInput {
    pub eep_id: String,
    pub version: u32,
    pub parts: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRequestOutput {
    pub record_id: String,
}

/// `holdings.request`: ask an issuer for the latest live versions this node
/// holds from them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingsRequestInput {
    pub issuer_did: String,
    pub issuer_address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingsRequestOutput {
    pub record_id: String,
}

/// `eep.fork-proof`: check two EEP envelopes as proof that an issuer signed two
/// different versions at the same `(eep_id, version)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForkProofInput {
    pub a: String,
    pub b: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForkProofOutput {
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub a: String,
    pub b: String,
}

/// `demand.send`: ask an EEP's issuer to quote against an offering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandSendInput {
    pub eep_id: String,
    pub version: u32,
    pub intent_envelope: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    #[serde(default)]
    pub note: Option<LocalText>,
    pub conversation_address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandSendOutput {
    pub record_id: String,
    pub answer_by_secs: u64,
}

/// `demand.get`: read one demand the holder sent or the issuer received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandGetInput {
    pub record_id: String,
}

/// `demand.decline`: refuse a received demand as the issuer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandDeclineInput {
    pub record_id: String,
    #[serde(default)]
    pub reason: Option<LocalText>,
}

/// `demand.answered`: record a quote answer against a holder or issuer demand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandAnsweredInput {
    pub demand: String,
    pub quote_record_id: String,
    pub issuer_did: String,
    #[serde(default)]
    pub intent_id: Option<String>,
    pub currency: String,
    #[serde(default)]
    pub issuer_given: Vec<IssuerGivenLine>,
}

/// Proof facts the holder's wallet carries for an open or unanswered demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandEvidenceView {
    pub delivered_receipt: bool,
    pub call_failed: bool,
    pub stored_proof: bool,
    pub direct_delivered: bool,
    pub never_through: bool,
}

/// An answer filed against a holder's demand: a quote or a signed decline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandAnswerView {
    pub kind: String,
    pub record_id: String,
    pub at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<LocalText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_reason: Option<String>,
}

/// One row of the holder's "My requests" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolderDemandItem {
    pub record_id: String,
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub offering_title: String,
    pub state: String,
    pub answer_by_secs: u64,
    pub evidence: DemandEvidenceView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<NoAnswerLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_mailbox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<DemandAnswerView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_check: Option<PriceCheck>,
}

/// One row of the issuer's "Requests to answer" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuerDemandItem {
    pub record_id: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    pub intent_id: String,
    pub offering_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub conversation_address: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub state: String,
    pub answer_by_secs: u64,
    pub received_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<LocalText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decline_send_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_record_id: Option<String>,
}

/// `demand.list`: the holder's sent requests and the issuer's received
/// requests.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DemandListOutput {
    #[serde(default)]
    pub sent: Vec<HolderDemandItem>,
    #[serde(default)]
    pub received: Vec<IssuerDemandItem>,
}

/// The deal and the commitment that first issued an EEP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedIn {
    pub agreement: String,
    pub commitment_id: String,
}

/// Full view of one demand, in either holder or issuer role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandGetOutput {
    pub record_id: String,
    pub role: String,
    pub eep_id: String,
    pub version: u32,
    pub state: String,
    pub answer_by_secs: u64,
    pub issuer_did: String,
    pub holder_did: String,
    pub intent_id: String,
    pub offering_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<LocalText>,
    pub conversation_address: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub demand_envelope: String,
    pub version_envelope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent_envelope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_state: Option<String>,
    #[serde(default)]
    pub proofs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<DemandEvidenceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<NoAnswerLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_mailbox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<DemandAnswerView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_check: Option<PriceCheck>,
    /// Absent when this node does not hold the first version of the EEP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_in: Option<IssuedIn>,
    /// The home exchange of the version this node holds. None only when the
    /// node holds no such version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_home: Option<VersionHome>,
}

/// The home exchange carried by one EEP version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionHome {
    pub home_exchange: Option<String>,
}

/// `evidence.verify`: check one kept deposit proof against the record it
/// carried and the request it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceVerifyInput {
    pub row: EvidenceRow,
    pub record: String,
    pub proof: String,
    pub binding: String,
}

/// What a checked deposit proof shows a third party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceVerifyOutput {
    pub stored_at_secs: u64,
    pub mailbox: String,
    /// `good` or `unknown`.
    pub sender_key: String,
    /// `good`, `unknown` or `saved-by-countersign`.
    pub record_revocation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_delivered_at_secs: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WireOk {}

/// `obligation.import` answers how many rows each section restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObligationImportOutput {
    pub imported: BTreeMap<String, usize>,
}

/// `obligation.export` returns the signed bundle.
pub type ExportOutput = Bundle;

/// The state word a stored row carries, as the Hub sees it.
#[must_use]
pub fn state_word(status: &str, expires_at_secs: u64, now_secs: u64) -> &'static str {
    issuer_state_word(status, false, expires_at_secs, now_secs)
}

/// The state word an issued EEP carries: `closed`, then `claimed` (when an
/// open claim round holds the latest version), then `expired`, then `live`.
/// The wallet view also uses `passing` while an open transfer round holds it.
#[must_use]
pub fn issuer_state_word(
    status: &str,
    claimed: bool,
    expires_at_secs: u64,
    now_secs: u64,
) -> &'static str {
    if status == "closed" {
        "closed"
    } else if claimed {
        "claimed"
    } else if now_secs >= expires_at_secs {
        "expired"
    } else {
        "live"
    }
}
