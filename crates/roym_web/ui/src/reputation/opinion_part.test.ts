import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { exchangeName } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { formatUtcDate } from "../i18n/format";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AGREEMENT, AUTHOR, BUYER, day } from "../testing/evidence";
import { opinionItem } from "../testing/opinion";
import { stubRpc } from "../testing/stub-rpc";
import { type OpinionContext, opinionPart } from "./opinion_part";
import type * as slots from "./outcome_slot";
import type {
  OpinionStanding,
  OutcomeStatus,
  OutcomeStatusOutput,
  ReadOpinionStateOutput,
} from "./types";

await loadReputationTexts();

const HOME = "did:key:zHomeExchangeAddress0001";
const INPUT: slots.OutcomeInput = {
  agreement: AGREEMENT,
  myDid: BUYER,
  homeExchange: HOME,
  commitments: [],
};

const row = (kind: OutcomeStatus["kind"], over: Partial<OutcomeStatus> = {}): OutcomeStatus => ({
  kind,
  state: "accepted",
  record_id: `${kind}-1`,
  published_record_id: `${kind}-1`,
  already_withdrawn: false,
  updated_at_secs: day(1),
  ...over,
});

const WORDS = { rating: 1, text: { lang: "en", text: "Came on time." } };

interface Over {
  records?: OutcomeStatus[];
  words?: boolean;
  firstWriteUntil?: number;
  refused?: string;
  read?: ReadOpinionStateOutput;
  readError?: string;
  watch?: OpinionStanding;
  busy?: boolean;
  noHome?: boolean;
}

/// What the panel gives the part. The person is the buyer.
function context(over: Over = {}): OpinionContext {
  const status: OutcomeStatusOutput = {
    home_exchange: over.noHome ? undefined : HOME,
    other_did: AUTHOR,
    records: over.records ?? [],
    may_list: [],
    opinion: {
      words: over.words ? WORDS : undefined,
      first_write_until_secs: over.firstWriteUntil,
      refused: over.refused,
    },
  };
  return {
    deal: { ...INPUT, homeExchange: status.home_exchange },
    status,
    read: over.read,
    readError: over.readError,
    watch: over.watch,
    busy: over.busy ?? false,
    onReadFirst: vi.fn(),
    onSent: vi.fn(),
    onDeleted: vi.fn(),
    now: day(10),
  };
}

const part = (over: Over = {}) => opinionPart(context(over));

const linesOf = (el: HTMLElement, kind: string) =>
  [...el.querySelectorAll(`.opinion-line-${kind}`)].map((e) => e.textContent);

const buttons = (el: HTMLElement) =>
  [...el.querySelectorAll(".opinion-actions button, button.opinion-answer")].map(
    (b) => b.className.replace("button ", ""),
  );

const name = shortAddress(AUTHOR);
const mine = (over = {}) => opinionItem({ id: "opinion-1", author: "buyer", ...over });
const theirs = (over = {}) => opinionItem({ id: "theirs-1", ...over });

