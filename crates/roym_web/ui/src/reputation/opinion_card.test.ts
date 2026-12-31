import { describe, expect, it, vi } from "vitest";
import { formatUtcDate } from "../i18n/format";
import { loadReputationTexts, t } from "../i18n/i18n";
import { day } from "../testing/evidence";
import { opinionItem, uncheckedOpinion } from "../testing/opinion";
import { opinionCard, ownWords } from "./opinion_card";

await loadReputationTexts();

const card = (item: Parameters<typeof opinionCard>[0], onRead?: () => void) =>
  opinionCard(item, { title: "Their opinion", source: "Guild", onRead });

const linesOf = (el: HTMLElement, kind: string) =>
  [...el.querySelectorAll(`.opinion-card-${kind}`)].map((e) => e.textContent);

describe("the card of an opinion", () => {
  it("names the author's membership, the rating and the words", () => {
    const el = card(opinionItem({ rating: 2, text: "Came on time." }));
    expect(el.querySelector("h5")?.textContent).toBe("Their opinion");
    expect(linesOf(el, "membership")).toEqual([t("membership-no-credential")]);
    expect(linesOf(el, "rating")).toEqual([
      t("opinion-card-rating", { rating: t("opinion-rating-good") }),
    ]);
    expect(el.querySelector(".opinion-card-text")?.textContent).toContain("Came on time.");
  });

  it("says when the deal was made and when the opinion first arrived", () => {
    const item = opinionItem({ first: { text: "Late." } });
    item.received_at_secs = day(8);
    expect(linesOf(card(item), "dates")).toEqual([
      t("opinion-card-dates", { deal: formatUtcDate(day(1)), date: formatUtcDate(day(5)) }),
    ]);
  });

  it("says when an opinion has no rating", () => {
    const el = card(opinionItem({ rating: null }));
    expect(linesOf(el, "rating")).toEqual([
      t("opinion-card-rating", { rating: t("opinion-rating-none") }),
    ]);
  });

  it.each([
    [{ kind: "before-work-ended" } as const, () => t("opinion-before-end")],
    [{ kind: "after-work-ended", days: 3 } as const, () => t("opinion-after-end", { days: 3 })],
  ])("says when the opinion was written: %o", (label, words) => {
    const item = opinionItem();
    item.label = label;
    expect(linesOf(card(item), "label")).toEqual([words()]);
  });

  it("shows the first version beside a revised one", () => {
    const el = card(opinionItem({ text: "Now fine.", first: { text: "Late." } }));
    expect(linesOf(el, "revised")).toEqual([t("opinion-revised")]);
    expect(el.querySelector(".opinion-card-first")?.textContent).toContain("Late.");
    expect(el.textContent).toContain("Now fine.");
  });

  it("says that an answer without its text exists", () => {
    const item = opinionItem({ response: { text: "I disagree." } });
    item.response = { ...item.response!, state: "not-checked", content: undefined };
    const el = card(item);

    expect(el.querySelector(".opinion-card-answer")).toBeNull();
    expect(linesOf(el, "answer-unread")).toEqual([t("record-answer-unread", { name: "Guild" })]);
  });

  it("shows the answer and says when it was written for an earlier version", () => {
    const el = card(opinionItem({ response: { text: "I disagree.", forRecord: "older" } }));
    expect(el.querySelector(".opinion-card-answer")?.textContent).toContain("I disagree.");
    expect(linesOf(el, "earlier-version")).toEqual([t("opinion-answer-earlier")]);

    const same = card(opinionItem({ response: { text: "I disagree." } }));
    expect(linesOf(same, "earlier-version")).toEqual([]);
  });

  it("marks an opinion that was taken back", () => {
    const el = card(opinionItem({ withdrawal: "forgiven" }));
    const label = t("record-label-forgiven");
    expect(linesOf(el, "withdrawn")).toEqual([
      t("record-withdrawn", { label, date: formatUtcDate(day(7)) }),
    ]);
  });

  it("shows only the marker when the owner removed the opinion", () => {
    const item = opinionItem({ text: "Came on time." });
    item.removed_at_secs = day(9);
    const el = card(item);
    expect(linesOf(el, "removed")).toEqual([
      t("opinion-removed", { date: formatUtcDate(day(9)) }),
    ]);
    expect(el.textContent).not.toContain("Came on time.");
    expect(el.querySelector(".opinion-card-rating")).toBeNull();
  });

  it("offers to check an opinion that was not checked", () => {
    const onRead = vi.fn();
    const el = card(uncheckedOpinion({ text: "Secret." }), onRead);
    expect(linesOf(el, "not-checked")).toEqual([t("opinion-not-checked")]);
    el.querySelector<HTMLButtonElement>(".opinion-card-read")!.click();
    expect(onRead).toHaveBeenCalledOnce();
  });

  it("gives the code of an opinion that failed the check, and no words", () => {
    const item = opinionItem({ text: "Forged." });
    item.state = "failed";
    item.code = "record-refused";
    const el = card(item);
    expect(linesOf(el, "failed")).toEqual([
      t("opinion-failed-check", { code: "record-refused" }),
    ]);
    expect(el.textContent).not.toContain("Forged.");
  });

  it("draws the words that only this node has", () => {
    const el = ownWords({ rating: 0, text: { lang: "en", text: "Kept here." } }, "rec-1");
    expect(el.querySelector("h5")?.textContent).toBe(t("opinion-your-words"));
    expect(el.textContent).toContain("Kept here.");
    expect(el.textContent).toContain(
      t("opinion-card-rating", { rating: t("opinion-rating-bad") }),
    );
  });
});
