import { afterEach, describe, expect, it, vi } from "vitest";
import { formatUtcDate } from "../i18n/format";
import { activate, loadReputationTexts, t } from "../i18n/i18n";
import { day, evidenceItem, uncheckedItem } from "../testing/evidence";
import { recordCard } from "./record_card";

await loadReputationTexts();

const card = (item: ReturnType<typeof evidenceItem>, onRead?: () => void) =>
  recordCard(item, { source: "Guild", onRead });

const textOf = (el: HTMLElement, selector: string) =>
  [...el.querySelectorAll(selector)].map((e) => e.textContent);

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("the card of one record", () => {
  it("shows each commitment with its heading and the local description", () => {
    const el = recordCard(evidenceItem({ commitments: [{ id: "c1" }, { id: "c2" }] }), {
      source: "Guild",
      describe: (id) => (id === "c2" ? "Mow the lawn" : undefined),
    });
    expect(el.querySelectorAll(".evidence-record-commitment")).toHaveLength(2);
    expect(textOf(el, ".evidence-record-description")).toEqual(["Mow the lawn"]);
  });

  it("shows the answer with its own language", () => {
    const el = card(evidenceItem({ response: { text: "भेज दिया गया", lang: "hi" } }));
    const answer = el.querySelector(".evidence-record-answer-text p");
    expect(answer?.textContent).toBe("भेज दिया गया");
    expect(answer?.getAttribute("lang")).toBe("hi");
  });

  it("offers to check a record that was not checked, and only that", () => {
    const onRead = vi.fn();
    const el = card(uncheckedItem(), onRead);
    el.querySelector<HTMLButtonElement>(".evidence-record-read")!.click();
    expect(onRead).toHaveBeenCalledOnce();
    expect(card(evidenceItem(), onRead).querySelector(".evidence-record-read")).toBeNull();
    expect(card(uncheckedItem()).querySelector(".evidence-record-read")).toBeNull();
  });

  it("shows a removed record with no button to check it", () => {
    const item = { ...uncheckedItem(), removed_at_secs: day(9) };
    const el = card(item, vi.fn());
    expect(textOf(el, ".evidence-record-line")).toEqual([
      t("record-removed", { what: "record", date: formatUtcDate(day(9)) }),
    ]);
    expect(el.querySelector("button")).toBeNull();
  });

  it("shows that the owner removed the answer and keeps no answer text", () => {
    const item = evidenceItem({ response: {} });
    item.response = {
      ...item.response!,
      state: "not-checked",
      content: undefined,
      removed_at_secs: day(9),
    };
    const el = card(item);
    expect(textOf(el, ".evidence-record-answer .evidence-record-line")).toEqual([
      t("record-removed", { what: "answer", date: formatUtcDate(day(9)) }),
    ]);
    expect(el.querySelector(".evidence-record-answer-text")).toBeNull();
  });
});

describe("the Hindi lines about something taken away", () => {
  afterEach(async () => {
    await activate("en");
  });

  // The word for a taking back is feminine in Hindi, and the other two are not.
  it.each([
    ["withdrawal", "वापसी हटाई", "वापसी हमारी जाँच में पास नहीं हुई"],
    ["answer", "जवाब हटाया", "जवाब हमारी जाँच में पास नहीं हुआ"],
    ["record", "यह रिकॉर्ड हटाया", "यह रिकॉर्ड हमारी जाँच में पास नहीं हुआ"],
  ])("agree with the noun: %s", async (what, removed, failed) => {
    await activate("hi");
    expect(t("record-removed", { what, date: "1" })).toContain(removed);
    expect(t("record-failed-check", { what, code: "x" })).toContain(failed);
  });
});