describe("the opinions of a deal", () => {
  it("offers a first opinion to a person who has written none", () => {
    const el = part({ firstWriteUntil: day(20), read: { state: "unknown" } });
    expect(buttons(el)).toEqual(["opinion-write"]);
    expect(linesOf(el, "window")).toEqual([
      t("opinion-first-until", { date: formatUtcDate(day(20)) }),
    ]);
  });

  it.each([
    ["the time has passed", { firstWriteUntil: day(9) }, () =>
      t("opinion-first-ended-on", { date: formatUtcDate(day(9)) })],
    ["the node refuses", { refused: "window-closed" }, () => t("outcome-refused-window-closed")],
    ["the opinions are open", { read: { state: "published" as const } }, () =>
      t("opinion-first-ended")],
  ])("gives the reason when a first opinion cannot be written: %s", (_, over, words) => {
    const el = part(over);
    expect(buttons(el)).toEqual([]);
    expect(linesOf(el, "window")).toEqual([words()]);
  });

  it("keeps an opinion closed while only its author wrote", () => {
    const el = part({
      records: [row("opinion")],
      words: true,
      // While it is closed, the exchange gives the opinion to nobody.
      read: { state: "sealed" },
    });
    expect(linesOf(el, "sealed")).toEqual([t("opinion-sealed-mine", { name })]);
    expect(buttons(el)).toEqual(["opinion-change", "opinion-take-back"]);
    expect(el.querySelector(".opinion-own-words")?.textContent).toContain("Came on time.");
  });

  it("shows no change or take back before the exchange was read", () => {
    const el = part({ records: [row("opinion")], words: true });
    expect(buttons(el)).toEqual([]);
    expect(el.querySelector(".opinion-own-words")?.textContent).toContain("Came on time.");
  });

  it("says that the exchange was told when the other party wrote", () => {
    const read: ReadOpinionStateOutput = {
      state: "sealed",
      other_wrote: true,
      window_ends_at_secs: day(20),
    };
    const exchange = exchangeName(HOME);
    const args = { name, exchange, date: formatUtcDate(day(20)) };

    expect(linesOf(part({ read }), "window")).toEqual([t("opinion-other-wrote", args)]);
    const told = part({ read, records: [row("final-proof")] });
    expect(linesOf(told, "window")).toEqual([t("opinion-other-wrote-told", args)]);
    expect(linesOf(told, "warning")).toEqual([]);
  });

  it("warns when less than two days are left to write", () => {
    const el = part({
      read: { state: "sealed", other_wrote: true, window_ends_at_secs: day(11) },
    });
    expect(linesOf(el, "warning")).toEqual([t("opinion-window-soon")]);
    expect(buttons(el)).toEqual(["opinion-write"]);
  });

  it("offers nothing when the time to write ended", () => {
    const el = part({
      read: { state: "sealed", other_wrote: true, window_ends_at_secs: day(9) },
    });
    expect(buttons(el)).toEqual([]);
    expect(linesOf(el, "window")[0]).toBe(
      t("opinion-other-wrote-ended", {
        name,
        exchange: exchangeName(HOME),
        date: formatUtcDate(day(9)),
      }),
    );
  });

  it.each([
    [true, "opinion-publish-latest"],
    [false, "opinion-publish-on"],
  ])("gives the day of publication, which may move: %s", (moves, id) => {
    const el = part({
      records: [row("opinion")],
      words: true,
      read: {
        state: "revealed",
        publish_at_secs: day(30),
        publish_may_move_earlier: moves,
        mine: mine(),
        theirs: theirs({ text: "Very good." }),
      },
    });
    expect(linesOf(el, "publication")).toEqual([t(id, { date: formatUtcDate(day(30)) })]);
    expect(linesOf(el, "resolution")).toEqual([t("opinion-resolution-can")]);
    expect(buttons(el)).toEqual(["opinion-answer", "opinion-change", "opinion-take-back"]);
    expect(el.textContent).toContain("Very good.");
  });

  it("does not offer a change once the opinions are published", () => {
    const el = part({
      records: [row("opinion")],
      words: true,
      read: { state: "published", mine: mine(), theirs: theirs() },
    });
    expect(buttons(el)).toEqual(["opinion-answer", "opinion-take-back"]);
  });

  it.each([
    [{ other_removed_sealed: true }, "opinion-other-removed"],
    [{ other_withdrew_sealed: true }, "opinion-other-withdrew"],
  ])("says what happened to an opinion that nobody read: %o", (over, id) => {
    const el = part({
      records: [row("opinion")],
      words: true,
      read: { state: "revealed", mine: mine(), ...over },
    });
    expect(linesOf(el, "other")).toEqual([t(id)]);
    expect(el.textContent).not.toContain(t("opinion-other-wrote-none", { name }));
  });

  it("says that the other party wrote none", () => {
    const el = part({ read: { state: "revealed", mine: mine() } });
    expect(linesOf(el, "other")).toEqual([t("opinion-other-wrote-none", { name })]);
  });

  it("does not offer to answer an opinion that was not checked", () => {
    const item = { ...theirs(), state: "failed" as const, code: "record-refused" };
    const el = part({ read: { state: "revealed", theirs: item } });
    expect(el.querySelector("button.opinion-answer")).toBeNull();
  });

  it("offers nothing more after the opinion was taken back while closed", () => {
    const el = part({
      records: [row("opinion"), row("opinion-withdrawal")],
      words: true,
      read: { state: "sealed" },
    });
    expect(linesOf(el, "sealed")).toEqual([t("opinion-taken-back-sealed")]);
    expect(buttons(el)).toEqual([]);
  });

  it("offers no second opinion while the first is on its way", () => {
    const waiting = row("opinion", { state: "waiting", published_record_id: null });
    const el = part({
      records: [waiting],
      words: true,
      firstWriteUntil: day(20),
      read: { state: "unknown" },
    });
    expect(buttons(el)).toEqual([]);
    expect(linesOf(el, "window")).toEqual([]);
  });

  it("offers no change while the opinion is being taken back", () => {
    const withdrawal = row("opinion-withdrawal", { state: "waiting", published_record_id: null });
    for (const read of [{ state: "sealed" }, { state: "revealed", mine: mine() }] as const) {
      const el = part({ records: [row("opinion"), withdrawal], words: true, read });
      expect(buttons(el)).toEqual([]);
      expect(linesOf(el, "gone")).toEqual([]);
    }
  });

  it("offers no change while a change is on its way", () => {
    const records = [row("opinion", { state: "waiting" })];
    for (const read of [{ state: "sealed" }, { state: "revealed", mine: mine() }] as const) {
      expect(buttons(part({ records, words: true, read }))).toEqual([]);
    }
  });

  it("offers only the take back when the node does not know the words", () => {
    const el = part({ records: [row("opinion")], read: { state: "sealed" } });
    expect(buttons(el)).toEqual(["opinion-take-back"]);
  });

  it.each(["accepted", "waiting"] as const)(
    "does not call an opinion lost when this person took it back: %s",
    (state) => {
      const published_record_id = state === "accepted" ? "opinion-withdrawal-1" : null;
      const withdrawal = row("opinion-withdrawal", { state, published_record_id });
      const records = [row("opinion"), withdrawal];
      const el = part({ records, words: true, read: { state: "revealed" } });
      expect(linesOf(el, "gone")).toEqual([]);
      expect(buttons(el)).toEqual([]);
    },
  );

  it("says no more that an opinion can be changed once it was taken back", () => {
    const el = part({
      records: [row("opinion"), row("opinion-withdrawal")],
      words: true,
      read: { state: "revealed", mine: mine({ withdrawal: "forgiven" }) },
    });
    expect(linesOf(el, "revealed")).toHaveLength(1);
    expect(linesOf(el, "resolution")).toEqual([]);
    expect(buttons(el)).toEqual([]);
  });

  it("does not answer twice at once, or answer a removed opinion", () => {
    const answer = (over: Over) =>
      part(over).querySelector<HTMLButtonElement>("button.opinion-answer");
    const read: ReadOpinionStateOutput = { state: "revealed", theirs: theirs() };
    expect(answer({ read })?.disabled).toBe(false);

    const waiting = row("opinion-response", { state: "waiting" });
    expect(answer({ read, records: [waiting] })?.disabled).toBe(true);

    const removed = { ...theirs(), removed_at_secs: day(9) };
    expect(answer({ read: { state: "revealed", theirs: removed } })).toBeNull();
  });

  it("has every button off during a read", () => {
    const all = (over: Over) => [
      ...part({ ...over, busy: true }).querySelectorAll<HTMLButtonElement>("button"),
    ];
    const first = all({ read: { state: "unknown" }, firstWriteUntil: day(20) });
    const open = all({
      records: [row("opinion")],
      words: true,
      read: { state: "revealed", mine: mine(), theirs: theirs() },
    });
    const kept = all({
      noHome: true,
      records: [row("opinion", { state: "kept", published_record_id: null })],
      words: true,
    });
    expect([first.length, open.length, kept.length]).toEqual([1, 3, 2]);
    expect([...first, ...open, ...kept].filter((b) => !b.disabled)).toEqual([]);
  });

  it("keeps an opinion of a deal with no exchange on this node", () => {
    const fresh = part({ noHome: true });
    expect(linesOf(fresh, "no-home")).toEqual([t("opinion-no-exchange")]);
    expect(buttons(fresh)).toEqual(["opinion-write"]);

    const kept = part({
      noHome: true,
      records: [row("opinion", { state: "kept", published_record_id: null })],
      words: true,
    });
    expect(buttons(kept)).toEqual(["opinion-change", "opinion-delete"]);
  });

  it("shows why the exchange could not be read", () => {
    const el = opinionPart({ ...context(), readError: "The exchange does not answer." });
    expect(el.querySelector(".opinion-read-failed")?.textContent).toBe(
      "The exchange does not answer.",
    );
  });
});

