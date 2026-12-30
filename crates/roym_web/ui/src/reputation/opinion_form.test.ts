import { afterEach, describe, expect, it, vi } from "vitest";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AGREEMENT, AUTHOR, BUYER } from "../testing/evidence";
import { stubRpc } from "../testing/stub-rpc";
import { MAX_TEXT_BYTES } from "./form_parts";
import { allowedRatings, opinionForm, type OpinionFormInput } from "./opinion_form";

await loadReputationTexts();

const HOME = "did:key:zHomeExchangeAddress0001";

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

/// The exchange of the deal, run by `owner`.
function stubExchange(owner: string | "fails") {
  return stubRpc({
    "exchange.sources": () => ({ sources: [] }),
    "exchange.probe-info": () =>
      owner === "fails"
        ? new RpcError(-32000, "gone", "Other", { code: "source-unreachable" })
        : { name: "Guild", issuer_did: owner },
    "transaction.write-opinion": () => ({ record_id: "new", left_out: [], state: "waiting" }),
  });
}

function form(over: Partial<OpinionFormInput> = {}) {
  const el = opinionForm({
    deal: { agreement: AGREEMENT, myDid: BUYER, homeExchange: HOME, commitments: [] },
    name: "Alice",
    otherDid: AUTHOR,
    homeExchange: HOME,
    revealed: false,
    onSent: vi.fn(),
    ...over,
  });
  document.body.appendChild(el);
  return el;
}

const textArea = (el: HTMLElement) => el.querySelector<HTMLTextAreaElement>(".opinion-text")!;
const send = (el: HTMLElement) => el.querySelector<HTMLButtonElement>(".outcome-send")!;
const radios = (el: HTMLElement) =>
  [...el.querySelectorAll<HTMLInputElement>(".opinion-rating input")];
const about = (el: HTMLElement) =>
  [...el.querySelectorAll(":scope > .outcome-form-about")].map((e) => e.textContent);

function write(el: HTMLElement, value: string) {
  textArea(el).value = value;
  textArea(el).dispatchEvent(new Event("input"));
}

describe("the ratings that a change may have", () => {
  it.each([
    [undefined, false, [0, 1, 2, null]],
    [1, false, [0, 1, 2, null]],
    [null, true, [null, 2]],
    [0, true, [0, 1, 2]],
    [1, true, [1, 2]],
    [2, true, [2]],
  ])("from %s with the other party able to read: %s", (current, revealed, allowed) => {
    expect(allowedRatings(current, revealed)).toEqual(allowed);
  });
});

describe("the form that writes an opinion", () => {
  it("offers only the ratings that can be sent, with the earlier one chosen", () => {
    stubExchange(AUTHOR);
    const el = form({
      revealed: true,
      previous: { rating: 1, text: { lang: "en", text: "Fine." } },
    });
    expect(radios(el).map((r) => r.value)).toEqual(["1", "2"]);
    expect(radios(el).find((r) => r.checked)?.value).toBe("1");
    expect(textArea(el).value).toBe("Fine.");
  });

  it("chooses no rating when the person has not rated", () => {
    stubExchange(AUTHOR);
    expect(radios(form()).find((r) => r.checked)?.value).toBe("");
  });

  it("starts with the earlier language", () => {
    stubExchange(AUTHOR);
    const el = form({ previous: { rating: 2, text: { lang: "hi", text: "ठीक" } } });
    expect(el.querySelector<HTMLSelectElement>(".opinion-lang")!.value).toBe("hi");
  });

  it("counts bytes and sends no text that is too long or empty", () => {
    stubExchange(AUTHOR);
    const el = form();
    expect(send(el).disabled).toBe(true);

    // One of these letters is three bytes.
    write(el, "क".repeat(Math.floor(MAX_TEXT_BYTES / 3)));
    expect(send(el).disabled).toBe(false);
    write(el, "क".repeat(Math.floor(MAX_TEXT_BYTES / 3) + 1));
    expect(send(el).disabled).toBe(true);
    expect(el.querySelector(".opinion-count")?.classList.contains("error-text")).toBe(true);
  });

  it("sends the rating, the words and the step that was written before", async () => {
    const calls = stubExchange(AUTHOR);
    const onSent = vi.fn();
    const el = form({
      onSent,
      previous: { rating: 0, text: { lang: "en", text: "Late." }, step: "step-1" },
    });
    radios(el).find((r) => r.value === "2")!.click();
    write(el, "  Fine after all.  ");
    send(el).click();

    await vi.waitFor(() => expect(onSent).toHaveBeenCalled());
    const sent = calls.find((c) => c.method === "transaction.write-opinion")!.params;
    expect(sent).toEqual({
      agreement: AGREEMENT,
      rating: 2,
      text: { lang: "en", text: "Fine after all." },
      step: "step-1",
    });
  });

  it("says who will read a first opinion, and not to show it in a chat", () => {
    stubExchange(AUTHOR);
    expect(about(form())).toEqual([
      t("opinion-form-who", { name: "Alice" }),
      t("opinion-form-chat"),
    ]);
  });

  it.each([
    [false, () => t("opinion-form-change-sealed", { name: "Alice" })],
    [true, () => t("opinion-form-change-revealed", { name: "Alice" })],
  ])("says what a change does when the other can read it: %s", (revealed, words) => {
    stubExchange(AUTHOR);
    const el = form({ revealed, previous: { rating: 1, text: { lang: "en", text: "x" } } });
    expect(about(el)[0]).toBe(words());
  });

  // An exchange's answer is kept while the page is open, so each case names its
  // own exchange.
  it.each([
    ["the other party runs it", AUTHOR, "read your opinion before they write theirs"],
    ["who runs it is not known", "fails" as const, "can read an opinion before it is published"],
    ["the exchange names no owner", "", "can read an opinion before it is published"],
  ])("says who can read a closed opinion when %s", async (_, owner, words) => {
    stubExchange(owner);
    const el = form({ homeExchange: `${HOME}-owner-${owner}` });
    await vi.waitFor(() =>
      expect(el.querySelector(".outcome-owner-warning")?.textContent).toContain(words),
    );
  });

  it("gives no warning when a third party runs the exchange", async () => {
    const calls = stubExchange("did:key:zSomeoneElse");
    const el = form({ homeExchange: `${HOME}-third` });
    await vi.waitFor(() =>
      expect(calls.some((c) => c.method === "exchange.probe-info")).toBe(true),
    );
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(el.querySelector(".outcome-owner-warning")?.childElementCount).toBe(0);
  });

  it("asks no exchange about a deal that names none", () => {
    const calls = stubExchange(AUTHOR);
    const el = form({ homeExchange: undefined });
    expect(about(el)).toEqual([t("opinion-form-kept")]);
    expect(el.querySelector(".outcome-owner-warning")).toBeNull();
    expect(send(el).textContent).toBe(t("opinion-keep"));
    expect(calls).toEqual([]);
  });
});
