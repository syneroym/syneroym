import { describe, expect, it } from "vitest";
import { t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import {
  earlierVersionWords,
  readErrorWords,
  sendWords,
  stateWords,
  writeErrorWords,
  writeWords,
} from "./outcome_words";
import type { OutcomeKind, OutcomeState, OutcomeStatus } from "./types";

const row = (
  state: OutcomeState,
  over: Partial<OutcomeStatus> = {},
  kind: OutcomeKind = "evidence",
): OutcomeStatus => ({
  kind,
  state,
  record_id: "record-new",
  already_withdrawn: false,
  updated_at_secs: 1,
  ...over,
});

describe("the words for a send that has not arrived", () => {
  it.each([
    ["receipt-pending", "outcome-send-receipt-pending"],
    ["rate-limited", "outcome-send-busy"],
    ["retry-later", "outcome-send-busy"],
    ["exchange-unreachable", "outcome-send-unreachable"],
    ["no-receipt-signer", "outcome-send-cannot-sign"],
    ["receipt-not-signed", "outcome-send-cannot-sign"],
    ["signing-not-enrolled", "outcome-send-cannot-sign"],
    ["signing-certificate-expired", "outcome-send-cannot-sign"],
    ["signing-certificate-stale", "outcome-send-cannot-sign"],
    ["no-exchange", "outcome-send-no-exchange"],
    ["receipt-not-valid", "outcome-send-receipt-not-valid"],
    ["send-lost", "outcome-send-lost"],
    ["not-latest", "outcome-send-other-version"],
    ["superseded", "outcome-send-other-version"],
    ["older-record", "outcome-send-older"],
    ["withdrawn", "outcome-send-withdrawn"],
    ["store-full", "outcome-send-store-full"],
    ["members-only", "outcome-send-members-only"],
    ["no-publication-here", "outcome-send-no-publication"],
    ["signer-removed", "outcome-send-signer-removed"],
    ["already-removed", "outcome-send-already-removed"],
    ["no-such-record", "outcome-send-no-such-record"],
  ])("has words for %s", (code, key) => {
    expect(sendWords(code)).toBe(t(key));
  });

  it("names a code that it does not know", () => {
    expect(sendWords("brand-new")).toBe(t("outcome-send-other", { code: "brand-new" }));
  });
});

describe("the words for a refused write", () => {
  it.each([
    ["outcome-in-progress", "outcome-refused-in-progress"],
    ["outcome-too-large", "outcome-refused-too-large"],
    ["too-many-records", "outcome-refused-too-large"],
    ["snapshot-missing", "outcome-refused-snapshot"],
    ["not-received-invalid", "outcome-refused-not-received"],
    ["signing-not-enrolled", "outcome-refused-signing"],
    ["signing-certificate-expired", "outcome-refused-signing"],
    ["signing-certificate-stale", "outcome-refused-signing"],
    ["signing-no-owner", "outcome-refused-signing"],
  ])("has words for %s", (code, key) => {
    expect(writeWords(code)).toBe(t(key));
  });

  it("names a code that it does not know, and words other failures as screens do", () => {
    expect(writeWords("brand-new")).toBe(t("outcome-refused-other", { code: "brand-new" }));
    const refused = new RpcError(-32602, "no", "Other", { code: "snapshot-missing" });
    expect(writeErrorWords(refused)).toBe(t("outcome-refused-snapshot"));
    expect(writeErrorWords(new Error("boom"))).toContain("boom");
  });
});

describe("the words for a failed read", () => {
  it("says that the exchange is busy or cannot be reached", () => {
    expect(readErrorWords(new RpcError(-32602, "rate-limited", "Other"))).toBe(t("record-read-busy"));
    const unreachable = new RpcError(-32000, "no", "Other", { code: "source-unreachable" });
    expect(readErrorWords(unreachable)).toBe(t("outcome-send-unreachable"));
  });
});

describe("where a record stands", () => {
  it.each([
    ["evidence", "outcome-published"],
    ["response", "outcome-answer-published"],
    ["withdrawal", "outcome-taken-back"],
    ["opinion", "outcome-published"],
    ["opinion-response", "outcome-answer-published"],
    ["opinion-withdrawal", "outcome-taken-back"],
    ["final-proof", "outcome-final-proof-taken"],
  ] as const)("says that an accepted %s is in place", (kind, key) => {
    expect(stateWords(row("accepted", {}, kind))).toEqual([t(key)]);
  });

  it.each(["waiting", "not-queued"] as const)("says that a %s record waits, and why", (state) => {
    expect(stateWords(row(state))).toEqual([t("outcome-waiting")]);
    expect(stateWords(row(state, { code: "retry-later" }))).toEqual([
      t("outcome-waiting"),
      t("outcome-send-busy"),
    ]);
  });

  it.each(["receipt-pending", "receipt-not-valid"])(
    "does not say that a send stopped with %s is not published",
    (code) => {
      expect(stateWords(row("stopped", { code }))).toEqual([
        t("outcome-unconfirmed"),
        sendWords(code),
      ]);
    },
  );

  it("says why a stopped record was not published", () => {
    expect(stateWords(row("stopped", { code: "store-full" }))).toEqual([
      t("outcome-not-published", { why: t("outcome-send-store-full") }),
    ]);
  });
});

describe("whether the version before is still public", () => {
  const replaced = (state: OutcomeState, code?: string, kind: OutcomeKind = "evidence") =>
    earlierVersionWords(row(state, { published_record_id: "record-old", code }, kind));

  const still = t("outcome-earlier-still");
  const maybe = t("outcome-earlier-maybe");

  it.each([
    "not-latest",
    "superseded",
    "older-record",
    "withdrawn",
    "members-only",
    "no-publication-here",
  ])("says that it stands after a stop with %s", (code) => {
    expect(replaced("stopped", code)).toBe(still);
    expect(replaced("stopped", code, "response")).toBe(still);
  });

  it.each(["signer-removed", "already-removed", "no-such-record"])(
    "says nothing after a stop with %s",
    (code) => {
      expect(replaced("stopped", code)).toBeUndefined();
    },
  );

  it("says that it may stand while the new one waits or stopped another way", () => {
    expect(replaced("waiting")).toBe(maybe);
    expect(replaced("waiting", "retry-later", "response")).toBe(maybe);
    expect(replaced("stopped", "send-lost")).toBe(maybe);
    // A code that was cleared tells nothing about the exchange.
    expect(replaced("stopped")).toBe(maybe);
    expect(replaced("not-queued", "receipt-pending")).toBe(maybe);
  });

  it.each(["receipt-pending", "receipt-not-valid"])(
    "says nothing when the new one may be there, with %s",
    (code) => {
      expect(replaced("waiting", code)).toBeUndefined();
      expect(replaced("stopped", code, "response")).toBeUndefined();
    },
  );

  it("says nothing without an earlier version", () => {
    expect(earlierVersionWords(row("waiting"))).toBeUndefined();
    expect(earlierVersionWords(row("waiting", { published_record_id: "record-new" }))).toBeUndefined();
    expect(replaced("accepted")).toBeUndefined();
  });
});
