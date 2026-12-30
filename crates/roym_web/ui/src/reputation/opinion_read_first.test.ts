import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AGREEMENT, AUTHOR, BUYER, day } from "../testing/evidence";
import { opinionItem } from "../testing/opinion";
import { stubRpc } from "../testing/stub-rpc";
import type * as slots from "./outcome_slot";
import type { ReadOpinionStateOutput } from "./types";

const HOME = "did:key:zHomeExchangeAddress0001";
const INPUT: slots.OutcomeInput = {
  agreement: AGREEMENT,
  myDid: BUYER,
  homeExchange: HOME,
  commitments: [],
};
const name = shortAddress(AUTHOR);

const SEALED: ReadOpinionStateOutput = { state: "sealed", other_wrote: false };
const REVEALED: ReadOpinionStateOutput = {
  state: "revealed",
  mine: opinionItem({ id: "opinion-1", author: "buyer" }),
  theirs: opinionItem({ id: "theirs-1", text: "Paid late." }),
};

let outcomeSlot: typeof slots.outcomeSlot;
/// What the exchange answers now.
let answer: ReadOpinionStateOutput | RpcError;

beforeEach(async () => {
  vi.resetModules();
  ({ outcomeSlot } = await import("./outcome_slot"));
  answer = SEALED;
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

const q = <T extends HTMLElement = HTMLElement>(root: ParentNode, selector: string) =>
  root.querySelector<T>(selector)!;

/// The open part of a deal whose opinion the exchange took from this person.
async function opened() {
  const calls = stubRpc({
    "transaction.drive": () => ({}),
    "transaction.outcome": () => ({
      home_exchange: HOME,
      other_did: AUTHOR,
      records: [
        {
          kind: "opinion",
          state: "accepted",
          record_id: "opinion-1",
          published_record_id: "opinion-1",
          already_withdrawn: false,
          updated_at_secs: day(1),
        },
      ],
      may_list: [],
      opinion: { words: { rating: 1, text: { lang: "en", text: "Came on time." } } },
    }),
    "exchange.read-evidence": () => ({ records: [], totals: {} }),
    "exchange.read-opinion-state": () => answer,
    "exchange.sources": () => ({ sources: [] }),
    "exchange.probe-info": () => ({ name: "Guild", issuer_did: BUYER }),
  });
  const host = document.body.appendChild(outcomeSlot(INPUT));
  q(host, "button.outcome-open").click();
  await vi.waitFor(() => expect(host.querySelector("button.opinion-change")).not.toBeNull());
  const asked = () => calls.filter((c) => c.method === "exchange.read-opinion-state").length;
  return { host, asked };
}

const settled = (host: HTMLElement) =>
  vi.waitFor(() => expect(host.querySelector(".outcome-reading")).toBeNull());

async function press(host: HTMLElement, name: string) {
  q(host, `button.${name}`).click();
  await settled(host);
}

const about = (host: HTMLElement) => q(host, ".opinion-form-slot .outcome-form-about").textContent;
const ratings = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLInputElement>(".opinion-rating input")].map((r) => r.value);

describe("a form whose words depend on who has read the opinion", () => {
  it.each([
    ["opinion-take-back", () => t("opinion-take-back-sealed", { name })],
    ["opinion-change", () => t("opinion-form-change-sealed", { name })],
  ])("says both results while the opinion is closed: %s", async (which, words) => {
    const { host } = await opened();
    await press(host, which);
    expect(about(host)).toBe(words());
  });

  it("reads the exchange again after the part was closed and opened", async () => {
    const { host, asked } = await opened();
    q(host, "button.outcome-open").click();
    answer = REVEALED;
    q(host, "button.outcome-open").click();
    await vi.waitFor(() => expect(host.querySelector("button.opinion-take-back")).not.toBeNull());

    const before = asked();
    await press(host, "opinion-take-back");
    expect(asked()).toBe(before + 1);
    expect(host.querySelector(".opinion-line-revealed")).not.toBeNull();
    expect(host.textContent).toContain("Paid late.");
    expect(about(host)).toBe(t("opinion-take-back-read"));
  });

  it("offers only the ratings that a new read allows", async () => {
    const { host } = await opened();
    answer = REVEALED;
    await press(host, "opinion-change");
    expect(about(host)).toBe(t("opinion-form-change-revealed", { name }));
    expect(ratings(host)).toEqual(["1", "2"]);
  });

  it("opens no form when the read fails or the opinion is published", async () => {
    const { host } = await opened();
    answer = new RpcError(-32000, "gone", "Other", { code: "source-unreachable" });
    await press(host, "opinion-take-back");
    expect(host.querySelector(".outcome-form")).toBeNull();
    expect(q(host, ".opinion-read-failed").textContent).toBe(t("outcome-send-unreachable"));

    answer = { ...REVEALED, state: "published" };
    await press(host, "opinion-change");
    expect(host.querySelector(".outcome-form")).toBeNull();
    expect(host.querySelector(".opinion-line-published")).not.toBeNull();
    expect(host.querySelector(".opinion-read-failed")).toBeNull();
  });

  it("closes with its own button and asks nothing", async () => {
    const { host, asked } = await opened();
    await press(host, "opinion-change");
    const before = asked();
    await press(host, "opinion-change");
    expect(host.querySelector(".outcome-form")).toBeNull();
    expect(asked()).toBe(before);

    // The other form takes its place.
    await press(host, "opinion-change");
    await press(host, "opinion-take-back");
    expect(host.querySelectorAll(".outcome-form")).toHaveLength(1);
    expect(host.querySelector(".opinion-withdraw-form")).not.toBeNull();
  });
});

describe("a form that is open when the opinions open", () => {
  it("changes its words and ratings, and keeps the text", async () => {
    const { host } = await opened();
    await press(host, "opinion-change");
    q<HTMLTextAreaElement>(host, ".opinion-text").value = "half a sentence";
    q(host, '.opinion-rating input[value="0"]').click();
    expect(ratings(host)).toEqual(["0", "1", "2", ""]);

    answer = REVEALED;
    await press(host, "outcome-check");
    expect(about(host)).toBe(t("opinion-form-change-revealed", { name }));
    expect(ratings(host)).toEqual(["1", "2"]);
    expect(q<HTMLInputElement>(host, ".opinion-rating input:checked").value).toBe("1");
    expect(q<HTMLTextAreaElement>(host, ".opinion-text").value).toBe("half a sentence");
  });

  it("keeps a rating that is still allowed", async () => {
    const { host } = await opened();
    await press(host, "opinion-change");
    q(host, '.opinion-rating input[value="2"]').click();
    answer = REVEALED;
    await press(host, "outcome-check");
    expect(q<HTMLInputElement>(host, ".opinion-rating input:checked").value).toBe("2");
  });

  it("changes the words of the form that takes the opinion back", async () => {
    const { host } = await opened();
    await press(host, "opinion-take-back");
    answer = REVEALED;
    await press(host, "outcome-check");
    expect(about(host)).toBe(t("opinion-take-back-read"));
  });

  it("keeps an open answer beside the opinion that it answers", async () => {
    answer = REVEALED;
    const { host } = await opened();
    q(host, "button.opinion-answer").click();
    q<HTMLTextAreaElement>(host, ".opinion-answer-text").value = "half an answer";
    await press(host, "outcome-check");
    const kept = q<HTMLTextAreaElement>(host, ".opinion-answer-slot .opinion-answer-text");
    expect(kept.value).toBe("half an answer");
    expect(host.querySelector(".opinion-form-slot .outcome-form")).toBeNull();
  });
});
