// What one record about a deal says, in words. Every line says who signed what:
// a party's own signature, or the writer's report of how the deal stood. This
// only builds the lines. It draws nothing and calls nothing.

import {
  COMMITMENT_REASON_WORDS,
  COMMITMENT_STATE_WORDS,
} from "../cards/templates/agreement_progress";
import { labelWords } from "../exchanges/membership";
import { formatUtcDate } from "../i18n/format";
import { codeWord, messageId, t } from "../i18n/i18n";
import type {
  CheckedEeps,
  CommitmentOutcome,
  PresentationView,
  ReadEvidenceItem,
  ReadRecord,
  ReadResponse,
} from "./types";

export interface Line {
  kind: string;
  text: string;
}

export interface CommitmentWords {
  id: string;
  heading: string;
  lines: Line[];
}

export interface RecordWords {
  /// Lines about the record as a whole.
  about: Line[];
  commitments: CommitmentWords[];
  /// Lines about the other party's answer.
  answer: Line[];
}

export const WITHDRAWAL_WORDS = new Map<string, string>([
  ["settled-otherwise", messageId("record-label-settled-otherwise")],
  ["forgiven", messageId("record-label-forgiven")],
  ["complaint-withdrawn", messageId("record-label-complaint-withdrawn")],
]);

type Side = "giver" | "receiver";
type Tag = "giver-half" | "receiver-half" | "issued" | "returned" | "reinstated" | "failure";

/// The order in which the signed things of one commitment are listed.
const TAG_ORDER: Tag[] = [
  "giver-half",
  "receiver-half",
  "issued",
  "returned",
  "reinstated",
  "failure",
];

interface Signed {
  side: Side;
  tag: Tag;
  line: Line;
}

interface Part {
  view: PresentationView;
  eep: CheckedEeps;
}

const HALVES: Tag[] = ["giver-half", "receiver-half"];

/// For each state of the writer's report: the signed thing that shows it, and
/// the signed things that do not fit it. A giver's "done" under `fulfilled`
/// fits, because it came first, but does not show it.
const SUPPORT = new Map<string, { support: Tag; mismatch: Tag[] }>([
  ["claimed", { support: "giver-half", mismatch: ["receiver-half", "failure"] }],
  ["fulfilled", { support: "receiver-half", mismatch: ["failure"] }],
  ["acknowledged", { support: "receiver-half", mismatch: ["failure"] }],
  ["issued", { support: "issued", mismatch: [...HALVES, "failure"] }],
  ["closed", { support: "returned", mismatch: [...HALVES, "failure", "reinstated"] }],
  ["reinstated", { support: "reinstated", mismatch: [...HALVES, "failure", "returned"] }],
  ["failed", { support: "failure", mismatch: [...HALVES, "issued", "returned", "reinstated"] }],
]);

/// Whether the deal had not reached a state that shows work was due.
const NOT_DUE = new Set<string | undefined>([undefined, "promised", "payment-requested"]);

function dateOf(view: PresentationView, recordId: string): string {
  const found = view.records.find((r) => r.record_id === recordId);
  return found ? formatUtcDate(found.issued_at_secs) : t("date-invalid");
}

export function giverOf(view: PresentationView, c: CommitmentOutcome): string {
  return partyDid(view, c, "giver");
}

function partyDid(view: PresentationView, c: CommitmentOutcome, side: Side): string {
  const authorGives = c.giver === "quote-author";
  const author = (side === "giver") === authorGives;
  return author ? view.deal.quote_author_did : view.deal.counterparty_did;
}

/// The two parties' signed confirmations. A payment request asks for money. It
/// does not say that the thing came, so it is none.
function halvesOf(part: Part, c: CommitmentOutcome): Array<[string, Signed]> {
  const { view } = part;
  return view.settlement
    .filter((s) => s.commitment_id === c.id && s.issuer === partyDid(view, c, s.role))
    .filter(
      (s) =>
        !view.records.some(
          (r) => r.record_id === s.record_id && r.record_type === "payment-request",
        ),
    )
    .map((s): [string, Signed] => {
      const date = dateOf(view, s.record_id);
      const text =
        s.role === "giver"
          ? t("record-giver-done", { date })
          : t("record-receiver-confirmed", { date });
      const tag: Tag = s.role === "giver" ? "giver-half" : "receiver-half";
      return [s.record_id, { side: s.role, tag, line: { kind: s.role, text } }];
    });
}

