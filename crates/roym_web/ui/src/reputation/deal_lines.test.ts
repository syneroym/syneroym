import { describe, expect, it } from "vitest";
import { answerCard } from "../contacts/answer_card";
import { loadReputationTexts, t } from "../i18n/i18n";
import { day, dealView, evidenceItem, type ItemSpec, type RecordSpec } from "../testing/evidence";
import { opinionItem } from "../testing/opinion";
import { opinionCard } from "./opinion_card";
import { recordCard } from "./record_card";
import { dealLines, recordWords } from "./record_words";
import type { PresentationView, ReadEvidenceItem } from "./types";

await loadReputationTexts();

/// The fixture's second receipt half is signed on this day.
const FORMED = day(1);

const texts = (view: PresentationView, later?: PresentationView) =>
  dealLines(view, later).map((l) => l.text);

const finalSoon = () => t("record-final-soon");

const endedDeal = (secondsAfter: number, states = ["fulfilled"]): RecordSpec => ({
  commitments: states.map((state, at) => ({ id: `c${at + 1}`, state })),
  snapshot: { seq: 1, at: FORMED + secondsAfter },
});

describe("how the deal was made", () => {
  it.each(["quote", "as-listed-confirmed", "as-listed-instant"] as const)("says %s", (how) => {
    const view = dealView();
    view.deal.formed_as = how;
    expect(texts(view)).toEqual([t("record-formed", { how })]);
  });

  it("says that a deal with no report does not say it", () => {
    const view = dealView({ snapshot: null });
    view.deal.formed_as = undefined;
    expect(texts(view)).toEqual([t("record-formed", { how: "unknown" })]);
  });
});

describe("a deal that ended soon after it was made", () => {
  it.each([
    [599, true],
    [600, false],
  ])("after %s seconds shows the line: %s", (seconds, shown) => {
    expect(texts(dealView(endedDeal(seconds))).includes(finalSoon())).toBe(shown);
  });

  it("needs every part to have ended", () => {
    const view = dealView(endedDeal(60, ["fulfilled", "promised"]));
    expect(texts(view)).not.toContain(finalSoon());
  });

  it("needs the writer's signature on the report", () => {
    const view = dealView(endedDeal(60));
    view.writer = "not-checked";
    expect(texts(view)).not.toContain(finalSoon());
  });

  it("is said when the report of the answer shows it", () => {
    const open = dealView(endedDeal(3600, ["promised"]));
    expect(texts(open, dealView(endedDeal(60)))).toContain(finalSoon());
  });
});

type Answer = "none" | "checked" | "not-checked" | "failed" | "removed";

interface DemandSpec extends ItemSpec {
  answerBy?: number;
  declinedIn?: "record" | "answer";
  answer?: Answer;
}

/// A record with one demand, which the exchange got on day 5.
function demanded(spec: DemandSpec): ReadEvidenceItem {
  const answer = spec.answer ?? "none";
  const item = evidenceItem({ response: answer === "none" ? undefined : {} });
  const demand = { record_id: "demand-1", payload: { answer_by_secs: spec.answerBy ?? day(4) } };
  item.record!.eep.demands = [demand];
  const declines = [{ payload: { answers: "demand-1" } }];
  if (spec.declinedIn === "record") item.record!.eep.declines = declines;
  const response = item.response;
  if (response) {
    if (spec.declinedIn === "answer") response.content!.eep.declines = declines;
    if (answer === "not-checked" || answer === "failed") response.state = answer;
    if (answer === "removed") response.removed_at_secs = day(7);
  }
  return item;
}

const demandLines = (spec: DemandSpec) =>
  recordWords(demanded(spec), "Guild", day(10))
    .about.filter((l) => l.kind === "demand")
    .map((l) => l.text);

describe("a demand with no answer in the record", () => {
  const open = () => [t("record-demand-open")];
  const unconfirmed = () => [t("record-demand-answer-unchecked")];

  it("is said only once the time to answer had passed", () => {
    expect(demandLines({ answerBy: day(5) - 1 })).toEqual(open());
    expect(demandLines({ answerBy: day(5) })).toEqual([]);
  });

  it("is not said when the record or a checked answer holds the decline", () => {
    expect(demandLines({ declinedIn: "record" })).toEqual([]);
    expect(demandLines({ answer: "checked", declinedIn: "answer" })).toEqual([]);
    expect(demandLines({ answer: "checked" })).toEqual(open());
  });

  it.each(["not-checked", "failed", "removed"] as const)(
    "says that an answer is there but not confirmed: %s",
    (answer) => {
      expect(demandLines({ answer, declinedIn: "answer" })).toEqual(unconfirmed());
    },
  );
});

describe("the four cards of a deal", () => {
  const made = () => t("record-formed", { how: "as-listed-instant" });
  const instant = () => {
    const view = dealView();
    view.deal.formed_as = "as-listed-instant";
    return view;
  };

  it("show how it was made on a record", () => {
    const item = evidenceItem();
    item.record!.view.deal.formed_as = "as-listed-instant";
    expect(recordCard(item, { source: "Guild" }).textContent).toContain(made());
  });

  it("show how it was made on a contact's deal", () => {
    const card = answerCard({
      content: { kind: "deal", view: instant() },
      contactDid: "did:key:zContact",
      name: "Sam",
      key: "k",
    });
    expect(card.textContent).toContain(made());
  });

  it("show how it was made on an opinion", () => {
    const item = opinionItem();
    item.opinion!.view.deal.formed_as = "as-listed-instant";
    const card = opinionCard(item, { title: "Their opinion", source: "Guild" });
    expect(card.textContent).toContain(made());
  });
});
