import { describe, expect, it } from "vitest";
import { formatUtcDate } from "../i18n/format";
import { loadReputationTexts, t } from "../i18n/i18n";
import { BUYER, day, evidenceItem, type ItemSpec, type RecordSpec } from "../testing/evidence";
import { recordWords } from "./record_words";
import type { ReadEvidenceItem } from "./types";

await loadReputationTexts();

const date = (n: number) => formatUtcDate(day(n));

const words = (spec: ItemSpec = {}) => recordWords(evidenceItem(spec), "Guild", day(10));

const lines = (spec: ItemSpec, at = 0) => words(spec).commitments[at].lines.map((l) => l.text);

const giverDone = (n = 2) => t("record-giver-done", { date: date(n) });
const confirmed = (n = 2) => t("record-receiver-confirmed", { date: date(n) });
const issued = t("record-version-issued");
const returned = t("record-version-returned");
const reinstated = t("record-version-reinstated");
const failedBy = (side: "giver" | "receiver") =>
  t("record-failed", {
    side,
    reason: t("commitment-reason-reservation-lost"),
    date: date(3),
  });
const report = (state: string, n = 4) =>
  t("record-report", { state: t(`commitment-state-${state}`), date: date(n) });
const nobody = t("record-nobody-signed");

type Kind = "giver" | "receiver" | "issued" | "returned" | "reinstated" | "failure";

/// What one signed thing adds to a record, and the line it gives.
function signed(kind: Kind): { spec: RecordSpec; line: string } {
  switch (kind) {
    case "giver":
      return { spec: { halves: [{ c: "c1", role: "giver" }] }, line: giverDone() };
    case "receiver":
      return { spec: { halves: [{ c: "c1", role: "receiver" }] }, line: confirmed() };
    case "issued":
      return { spec: { versions: [{ c: "c1", cause: "issued", by: "author" }] }, line: issued };
    case "returned":
      return { spec: { versions: [{ c: "c1", cause: "returned", by: "buyer" }] }, line: returned };
    case "reinstated":
      return {
        spec: { versions: [{ c: "c1", cause: "reinstated", by: "buyer" }] },
        line: reinstated,
      };
    case "failure":
      return { spec: { failures: [{ c: "c1", by: "author" }] }, line: failedBy("giver") };
  }
}

function merged(kinds: Kind[]): RecordSpec {
  const parts = kinds.map((kind) => signed(kind).spec);
  return {
    halves: parts.flatMap((p) => p.halves ?? []),
    versions: parts.flatMap((p) => p.versions ?? []),
    failures: parts.flatMap((p) => p.failures ?? []),
  };
}

const ALL_HALVES: Kind[] = ["giver", "receiver"];

/// For each state of the writer's report: the signed thing that supports it, and
/// the ones that do not fit it.
const STATES: Array<[string, Kind | undefined, Kind[]]> = [
  ["claimed", "giver", ["receiver", "failure"]],
  ["fulfilled", "receiver", ["failure"]],
  ["acknowledged", "receiver", ["failure"]],
  ["issued", "issued", [...ALL_HALVES, "failure"]],
  ["closed", "returned", [...ALL_HALVES, "failure", "reinstated"]],
  ["reinstated", "reinstated", [...ALL_HALVES, "failure", "returned"]],
  ["failed", "failure", [...ALL_HALVES, "issued", "returned", "reinstated"]],
  ["promised", undefined, []],
  ["payment-requested", undefined, []],
  ["ended-unconfirmed", undefined, []],
  ["cancelled", undefined, []],
];