/// The promises of the deal's commitment that the right party signed. The issuer
/// signs every version, and for a promise that comes back the issuer receives.
function versionsOf(part: Part, c: CommitmentOutcome): Array<[string, Signed]> {
  const { view, eep } = part;
  const found: Array<[string, Signed]> = [];
  for (const v of eep.versions) {
    const cause = v.cause;
    if (!("agreement" in cause)) continue;
    if (cause.agreement !== view.deal.agreement || cause.commitment_id !== c.id) continue;
    const side: Side = cause.kind === "issued" ? "giver" : "receiver";
    if (v.issuer_did !== partyDid(view, c, side)) continue;
    const text =
      cause.kind === "issued"
        ? t("record-version-issued")
        : cause.kind === "returned"
          ? t("record-version-returned")
          : t("record-version-reinstated");
    found.push([`${v.eep_id}/${v.version}`, { side, tag: cause.kind, line: { kind: side, text } }]);
  }
  return found;
}

function failuresOf(part: Part, c: CommitmentOutcome): Array<[string, Signed]> {
  const { view } = part;
  return view.failures
    .filter((f) => f.commitment_id === c.id)
    .map((f): [string, Signed] => {
      const side: Side = f.issuer === partyDid(view, c, "giver") ? "giver" : "receiver";
      const text = t("record-failed", {
        side,
        reason: codeWord(COMMITMENT_REASON_WORDS, f.reason),
        date: formatUtcDate(f.issued_at_secs),
      });
      return [f.record_id, { side, tag: "failure", line: { kind: "failure", text } }];
    });
}

/// Everything signed about one commitment, each record used once.
function signedThings(parts: Part[], c: CommitmentOutcome): Signed[] {
  const byId = new Map<string, Signed>();
  for (const part of parts) {
    for (const [id, signed] of [...halvesOf(part, c), ...versionsOf(part, c), ...failuresOf(part, c)]) {
      if (!byId.has(id)) byId.set(id, signed);
    }
  }
  return [...byId.values()].sort((a, b) => TAG_ORDER.indexOf(a.tag) - TAG_ORDER.indexOf(b.tag));
}

function supported(state: string, signed: Signed[]): boolean {
  const rule = SUPPORT.get(state);
  if (!rule) return false;
  const tags = new Set(signed.map((s) => s.tag));
  return tags.has(rule.support) && !rule.mismatch.some((tag) => tags.has(tag));
}

function reportLine(view: PresentationView, id: string): { state: string; line: Line } | undefined {
  const snapshot = view.snapshot;
  const c = view.commitments.find((item) => item.id === id);
  if (!snapshot || !c?.state) return undefined;
  const reason =
    (c.state === "failed" || c.state === "cancelled") && c.reason
      ? ` (${codeWord(COMMITMENT_REASON_WORDS, c.reason)})`
      : "";
  const text = t("record-report", {
    state: `${codeWord(COMMITMENT_STATE_WORDS, c.state)}${reason}`,
    date: formatUtcDate(snapshot.issued_at_secs),
  });
  return { state: c.state, line: { kind: "report", text } };
}

/// The response's report is newer than the record's, or the record has none.
function newerAnswerView(record: ReadRecord, answer: PresentationView | undefined) {
  const theirs = answer?.snapshot;
  if (!theirs) return undefined;
  const ours = record.view.snapshot;
  return !ours || theirs.seq > ours.seq ? answer : undefined;
}

/// The writer's reports of one commitment. With two of them both are shown; one
/// alone is left out when a signed thing already shows its state.
function reportLines(
  record: ReadRecord,
  answer: PresentationView | undefined,
  id: string,
  signed: Signed[],
): Line[] {
  const newer = newerAnswerView(record, answer);
  const reports = [reportLine(record.view, id), newer && reportLine(newer, id)].filter(
    (r) => r !== undefined,
  );
  if (reports.length === 1 && supported(reports[0].state, signed)) return [];
  return reports.map((r) => r.line);
}

/// When the deal was made: the signing time of the later receipt half.
export function formedOn(view: PresentationView): number | undefined {
  const times = view.records
    .filter((r) => r.record_type === "agreement-receipt")
    .map((r) => r.issued_at_secs);
  return times.length > 0 ? Math.max(...times) : undefined;
}

/// The states from which a commitment does not move on.
const FINAL_STATES = new Set([
  "fulfilled",
  "acknowledged",
  "issued",
  "closed",
  "reinstated",
  "reissued",
  "refused",
  "ended-unconfirmed",
  "failed",
  "cancelled",
]);

/// A deal that ended this soon after it was made is a weak sign of real work.
const FINAL_SOON_SECS = 10 * 60;

