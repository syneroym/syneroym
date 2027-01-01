// The answers of the node's methods for records about deals, mirrored from
// `roym_core::method::exchange::reputation`. Only the fields the Hub reads are
// declared; the Rust types are the source of truth.

import type { MembershipLabel } from "../exchanges/membership";

export type CheckState = "checked" | "failed" | "not-checked";
export type DealRole = "quote-author" | "counterparty";
export type WithdrawalLabel = "settled-otherwise" | "forgiven" | "complaint-withdrawn";

export interface LocalText {
  lang: string;
  text: string;
}

export interface EvidenceTotals {
  records: number;
  withdrawn: number;
  with_not_received: number;
}

export interface CommitmentOutcome {
  id: string;
  giver: DealRole;
  resource_kind: string;
  kind: string;
  state?: string;
  reason?: string;
}

export interface SettlementView {
  record_id: string;
  issuer: string;
  commitment_id: string;
  role: "giver" | "receiver";
}

export interface FailureView {
  record_id: string;
  issuer: string;
  commitment_id: string;
  reason: string;
  issued_at_secs: number;
}

export interface RecordCheck {
  record_type: string;
  record_id: string;
  issuer: string;
  issued_at_secs: number;
}

export type FormedAs = "quote" | "as-listed-instant" | "as-listed-confirmed";

export interface SnapshotView {
  seq: number;
  issued_at_secs: number;
}

export interface PresentationView {
  deal: {
    agreement: string;
    quote_author_did: string;
    counterparty_did: string;
    /// From the writer's progress report, so absent with no report.
    formed_as?: FormedAs;
  };
  records: RecordCheck[];
  commitments: CommitmentOutcome[];
  settlement: SettlementView[];
  snapshot?: SnapshotView;
  failures: FailureView[];
  writer: "checked" | "not-checked" | "no-snapshot";
}

export type Cause =
  | { kind: "issued" | "returned" | "reinstated"; agreement: string; commitment_id: string }
  | { kind: "split-part" | "split" };

export interface EepVersion {
  eep_id: string;
  version: number;
  issuer_did: string;
  cause: Cause;
}

/// The holder's demand to an issuer to keep a promise.
export interface CheckedDemand {
  record_id: string;
  payload: { answer_by_secs: number };
}

export interface CheckedDecline {
  payload: {
    /// The `record_id` of the demand.
    answers: string;
  };
}

export interface CheckedEeps {
  versions: EepVersion[];
  demands?: CheckedDemand[];
  declines?: CheckedDecline[];
}

export interface ReadRecord {
  view: PresentationView;
  eep: CheckedEeps;
  not_received: string[];
}

export interface ReadResponse {
  text: LocalText;
  view: PresentationView;
  eep: CheckedEeps;
}

export interface ReadAttached<T> {
  record_id: string;
  received_at_secs: number;
  for_record_id: string;
  removed_at_secs?: number;
  state: CheckState;
  code?: string;
  content?: T;
}

export interface ReadEvidenceItem {
  record_id: string;
  publisher_did: string;
  received_at_secs: number;
  first_received_at_secs: number;
  not_received_changed_at_secs?: number;
  removed_at_secs?: number;
  state: CheckState;
  code?: string;
  membership?: MembershipLabel;
  record?: ReadRecord;
  response?: ReadAttached<ReadResponse>;
  withdrawal?: ReadAttached<WithdrawalLabel>;
}

export interface OpinionTotals {
  opinions: number;
  withdrawn: number;
  rated_0: number;
  rated_1: number;
  rated_2: number;
  unrated: number;
}

export type WritingLabel =
  | { kind: "before-work-ended" }
  | { kind: "after-work-ended"; days: number };

export interface ReadOpinion {
  rating?: number | null;
  text: LocalText;
  view: PresentationView;
}

/// The version that stood when both parties could first read the opinion.
export interface ReadEarlierOpinion {
  record_id: string;
  received_at_secs: number;
  state: CheckState;
  code?: string;
  content?: ReadOpinion;
}

export interface ReadOpinionItem {
  record_id: string;
  author_did: string;
  received_at_secs: number;
  first_received_at_secs: number;
  removed_at_secs?: number;
  state: CheckState;
  code?: string;
  membership?: MembershipLabel;
  label?: WritingLabel;
  opinion?: ReadOpinion;
  first?: ReadEarlierOpinion;
  response?: ReadAttached<{ text: LocalText }>;
  withdrawal?: ReadAttached<WithdrawalLabel>;
}

export interface ReadEvidenceOutput {
  records: ReadEvidenceItem[];
  totals: EvidenceTotals;
  next_cursor?: string;
  opinions?: ReadOpinionItem[];
  opinion_totals?: OpinionTotals;
  next_opinions_cursor?: string;
  /// What the friends of the exchange gave, when they were asked.
  parts?: ReadEvidencePart[];
}

/// What one friend of an exchange gave, checked against that friend. The
/// totals are its own count, and are absent when it did not answer.
export interface ReadEvidencePart {
  source: string;
  /// How the question to the friend ended.
  outcome: string;
  records?: ReadEvidenceItem[];
  totals?: EvidenceTotals;
  opinions?: ReadOpinionItem[];
  opinion_totals?: OpinionTotals;
  /// Something was left out to keep the part small.
  truncated?: boolean;
}

export type OpinionState = "unknown" | "sealed" | "revealed" | "published";

/// Where the opinions of one deal stand, without any of their text.
export interface OpinionStanding {
  state: OpinionState;
  other_wrote?: boolean;
  other_withdrew_sealed?: boolean;
  other_removed_sealed?: boolean;
  window_ends_at_secs?: number;
  window_set_by?: "final-proof" | "cap";
  reveal_at_secs?: number;
  publish_at_secs?: number;
  publish_may_move_earlier?: boolean;
}

export interface ReadOpinionStateOutput extends OpinionStanding {
  mine?: ReadOpinionItem;
  theirs?: ReadOpinionItem;
}

export interface DealWatch {
  agreement: string;
  home_exchange: string;
  standing?: OpinionStanding;
}

export type OutcomeKind =
  | "evidence"
  | "response"
  | "withdrawal"
  | "opinion"
  | "opinion-response"
  | "opinion-withdrawal"
  | "final-proof";
/// `kept` is an opinion about a deal with no home exchange, which only this node has.
export type OutcomeState = "not-queued" | "waiting" | "accepted" | "stopped" | "kept";

export interface OutcomeStatus {
  kind: OutcomeKind;
  state: OutcomeState;
  record_id: string;
  code?: string | null;
  published_record_id?: string | null;
  already_withdrawn: boolean;
  updated_at_secs: number;
}

/// The words that this person wrote in an opinion.
export interface OpinionWords {
  rating?: number | null;
  text: LocalText;
  step?: string;
}

export interface OpinionPart {
  words?: OpinionWords;
  /// Until when a first opinion is taken when the other party wrote nothing.
  first_write_until_secs?: number;
  refused?: string;
}

export interface OutcomeStatusOutput {
  /// Absent for a deal with no home exchange.
  home_exchange?: string;
  other_did: string;
  records: OutcomeStatus[];
  may_list: string[];
  refused?: string;
  opinion: OpinionPart;
}

export interface OutcomeWriteOutput {
  record_id: string;
  left_out: string[];
  state: OutcomeState;
}