describe("an opinion that the exchange does not have any more", () => {
  const accepted = { records: [row("opinion")], words: true };

  it("offers nothing for one that the owner removed after both could read it", () => {
    const removed = { ...mine(), removed_at_secs: day(9) };
    const el = part({ ...accepted, read: { state: "revealed", mine: removed } });
    expect(el.querySelector(".opinion-card-removed")).not.toBeNull();
    expect(linesOf(el, "resolution")).toEqual([]);
    expect(linesOf(el, "gone")).toEqual([]);
    expect(buttons(el)).toEqual([]);
  });

  it.each(["revealed", "published", "unknown"] as const)(
    "says so when the answer has none and is %s",
    (state) => {
      const el = part({ ...accepted, read: { state } });
      expect(linesOf(el, "gone")).toEqual([t("opinion-gone")]);
      expect(linesOf(el, "resolution")).toEqual([]);
      expect(buttons(el)).toEqual([]);
    },
  );

  it("does not say so from an answer that can be older than the opinion", () => {
    const el = part({ ...accepted, read: { state: "unknown" }, readError: "No answer." });
    expect(linesOf(el, "gone")).toEqual([]);
    expect(buttons(el)).toEqual([]);
  });
});

describe("the time to write when the exchange does not answer", () => {
  const failed = { readError: "No answer.", firstWriteUntil: day(9) };
  const until = formatUtcDate(day(9));

  it("comes from the watch when that saw the other party write", () => {
    const watch = { state: "sealed", other_wrote: true, window_ends_at_secs: day(20) } as const;
    const el = part({ ...failed, watch });
    const args = { name, exchange: exchangeName(HOME), date: formatUtcDate(day(20)) };
    expect(linesOf(el, "window")).toEqual([t("opinion-other-wrote", args)]);
    expect(buttons(el)).toEqual(["opinion-write"]);
  });

  it.each([
    ["no watch", undefined],
    ["a watch that saw nothing", { state: "unknown" } as const],
  ])("may have ended, with %s", (_, watch) => {
    const el = part({ ...failed, watch });
    expect(linesOf(el, "window")).toEqual([
      t("opinion-first-maybe-ended", { date: until, name }),
    ]);
    expect(buttons(el)).toEqual([]);
  });

  it("is still open before the end that this node knows", () => {
    const el = part({ ...failed, firstWriteUntil: day(20) });
    expect(linesOf(el, "window")).toEqual([
      t("opinion-first-until", { date: formatUtcDate(day(20)) }),
    ]);
    expect(buttons(el)).toEqual(["opinion-write"]);
  });

  it("does not come from the watch once the exchange answered", () => {
    const watch = { state: "sealed", other_wrote: true, window_ends_at_secs: day(20) } as const;
    const el = part({ firstWriteUntil: day(9), read: { state: "sealed" }, watch });
    expect(linesOf(el, "window")).toEqual([t("opinion-first-ended-on", { date: until })]);
  });
});