/// Whether the writer's own report says that every part had ended soon after
/// the deal was made. A report can be signed long after the parts ended, so a
/// deal with no such line may still have ended soon.
function finalSoon(view: PresentationView): boolean {
  const formed = formedOn(view);
  const snapshot = view.snapshot;
  if (view.writer !== "checked" || formed === undefined || !snapshot) return false;
  const ended = view.commitments.every((c) => c.state !== undefined && FINAL_STATES.has(c.state));
  return ended && snapshot.issued_at_secs - formed < FINAL_SOON_SECS;
}

/// What every card of a deal says about the deal as a whole. `later` is a
/// second view of the same deal, such as the one of an answer.
export function dealLines(view: PresentationView, later?: PresentationView): Line[] {
  const how = view.deal.formed_as ?? later?.deal.formed_as ?? "unknown";
  const lines: Line[] = [{ kind: "formed", text: t("record-formed", { how }) }];
  if (finalSoon(view) || (later !== undefined && finalSoon(later))) {
    lines.push({ kind: "final-soon", text: t("record-final-soon") });
  }
  return lines;
}

/// A demand whose time had passed when the exchange got the record, with no
/// decline to be seen. It says nothing about what the issuer did.
function demandLines(item: ReadEvidenceItem, record: ReadRecord): Line[] {
  const response = item.response;
  const confirmed = response?.state === "checked" && response.removed_at_secs === undefined;
  const declines = [
    ...(record.eep.declines ?? []),
    ...((confirmed ? response.content?.eep.declines : undefined) ?? []),
  ];
  const open = (record.eep.demands ?? []).some(
    (demand) =>
      demand.payload.answer_by_secs < item.received_at_secs &&
      !declines.some((decline) => decline.payload.answers === demand.record_id),
  );
  if (!open) return [];
  const words =
    response && !confirmed ? t("record-demand-answer-unchecked") : t("record-demand-open");
  return [{ kind: "demand", text: words }];
}

/// The lines of a commitment that the publisher says it did not receive: both
/// sides stand beside each other, and nothing is decided.
function disputedLines(
  record: ReadRecord,
  signed: Signed[],
  reports: Line[],
  c: CommitmentOutcome,
): Line[] {
  const of = (side: Side) => signed.filter((s) => s.side === side).map((s) => s.line);
  const lines: Line[] = [
    { kind: "disputed", text: t("record-disputed") },
    ...of("giver"),
    ...reports,
    { kind: "not-received", text: t("record-not-received") },
    ...of("receiver"),
  ];
  const claimed = signed.some((s) => s.tag === "giver-half");
  const formed = formedOn(record.view);
  if (!claimed && NOT_DUE.has(c.state) && formed !== undefined) {
    const text = t("record-may-not-be-due", { date: formatUtcDate(formed) });
    lines.push({ kind: "may-not-be-due", text });
  }
  return lines;
}

export function kindWords(c: { kind: string; resource_kind: string }): string {
  if (c.kind === "eep-issue") return t("record-kind-eep-issue");
  if (c.kind === "eep-return") return t("deal-kind-eep-back");
  if (c.kind === "eep-transfer") return t("record-kind-eep-transfer");
  if (c.resource_kind === "currency") return t("deal-kind-money");
  if (c.resource_kind === "service-in-slot") return t("deal-kind-service");
  return t("statement-kind-goods-or-service");
}

/// A published record hides the descriptions, so a commitment is named by its
/// number, what kind of thing it is and who gives it.
function heading(view: PresentationView, c: CommitmentOutcome, at: number, publisher: string) {
  const who = partyDid(view, c, "giver") === publisher ? "publisher" : "other";
  return t("record-heading", { n: String(at + 1), kind: kindWords(c), who });
}

function commitmentLines(
  record: ReadRecord,
  answer: ReadResponse | undefined,
  c: CommitmentOutcome,
): Line[] {
  const parts: Part[] = answer ? [record, answer] : [record];
  const signed = signedThings(parts, c);
  const reports = reportLines(record, answer?.view, c.id, signed);
  const lines = record.not_received.includes(c.id)
    ? disputedLines(record, signed, reports, c)
    : [...signed.map((s) => s.line), ...reports];
  return lines.length > 0 ? lines : [{ kind: "nobody", text: t("record-nobody-signed") }];
}

function commitmentWords(item: ReadEvidenceItem, record: ReadRecord): CommitmentWords[] {
  const answer = item.response?.state === "checked" ? item.response.content : undefined;
  return record.view.commitments.map((c, at) => ({
    id: c.id,
    heading: heading(record.view, c, at, item.publisher_did),
    lines: commitmentLines(record, answer, c),
  }));
}

