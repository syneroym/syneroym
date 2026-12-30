// The words for where this node's own records of a deal stand. A send and a
// refused write have their own words, because the same `signing-` code means in
// a send that the exchange cannot sign, and in a write that this node cannot.

import { errText } from "../dom";
import { lookupText, messageId, t } from "../i18n/i18n";
import { RpcError, refusalCode } from "../rpc";
import type { OutcomeKind, OutcomeStatus } from "./types";

/// The codes of a deal proof that did not pass a check. A person can do nothing
/// different about each of them, so they share one line.
const PROOF_CODES = [
  "agreement-not-proved",
  "commitment-mismatch",
  "disclosure-not-allowed",
  "duplicate-record",
  "field-invalid",
  "halves-disagree",
  "missing-terms",
  "multiple-deals",
  "party-mismatch",
  "quote-not-allowed",
  "record-count",
  "snapshot-incomplete",
  "snapshot-not-writer",
  "terms-mismatch",
  "unsupported-record-type",
  "unsupported-version",
];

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
  ["window-closed", messageId("outcome-send-window-closed")],
  ["opinion-published", messageId("outcome-send-opinion-published")],
  ["rating-lowered", messageId("outcome-send-rating-lowered")],
  ["record-refused", messageId("outcome-send-record-refused")],
  ["record-not-allowed", messageId("outcome-send-record-not-allowed")],
  ["agreement-unknown", messageId("outcome-send-agreement-unknown")],
  ["not-a-party", messageId("outcome-send-not-a-party")],
  ["not-home-exchange", messageId("outcome-send-not-home")],
  ["request-expired", messageId("outcome-send-request-expired")],
  ["snapshot-missing", messageId("outcome-send-proof")],
  ...PROOF_CODES.map((code): [string, string] => [code, messageId("outcome-send-proof")]),
]);

/// What a code means for an opinion, where the line for a record would be
/// wrong.
const OPINION_SEND_CODES = new Map<string, string>([
  ["withdrawn", messageId("outcome-send-opinion-withdrawn")],
  ["already-removed", messageId("outcome-send-opinion-already-removed")],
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
  ["window-closed", messageId("outcome-refused-window-closed")],
  ["opinion-published", messageId("outcome-refused-opinion-published")],
  ["rating-lowered", messageId("outcome-refused-rating-lowered")],
  ["withdrawn", messageId("outcome-refused-withdrawn")],
  ["record-refused", messageId("outcome-refused-record")],
  ["record-not-allowed", messageId("outcome-refused-record-not-allowed")],
  ["no-such-record", messageId("outcome-refused-no-such-record")],
  ["not-a-party", messageId("outcome-refused-not-a-party")],
  ["not-home-exchange", messageId("outcome-refused-not-home")],
  ["no-home-exchange", messageId("outcome-refused-no-home")],
  ["no-exchange", messageId("outcome-send-no-exchange")],
  ["agreement-unknown", messageId("outcome-send-agreement-unknown")],
  ["no-publication-here", messageId("outcome-send-no-publication")],
  ["members-only", messageId("outcome-send-members-only")],
  ["store-full", messageId("outcome-send-store-full")],
  ["rate-limited", messageId("outcome-send-busy")],
  ["signer-removed", messageId("outcome-send-signer-removed")],
  ["already-removed", messageId("outcome-send-opinion-already-removed")],
  ["not-latest", messageId("outcome-send-other-version")],
  ["superseded", messageId("outcome-send-other-version")],
  ["request-expired", messageId("outcome-send-request-expired")],
  ...PROOF_CODES.map((code): [string, string] => [code, messageId("outcome-refused-proof")]),
]);

/// A node that cannot sign cannot ask an exchange about an opinion.
const SIGNING_CODES = new Set([
  "signing-not-enrolled",
  "signing-certificate-expired",
  "signing-certificate-stale",
  "signing-no-owner",
]);

/// Whether a row is about an opinion or a final proof. The exchange keeps these
/// closed, so they are not "published" when it takes them.
function isClosedKind(kind: OutcomeKind): boolean {
  return kind.startsWith("opinion") || kind === "final-proof";
}

export function sendWords(code: string, kind?: OutcomeKind): string {
  const opinion = kind?.startsWith("opinion") ? lookupText(OPINION_SEND_CODES, code) : undefined;
  return opinion ?? lookupText(SEND_CODES, code) ?? t("outcome-send-other", { code });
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
    if (code !== undefined && SIGNING_CODES.has(code)) return t("opinion-read-cannot-sign");
  }
  return errText(err);
}

/// The words for a failed question to the home exchange about the opinions of a
/// deal. The exchange refuses it with the codes that it gives a send.
export function opinionReadErrorWords(err: unknown): string {
  const code = err instanceof RpcError ? refusalCode(err) : undefined;
  const refused = code !== undefined && code !== "rate-limited" && !SIGNING_CODES.has(code);
  if (refused && SEND_CODES.has(code)) return sendWords(code, "opinion");
  return readErrorWords(err);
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
  "opinion-published",
  "rating-lowered",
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
  const closed = isClosedKind(row.kind);
  if (row.state === "stopped") {
    if (EARLIER_GONE.has(code)) return undefined;
    if (EARLIER_STANDS.has(code)) {
      return closed ? t("outcome-earlier-held") : t("outcome-earlier-still");
    }
  }
  return closed ? t("outcome-earlier-held-maybe") : t("outcome-earlier-maybe");
}

function acceptedWords(kind: OutcomeKind): string {
  if (kind === "opinion") return t("outcome-opinion-taken");
  if (kind === "opinion-response") return t("outcome-opinion-answer-taken");
  if (kind === "response") return t("outcome-answer-published");
  if (kind === "withdrawal" || kind === "opinion-withdrawal") return t("outcome-taken-back");
  // The exchange keeps a final proof, and shows it to nobody.
  if (kind === "final-proof") return t("outcome-final-proof-taken");
  return t("outcome-published");
}

/// Where one record stands, as one or two lines.
export function stateWords(row: OutcomeStatus): string[] {
  if (row.state === "accepted") return [acceptedWords(row.kind)];
  if (row.state === "kept") return [t("outcome-kept")];
  if (isOpen(row)) {
    const why = row.code ? [sendWords(row.code, row.kind)] : [];
    return [t("outcome-waiting"), ...why];
  }
  const code = row.code ?? "";
  const closed = isClosedKind(row.kind);
  if (MAYBE_PUBLISHED.has(code)) {
    const unconfirmed = closed ? t("outcome-unconfirmed-closed") : t("outcome-unconfirmed");
    return [unconfirmed, sendWords(code, row.kind)];
  }
  const why = sendWords(code, row.kind);
  return [closed ? t("outcome-not-sent", { why }) : t("outcome-not-published", { why })];
}