/// The panel, with a home exchange whose answer the test controls.
describe("a form that is open in the deal panel", () => {
  let outcomeSlot: typeof slots.outcomeSlot;

  beforeEach(async () => {
    vi.resetModules();
    ({ outcomeSlot } = await import("./outcome_slot"));
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    document.body.replaceChildren();
  });

  it("stays open with what was typed, and with what was read, when a read fails", async () => {
    let fail = false;
    stubRpc({
      "transaction.drive": () => ({}),
      "transaction.outcome": () => ({
        home_exchange: HOME,
        other_did: AUTHOR,
        records: [],
        may_list: [],
        opinion: {},
      }),
      "exchange.read-evidence": () => ({ records: [], totals: {} }),
      "exchange.read-opinion-state": () =>
        fail
          ? new RpcError(-32000, "gone", "Other", { code: "source-unreachable" })
          : { state: "sealed", other_wrote: true, window_ends_at_secs: day(400_000) },
      "exchange.sources": () => ({ sources: [] }),
      "exchange.probe-info": () => ({ name: "Guild", issuer_did: BUYER }),
    });
    const host = outcomeSlot(INPUT);
    document.body.appendChild(host);
    const q = <T extends Element>(selector: string) => host.querySelector<T>(selector)!;
    q<HTMLButtonElement>("button.outcome-open").click();
    await vi.waitFor(() => expect(host.querySelector("button.opinion-write")).not.toBeNull());
    q<HTMLButtonElement>("button.opinion-write").click();
    q<HTMLTextAreaElement>(".opinion-text").value = "half a sentence";

    for (const failing of [false, true]) {
      fail = failing;
      q<HTMLButtonElement>("button.outcome-check").click();
      await vi.waitFor(() => expect(host.querySelector(".outcome-reading")).toBeNull());
      expect(q<HTMLTextAreaElement>(".opinion-text").value).toBe("half a sentence");
      expect(q(".opinion-form-slot").querySelector(".opinion-write-form")).not.toBeNull();
    }

    expect(q(".opinion-read-failed").textContent).toBe(t("outcome-send-unreachable"));
    // The earlier answer is still shown.
    expect(host.textContent).toContain(
      t("opinion-other-wrote", {
        name,
        exchange: exchangeName(HOME),
        date: formatUtcDate(day(400_000)),
      }),
    );
  });
});