/// The commitments of a view that came with no other record, such as the deal
/// that a contact shows. `heading` words each one.
export function viewCommitments(
  view: PresentationView,
  heading: (c: CommitmentOutcome, at: number) => string,
): CommitmentWords[] {
  const record: ReadRecord = { view, eep: { versions: [] }, not_received: [] };
  return view.commitments.map((c, at) => ({
    id: c.id,
    heading: heading(c, at),
    lines: commitmentLines(record, undefined, c),
  }));
}

type What = "record" | "answer" | "withdrawal";

function removedLine(what: What, atSecs: number): Line {
  const text = t("record-removed", { what, date: formatUtcDate(atSecs) });
  return { kind: "removed", text };
}

function failedLine(what: What, code: string | undefined): Line {
  return { kind: "failed", text: t("record-failed-check", { what, code: code ?? "" }) };
}

/// A part that the owner of the exchange removed, or that did not pass the
/// check, and nothing else.
function attachedLine(
  what: What,
  part: { removed_at_secs?: number; state: string; code?: string },
): Line | undefined {
  if (part.removed_at_secs !== undefined) return removedLine(what, part.removed_at_secs);
  return part.state === "failed" ? failedLine(what, part.code) : undefined;
}

function answerLines(item: ReadEvidenceItem, source: string): Line[] {
  const response = item.response;
  if (!response) return [{ kind: "no-answer", text: t("record-no-answer") }];
  const bad = attachedLine("answer", response);
  if (bad) return [bad];
  const out: Line[] = [];
  // A friend's part can name an answer and leave its text out.
  if (response.state === "not-checked") {
    out.push({ kind: "answer-unread", text: t("record-answer-unread", { name: source }) });
  }
  if (response.for_record_id !== item.record_id) {
    out.push({ kind: "earlier-version", text: t("record-answer-earlier") });
  }
  return out;
}

function withdrawalLines(item: ReadEvidenceItem): Line[] {
  const withdrawal = item.withdrawal;
  if (!withdrawal) return [];
  const bad = attachedLine("withdrawal", withdrawal);
  if (bad) return [bad];
  if (withdrawal.state !== "checked" || !withdrawal.content) return [];
  const text = t("record-withdrawn", {
    label: codeWord(WITHDRAWAL_WORDS, withdrawal.content),
    date: formatUtcDate(withdrawal.received_at_secs),
  });
  return [{ kind: "withdrawn", text }];
}

function aboutLines(item: ReadEvidenceItem, record: ReadRecord, source: string, now?: number) {
  const lines: Line[] = [{ kind: "membership", text: labelWords(item.membership, source, now) }];
  const answer = item.response?.state === "checked" ? item.response.content?.view : undefined;
  lines.push(...dealLines(record.view, answer), ...demandLines(item, record));
  if (record.view.writer === "no-snapshot" && !newerAnswerView(record, answer)) {
    lines.push({ kind: "no-report", text: t("record-no-report") });
  }
  if (item.not_received_changed_at_secs !== undefined) {
    const date = formatUtcDate(item.not_received_changed_at_secs);
    lines.push({ kind: "changed", text: t("record-list-changed", { date }) });
  }
  lines.push(...withdrawalLines(item));
  return lines;
}

/// A record that this node did not check, or cannot show.
function unshownWords(item: ReadEvidenceItem): RecordWords {
  const bare = (about: Line[]) => ({ about, commitments: [], answer: [] });
  // The owner's removal comes first: such a record is not checked either.
  if (item.removed_at_secs !== undefined) {
    const answered = item.response?.removed_at_secs;
    const taken = item.withdrawal?.removed_at_secs;
    return bare([
      removedLine("record", item.removed_at_secs),
      ...(answered === undefined ? [] : [removedLine("answer", answered)]),
      ...(taken === undefined ? [] : [removedLine("withdrawal", taken)]),
    ]);
  }
  if (item.state === "failed") return bare([failedLine("record", item.code)]);
  return bare([{ kind: "not-checked", text: t("record-not-checked") }]);
}

/// The words for one record. `source` is the name of the exchange it was read
/// from, for the membership line.
export function recordWords(item: ReadEvidenceItem, source: string, now?: number): RecordWords {
  const record = item.record;
  if (item.removed_at_secs !== undefined || item.state !== "checked" || !record) {
    return unshownWords(item);
  }
  return {
    about: aboutLines(item, record, source, now),
    commitments: commitmentWords(item, record),
    answer: answerLines(item, source),
  };
}