describe("the writer's report beside the signed things", () => {
  it.each(STATES)("says %s only where nothing signed shows it", (state, support, mismatches) => {
    const commitments = [{ id: "c1", state }];
    expect(lines({ commitments })).toEqual([report(state)]);
    if (!support) return;
    expect(lines({ commitments, ...merged([support]) })).toEqual([signed(support).line]);
    for (const mismatch of mismatches) {
      const got = lines({ commitments, ...merged([support, mismatch]) });
      expect(got, mismatch).toContain(report(state));
    }
  });

  it("shows the report for a giver's half alone under fulfilled", () => {
    const commitments = [{ id: "c1", state: "fulfilled" }];
    expect(lines({ commitments, ...merged(["giver"]) })).toEqual([giverDone(), report("fulfilled")]);
  });

  it("names the receiver for a version that the receiver signed", () => {
    const commitments = [{ id: "c1", state: "closed" }];
    expect(lines({ commitments, ...merged(["returned"]) })).toEqual([returned]);
    const reinstate = [{ id: "c1", state: "reinstated" }];
    expect(lines({ commitments: reinstate, ...merged(["reinstated"]) })).toEqual([reinstated]);
  });

  it("does not use a version that the wrong party signed", () => {
    const commitments = [{ id: "c1", state: "closed" }];
    const versions = [{ c: "c1", cause: "returned" as const, by: "author" as const }];
    expect(lines({ commitments, versions })).toEqual([report("closed")]);
  });

  it("names the party that signed a failure", () => {
    const commitments = [{ id: "c1", state: "failed", reason: "reservation-lost" }];
    const failures = [{ c: "c1", by: "buyer" as const }];
    expect(lines({ commitments, failures })).toEqual([failedBy("receiver")]);
  });

  it("does not take a payment request for a confirmation", () => {
    const commitments = [{ id: "c1", state: "payment-requested" }];
    const halves = [{ c: "c1", role: "receiver" as const, type: "payment-request" }];
    expect(lines({ commitments, halves })).toEqual([report("payment-requested")]);
  });

  it("does not use a half that the wrong party signed", () => {
    const commitments = [{ id: "c1", state: "claimed" }];
    const halves = [{ c: "c1", role: "giver" as const, by: "buyer" as const }];
    expect(lines({ commitments, halves })).toEqual([report("claimed")]);
  });

  it("says that nobody signed anything when there is no report either", () => {
    expect(lines({ snapshot: null })).toEqual([nobody]);
  });

  it("uses the halves of the response only when it passed the check", () => {
    const commitments = [{ id: "c1", state: "claimed" }];
    const spec: ItemSpec = { commitments, response: merged(["giver"]) };
    expect(lines(spec)).toEqual([giverDone()]);
    const item = evidenceItem(spec);
    item.response = { ...item.response!, state: "failed", code: "record-refused", content: undefined };
    const got = recordWords(item, "Guild").commitments[0].lines.map((l) => l.text);
    expect(got).toEqual([report("claimed")]);
  });

  it("shows both reports when the response holds a later one", () => {
    const commitments = [{ id: "c1", state: "claimed" }];
    const later = { seq: 2, at: day(8) };
    const answered = {
      commitments: [{ id: "c1", state: "fulfilled" }],
      snapshot: later,
      ...merged(["receiver"]),
    };
    expect(lines({ commitments, response: answered })).toEqual([
      confirmed(),
      report("claimed"),
      report("fulfilled", 8),
    ]);
  });

  it("does not show a response report that is not later", () => {
    const commitments = [{ id: "c1", state: "claimed" }];
    const response = { commitments: [{ id: "c1", state: "promised" }] };
    expect(lines({ commitments, response })).toEqual([report("claimed")]);
  });
});

describe("a commitment that the publisher did not receive", () => {
  const listed = (state: string | undefined, extra: ItemSpec = {}): ItemSpec => ({
    commitments: [{ id: "c1", state }],
    not_received: ["c1"],
    ...extra,
  });
  const disputed = t("record-disputed");
  const notReceived = t("record-not-received");
  const dueLine = t("record-may-not-be-due", { date: date(1) });

  it("puts the giver's claim beside the receiver's statement", () => {
    expect(lines(listed("claimed", merged(["giver"])))).toEqual([disputed, giverDone(), notReceived]);
  });

  it("says the report when the giver's half is missing", () => {
    expect(lines(listed("claimed"))).toEqual([disputed, report("claimed"), notReceived]);
  });

  it("holds the publisher's own half from the response after its statement", () => {
    const got = lines(listed("claimed", { response: merged(["giver", "receiver"]) }));
    expect(got).toEqual([disputed, giverDone(), report("claimed"), notReceived, confirmed()]);
  });

  it("holds the publisher's own version from the response after its statement", () => {
    const got = lines(listed("closed", { response: merged(["returned"]) }));
    expect(got).toEqual([disputed, notReceived, returned]);
  });

  it("holds the giver's version and failure before the statement", () => {
    expect(lines(listed("issued", merged(["issued"])))).toEqual([disputed, issued, notReceived]);
    const got = lines(listed("failed", merged(["failure"])));
    expect(got).toEqual([disputed, failedBy("giver"), notReceived]);
  });

  it.each(["promised", "payment-requested", undefined])(
    "says that the work may not be due yet under %s with no claim",
    (state) => {
      const snapshot = state === undefined ? null : undefined;
      expect(lines(listed(state, { snapshot }))).toContain(dueLine);
    },
  );

  it("does not say so when the giver claimed it", () => {
    expect(lines(listed("promised", merged(["giver"])))).not.toContain(dueLine);
  });
});

describe("the headings of the commitments", () => {
  it("tells two commitments of one kind apart and says who gives each", () => {
    const got = words({ commitments: [{ id: "c1" }, { id: "c2", giver: "buyer" }] });
    const kind = t("statement-kind-goods-or-service");
    expect(got.commitments.map((c) => c.heading)).toEqual([
      t("record-heading", { n: "1", kind, who: "other" }),
      t("record-heading", { n: "2", kind, who: "publisher" }),
    ]);
  });

  it.each([
    [{ id: "c1", kind: "eep-issue" }, "record-kind-eep-issue"],
    [{ id: "c1", kind: "eep-return" }, "deal-kind-eep-back"],
    [{ id: "c1", resource_kind: "currency" }, "deal-kind-money"],
    [{ id: "c1", resource_kind: "service-in-slot" }, "deal-kind-service"],
  ])("names the kind of %o", (commitment, key) => {
    const heading = words({ commitments: [commitment] }).commitments[0].heading;
    expect(heading).toBe(t("record-heading", { n: "1", kind: t(key), who: "other" }));
  });
});