describe("a closed deal", () => {
  let outcomeSlot: typeof slots.outcomeSlot;
  let readDealWatches: (agreements: string[]) => Promise<void>;

  beforeEach(async () => {
    vi.resetModules();
    ({ outcomeSlot } = await import("./outcome_slot"));
    ({ readDealWatches } = await import("./deal_watches"));
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  const note = (el: HTMLElement) => el.querySelector<HTMLElement>(".opinion-closed-note");
  const watch = (otherWrote: boolean) =>
    stubRpc({
      "exchange.deal-watches": () => ({
        watches: [
          {
            agreement: AGREEMENT,
            home_exchange: HOME,
            standing: { state: "sealed", other_wrote: otherWrote },
          },
        ],
      }),
    });

  it("says that the other party wrote, without saying what kind of thing", async () => {
    const calls = watch(true);
    await readDealWatches([AGREEMENT]);
    const el = outcomeSlot(INPUT);
    expect(note(el)?.textContent).toBe(t("opinion-closed-note"));
    expect(note(el)?.hidden).toBe(false);
    // The line comes from the watch alone.
    expect(calls.map((c) => c.method)).toEqual(["exchange.deal-watches"]);
  });

  it("hides the line while the part is open", async () => {
    watch(true);
    await readDealWatches([AGREEMENT]);
    const el = outcomeSlot(INPUT);
    el.querySelector<HTMLButtonElement>("button.outcome-open")!.click();
    expect(note(el)?.hidden).toBe(true);
    el.querySelector<HTMLButtonElement>("button.outcome-open")!.click();
    expect(note(el)?.hidden).toBe(false);
  });

  it("shows no line when the other party wrote nothing, or the read fails", async () => {
    watch(false);
    await readDealWatches([AGREEMENT]);
    expect(note(outcomeSlot(INPUT))).toBeNull();

    stubRpc({ "exchange.deal-watches": () => new RpcError(-32000, "gone", "Other") });
    await readDealWatches([AGREEMENT]);
    expect(note(outcomeSlot(INPUT))).toBeNull();
  });

  it("asks about at most as many deals as one read takes", async () => {
    const calls = watch(true);
    await readDealWatches(Array.from({ length: 101 }, (_, at) => `agreement-${at}`));
    expect(calls.map((c) => (c.params.agreements as string[]).length)).toEqual([100]);
  });

  it("asks nothing for a thread with no deal", async () => {
    const calls = watch(true);
    await readDealWatches([]);
    expect(calls).toEqual([]);
  });
});
