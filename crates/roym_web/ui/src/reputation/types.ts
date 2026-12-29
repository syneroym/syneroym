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

export interface SnapshotView {
  seq: number;
  issued_at_secs: number;
}

export interface PresentationView {
  deal: {
    agreement: string;
    quote_author_did: string;
    counterparty_did: string;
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

export interface CheckedEeps {
  versions: EepVersion[];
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

export interface ReadEvidenceOutput {
  records: ReadEvidenceItem[];
  totals: EvidenceTotals;
  next_cursor?: string;
}

export type OutcomeKind =
  | "evidence"
  | "response"
  | "withdrawal"
  | "opinion"
  | "opinion-response"
  | "opinion-withdrawal"
  | "final-proof";
export type OutcomeState = "not-queued" | "waiting" | "accepted" | "stopped";

export interface OutcomeStatus {
  kind: OutcomeKind;
  state: OutcomeState;
  record_id: string;
  code?: string | null;
  published_record_id?: string | null;
  already_withdrawn: boolean;
  updated_at_secs: number;
}

export interface OutcomeStatusOutput {
  home_exchange: string;
  other_did: string;
  records: OutcomeStatus[];
  may_list: string[];
  refused?: string;
}

export interface OutcomeWriteOutput {
  record_id: string;
  left_out: string[];
  state: OutcomeState;
}
