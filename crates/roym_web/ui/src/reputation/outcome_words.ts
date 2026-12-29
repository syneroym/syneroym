// The words for where this node's own records of a deal stand. A send and a
// refused write have their own words, because the same `signing-` code means in
// a send that the exchange cannot sign, and in a write that this node cannot.

import { errText } from "../dom";
import { lookupText, messageId, t } from "../i18n/i18n";
import { RpcError, refusalCode } from "../rpc";
import type { OutcomeKind, OutcomeStatus } from "./types";

const SEND_CODES = new Map<string, string>([
  ["receipt-pending", messageId("outcome-send-receipt-pending")],
  ["rate-limited", messageId("outcome-send-busy")],
  ["retry-later", messageId("outcome-send-busy")],
  ["exchange-unreachable", messageId("outcome-send-unreachable")],
  ["no-receipt-signer", messageId("outcome-send-cannot-sign")],
  ["receipt-not-signed", messageId("outcome-send-cannot-sign")],
  ["signing-not-enrolled", messageId("outcome-send-cannot-sign")],
  ["signing-certificate-expired", messageId("outcome-send-cannot-sign")],
  ["signing-certificate-stale", messageId("outcome-send-cannot-sign")],
  ["no-exchange", messageId("outcome-send-no-exchange")],
  ["receipt-not-valid", messageId("outcome-send-receipt-not-valid")],
  ["send-lost", messageId("outcome-send-lost")],
  ["not-latest", messageId("outcome-send-other-version")],
  ["superseded", messageId("outcome-send-other-version")],
  ["older-record", messageId("outcome-send-older")],
  ["withdrawn", messageId("outcome-send-withdrawn")],
  ["store-full", messageId("outcome-send-store-full")],
  ["members-only", messageId("outcome-send-members-only")],
  ["no-publication-here", messageId("outcome-send-no-publication")],
  ["signer-removed", messageId("outcome-send-signer-removed")],
  ["already-removed", messageId("outcome-send-already-removed")],
  ["no-such-record", messageId("outcome-send-no-such-record")],
]);

const WRITE_CODES = new Map<string, string>([
  ["outcome-in-progress", messageId("outcome-refused-in-progress")],
  ["outcome-too-large", messageId("outcome-refused-too-large")],
  ["too-many-records", messageId("outcome-refused-too-large")],
  ["snapshot-missing", messageId("outcome-refused-snapshot")],
  ["not-received-invalid", messageId("outcome-refused-not-received")],
  ["signing-not-enrolled", messageId("outcome-refused-signing")],
  ["signing-certificate-expired", messageId("outcome-refused-signing")],
  ["signing-certificate-stale", messageId("outcome-refused-signing")],
  ["signing-no-owner", messageId("outcome-refused-signing")],
]);

export function sendWords(code: string): string {
  return lookupText(SEND_CODES, code) ?? t("outcome-send-other", { code });
}

export function writeWords(code: string): string {
  return lookupText(WRITE_CODES, code) ?? t("outcome-refused-other", { code });
}

/// What to show when a write failed: the node's own refusal in its words, any
/// other failure as every screen words it.
export function writeErrorWords(err: unknown): string {
  const code = err instanceof RpcError ? refusalCode(err) : undefined;
  return code === undefined ? errText(err) : writeWords(code);
}

/// The words for a failed read of another exchange.
export function readErrorWords(err: unknown): string {
  if (err instanceof RpcError) {
    const code = refusalCode(err);
    if (err.message === "rate-limited" || code === "rate-limited") return t("record-read-busy");
    if (code === "source-unreachable") return t("outcome-send-unreachable");
  }
  return errText(err);
}

export function isOpen(row: OutcomeStatus | undefined): boolean {
  return row?.state === "waiting" || row?.state === "not-queued";
}

/// The codes under which the record can be at the exchange although this node
/// has no receipt for it.
const MAYBE_PUBLISHED = new Set(["receipt-pending", "receipt-not-valid"]);

/// The exchange gives these only to a record that it does not hold, so an
/// earlier version of it is still the public one.
const EARLIER_STANDS = new Set([
  "not-latest",
  "superseded",
  "older-record",
  "withdrawn",
  "members-only",
  "no-publication-here",
]);

/// After these the exchange does not show an earlier version either.
const EARLIER_GONE = new Set(["signer-removed", "already-removed", "no-such-record"]);

/// Whether a record that was replaced is still public, for a row whose newest
/// version the exchange is not known to hold.
export function earlierVersionWords(row: OutcomeStatus): string | undefined {
  const published = row.published_record_id;
  if (!published || published === row.record_id || row.state === "accepted") return undefined;
  const code = row.code ?? "";
  if (MAYBE_PUBLISHED.has(code) && row.state !== "not-queued") return undefined;
  if (row.state === "stopped") {
    if (EARLIER_GONE.has(code)) return undefined;
    if (EARLIER_STANDS.has(code)) return t("outcome-earlier-still");
  }
  return t("outcome-earlier-maybe");
}

function acceptedWords(kind: OutcomeKind): string {
  if (kind === "response" || kind === "opinion-response") return t("outcome-answer-published");
  if (kind === "withdrawal" || kind === "opinion-withdrawal") return t("outcome-taken-back");
  // The exchange keeps a final proof, and shows it to nobody.
  if (kind === "final-proof") return t("outcome-final-proof-taken");
  return t("outcome-published");
}

/// Where one record stands, as one or two lines.
export function stateWords(row: OutcomeStatus): string[] {
  if (row.state === "accepted") return [acceptedWords(row.kind)];
  if (isOpen(row)) {
    const why = row.code ? [sendWords(row.code)] : [];
    return [t("outcome-waiting"), ...why];
  }
  const code = row.code ?? "";
  if (MAYBE_PUBLISHED.has(code)) return [t("outcome-unconfirmed"), sendWords(code)];
  return [t("outcome-not-published", { why: sendWords(code) })];
}