describe("the lines about a whole record", () => {
  const about = (spec: ItemSpec) => words(spec).about.map((l) => l.text);
  const answer = (spec: ItemSpec) => words(spec).answer.map((l) => l.text);

  it("says that the writer sent no report", () => {
    expect(about({ snapshot: null })).toContain(t("record-no-report"));
    expect(about({})).not.toContain(t("record-no-report"));
  });

  it("does not say so when the response brings one", () => {
    const got = about({ snapshot: null, response: { snapshot: { seq: 1, at: day(8) } } });
    expect(got).not.toContain(t("record-no-report"));
  });

  it("says when the list of things not received changed", () => {
    expect(about({ changedAt: day(9) })).toContain(t("record-list-changed", { date: date(9) }));
  });

  it("says that the answer is for an earlier version", () => {
    expect(answer({ response: { forRecord: "record-0" } })).toEqual([t("record-answer-earlier")]);
    expect(answer({ response: {} })).toEqual([]);
  });

  it("does not call a missing answer the other person's silence", () => {
    expect(answer({})).toEqual([t("record-no-answer")]);
  });

  it("says that a record was taken back, with the label and the date", () => {
    const line = t("record-withdrawn", { label: t("record-label-forgiven"), date: date(7) });
    expect(about({ withdrawal: "forgiven" })).toContain(line);
  });

  it.each([
    [{ kind: "no-credential" }, "membership-no-credential"],
    [{ kind: "unknown-authority", issuer_did: BUYER }, "membership-unknown-authority"],
  ])("says the publisher's membership %o", (membership, key) => {
    const item = { ...evidenceItem(), membership } as ReadEvidenceItem;
    expect(recordWords(item, "Guild").about[0].text).toBe(t(key));
  });

  it("says that a publisher a trusted authority vouches for is a member", () => {
    const item = {
      ...evidenceItem(),
      membership: {
        kind: "verdict",
        issuer_did: BUYER,
        state: "valid",
        synorg_name: "Garden Guild",
        revocations_checked_as_of_secs: day(9),
      },
    } as ReadEvidenceItem;
    expect(recordWords(item, "Guild", day(10)).about[0].text).toContain("Garden Guild");
  });

  it("puts the owner's removal before a record that is not checked", () => {
    const item: ReadEvidenceItem = {
      ...evidenceItem(),
      removed_at_secs: day(9),
      state: "not-checked",
      record: undefined,
    };
    const got = recordWords(item, "Guild");
    expect(got.about.map((l) => l.kind)).toEqual(["removed"]);
    expect(got.about[0].text).toBe(t("record-removed", { what: "record", date: date(9) }));
  });

  it("says that the owner removed an answer and a taking back", () => {
    const item = evidenceItem({ response: {}, withdrawal: "forgiven" });
    item.response = { ...item.response!, removed_at_secs: day(9), content: undefined, state: "not-checked" };
    item.withdrawal = { ...item.withdrawal!, removed_at_secs: day(9), content: undefined, state: "not-checked" };
    const got = recordWords(item, "Guild");
    expect(got.answer.map((l) => l.text)).toEqual([t("record-removed", { what: "answer", date: date(9) })]);
    expect(got.about.map((l) => l.text)).toContain(
      t("record-removed", { what: "withdrawal", date: date(9) }),
    );
  });

  it("shows a record that failed with its code and nothing else", () => {
    const item: ReadEvidenceItem = { ...evidenceItem(), state: "failed", code: "record-refused" };
    const got = recordWords(item, "Guild");
    expect(got.about.map((l) => l.text)).toEqual([
      t("record-failed-check", { what: "record", code: "record-refused" }),
    ]);
    expect(got.commitments).toEqual([]);
  });

  it("gives a failed answer and a failed taking back their own line only", () => {
    const item = evidenceItem({ response: {}, withdrawal: "forgiven" });
    item.response = { ...item.response!, state: "failed", code: "x", content: undefined };
    item.withdrawal = { ...item.withdrawal!, state: "failed", code: "y", content: undefined };
    const got = recordWords(item, "Guild");
    expect(got.answer.map((l) => l.text)).toEqual([
      t("record-failed-check", { what: "answer", code: "x" }),
    ]);
    expect(got.about.map((l) => l.text)).toContain(
      t("record-failed-check", { what: "withdrawal", code: "y" }),
    );
    expect(got.commitments[0].lines.map((l) => l.text)).toEqual([nobody]);
  });

  it("says that a record was not checked", () => {
    const item: ReadEvidenceItem = { ...evidenceItem(), state: "not-checked", record: undefined };
    expect(recordWords(item, "Guild").about.map((l) => l.text)).toEqual([t("record-not-checked")]);
  });
});
