// Records about deals for tests. Each one starts from the wire shape that the
// node's own tests keep, so a change of that shape shows up here.

import golden from "../../../tests/method_shapes/exchange_read_evidence.json";
import type {
  EepVersion,
  ReadEvidenceItem,
  ReadRecord,
  ReadAttached,
  ReadResponse,
  SettlementView,
} from "../reputation/types";

export const AUTHOR = "did:key:zQuoteAuthorPersonDid000001";
export const BUYER = "did:key:zCounterpartyPersonDid0000002";
export const AGREEMENT = "agreement-1";

/// 1 May 2026, then a day apart.
export const DAY = 1_777_593_600;
export const day = (n: number) => DAY + n * 86_400;

type Party = "author" | "buyer";

export interface CommitmentSpec {
  id: string;
  /// Who gives it: the quote author by default.
  giver?: Party;
  kind?: string;
  resource_kind?: string;
  state?: string;
  reason?: string;
}

export interface Signed {
  halves?: Array<{ c: string; role: "giver" | "receiver"; by?: Party; at?: number; type?: string }>;
  versions?: Array<{ c: string; cause: "issued" | "returned" | "reinstated"; by: Party }>;
  failures?: Array<{ c: string; by: Party; reason?: string; at?: number }>;
}

export interface RecordSpec extends Signed {
  commitments?: CommitmentSpec[];
  snapshot?: { seq: number; at: number } | null;
  not_received?: string[];
}

const did = (party: Party) => (party === "author" ? AUTHOR : BUYER);

/// A clone of the golden record view, with the parties and the content given.
function viewOf(spec: RecordSpec, prefix: string): ReadRecord {
  const record = structuredClone(golden.records[0].record) as unknown as ReadRecord;
  const view = record.view;
  view.deal.agreement = AGREEMENT;
  view.deal.quote_author_did = AUTHOR;
  view.deal.counterparty_did = BUYER;
  const commitments = spec.commitments ?? [{ id: "c1" }];
  view.commitments = commitments.map((c) => ({
    id: c.id,
    giver: (c.giver ?? "author") === "author" ? "quote-author" : "counterparty",
    resource_kind: c.resource_kind ?? "goods-or-service",
    kind: c.kind ?? "fulfilment",
    state: c.state,
    reason: c.reason,
  }));
  const receipts = (["author", "buyer"] as Party[]).map((party, at) => ({
    record_type: "agreement-receipt",
    record_id: `${prefix}receipt-${party}`,
    issuer: did(party),
    issued_at_secs: day(at),
  }));
  const settlement: SettlementView[] = [];
  view.records = [...receipts];
  for (const [at, half] of (spec.halves ?? []).entries()) {
    const commitment = view.commitments.find((c) => c.id === half.c);
    const giver = commitment?.giver === "quote-author" ? "author" : "buyer";
    const receiver = giver === "author" ? "buyer" : "author";
    const by = half.by ?? (half.role === "giver" ? giver : receiver);
    const id = `${prefix}half-${at}`;
    settlement.push({ record_id: id, issuer: did(by), commitment_id: half.c, role: half.role });
    view.records.push({
      record_type: half.type ?? "fulfilment-receipt",
      record_id: id,
      issuer: did(by),
      issued_at_secs: half.at ?? day(2),
    });
  }
  view.settlement = settlement;
  view.failures = (spec.failures ?? []).map((f, at) => ({
    record_id: `${prefix}failure-${at}`,
    issuer: did(f.by),
    commitment_id: f.c,
    reason: f.reason ?? "reservation-lost",
    issued_at_secs: f.at ?? day(3),
  }));
  // A record has the writer's report unless the test says it has none.
  const report = spec.snapshot === undefined ? { seq: 1, at: day(4) } : spec.snapshot;
  view.snapshot = report ? { seq: report.seq, issued_at_secs: report.at } : undefined;
  view.writer = view.snapshot ? "checked" : "no-snapshot";
  record.eep.versions = (spec.versions ?? []).map(
    (v, at): EepVersion => ({
      eep_id: `${prefix}eep-${at}`,
      version: 1,
      issuer_did: did(v.by),
      cause: { kind: v.cause, agreement: AGREEMENT, commitment_id: v.c },
    }),
  );
  record.not_received = spec.not_received ?? [];
  return record;
}

/// The checked view of a deal by itself, as a contact's answer holds it.
export const dealView = (spec: RecordSpec = {}) => viewOf(spec, "").view;

export interface ItemSpec extends RecordSpec {
  id?: string;
  publisher?: Party;
  changedAt?: number;
  response?: RecordSpec & { text?: string; lang?: string; forRecord?: string };
  withdrawal?: "settled-otherwise" | "forgiven" | "complaint-withdrawn";
}

/// A checked record that the buyer published about the quote author.
export function evidenceItem(spec: ItemSpec = {}): ReadEvidenceItem {
  const item = structuredClone(golden.records[0]) as unknown as ReadEvidenceItem;
  item.record_id = spec.id ?? "record-1";
  item.publisher_did = did(spec.publisher ?? "buyer");
  item.received_at_secs = day(5);
  item.first_received_at_secs = day(5);
  item.not_received_changed_at_secs = spec.changedAt;
  item.record = viewOf(spec, "");
  item.response = undefined;
  item.withdrawal = undefined;
  if (spec.response) {
    const response = structuredClone(golden.records[0].response) as unknown as ReadAttached<ReadResponse>;
    const content = viewOf({ ...spec, not_received: [], ...spec.response }, "response-");
    response.record_id = "response-1";
    response.received_at_secs = day(6);
    response.for_record_id = spec.response.forRecord ?? item.record_id;
    response.content = {
      text: { lang: spec.response.lang ?? "en", text: spec.response.text ?? "It was sent." },
      view: content.view,
      eep: content.eep,
    };
    item.response = response;
  }
  if (spec.withdrawal) {
    const withdrawal = structuredClone(golden.records[0].withdrawal) as unknown as ReadAttached<never>;
    withdrawal.record_id = "withdrawal-1";
    withdrawal.received_at_secs = day(7);
    withdrawal.for_record_id = item.record_id;
    item.withdrawal = { ...withdrawal, content: spec.withdrawal as never };
  }
  return item;
}

/// The same item as an exchange lists it with nothing checked.
export function uncheckedItem(spec: ItemSpec = {}): ReadEvidenceItem {
  const item = evidenceItem(spec);
  return {
    ...item,
    state: "not-checked",
    record: undefined,
    membership: undefined,
    response: undefined,
    withdrawal: undefined,
  };
}
