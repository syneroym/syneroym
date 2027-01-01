import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shortAddress } from "../groups/words";
import type * as i18n from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AUTHOR, evidenceItem, uncheckedItem } from "../testing/evidence";
import { opinionItem } from "../testing/opinion";
import { stubRpc } from "../testing/stub-rpc";
import type { ReadEvidenceItem, ReadEvidenceOutput, ReadEvidencePart } from "./types";
import type * as slots from "./view_slot";

const me = vi.hoisted(() => ({ did: "did:key:zReader" }));
vi.mock("../session/login", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  whoami: () => Promise.resolve({ person_did: me.did, auth: "delegated" }),
}));

const GUILD = "did:key:zGuild";
const MARKET = "did:key:zMarket";
const NEAR = "did:key:zNearFriend";
const FAR = "did:key:zFarFriend";
const totals = { records: 1, withdrawn: 0, with_not_received: 0 };
const friendTotals = { records: 3, withdrawn: 0, with_not_received: 1 };

function listed(id: string, agreement: string, publisher = "did:key:zP"): ReadEvidenceItem {
  const item = evidenceItem({ id });
  item.publisher_did = publisher;
  item.membership = { kind: "no-credential" };
  item.record!.view.deal.agreement = agreement;
  return item;
}

const ok = (source: string, more: Partial<ReadEvidencePart> = {}): ReadEvidencePart => ({
  source,
  outcome: "ok",
  records: [],
  totals,
  ...more,
});

/// What each exchange answers. An answer comes after some milliseconds, as a
/// node's does.
function node(answers: Record<string, Partial<ReadEvidenceOutput> | RpcError>) {
  return stubRpc({
    "exchange.sources": () => ({ sources: [{ did: GUILD }, { did: MARKET }] }),
    "exchange.read-evidence": async ({ exchange }) => {
      await new Promise((r) => setTimeout(r, 5));
      const answer = answers[exchange as string];
      return answer instanceof RpcError ? answer : { records: [], totals, ...answer };
    },
    "exchange.read-counterparty-sets": () => new RpcError(-32602, "source-unreachable", "Other"),
    "transaction.shown-records": () => ({ deals: [] }),
    "transaction.asked-contacts": () => ({ questions: [] }),
    "contacts.list": () => [],
  });
}

let viewSlot: typeof slots.viewSlot;
let t: typeof i18n.t;

beforeEach(async () => {
  vi.resetModules();
  ({ viewSlot } = await import("./view_slot"));
  // The fresh modules have their own copy of the texts.
  const fresh = await import("../i18n/i18n");
  t = fresh.t;
  await fresh.loadReputationTexts();
});

afterEach(() => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

const all = (root: ParentNode, selector: string) =>
  [...root.querySelectorAll(selector)].map((e) => e.textContent);

async function settled(slot: HTMLElement): Promise<void> {
  await vi.waitFor(() => {
    expect(slot.querySelector(".view-source")).not.toBeNull();
    expect(slot.querySelector(".evidence-list-reading")).toBeNull();
    expect(slot.querySelector(".view-shown-line, .view-shown-retry")).not.toBeNull();
  });
}

function opened(place = "here"): HTMLElement {
  const slot = document.body.appendChild(viewSlot({ subject: AUTHOR, place }));
  slot.querySelector<HTMLButtonElement>(".view-open")!.click();
  return slot;
}

async function open(): Promise<HTMLElement> {
  const slot = opened();
  await settled(slot);
  return slot;
}

const box = (slot: HTMLElement, friend: string) =>
  slot.querySelector<HTMLElement>(`.view-friend[data-source="${friend}"]`)!;

const boxes = (slot: HTMLElement) =>
  [...slot.querySelectorAll<HTMLElement>(".view-friend")].map((e) => e.dataset.source);

describe("the friends of an exchange", () => {
  it("have a box each with their own totals, and none without an answer", async () => {
    const calls = node({
      [GUILD]: {
        records: [listed("r1", "a1")],
        parts: [
          ok(NEAR, { records: [listed("r2", "a2")], totals: friendTotals }),
          { source: FAR, outcome: "timed-out" },
        ],
      },
    });
    const slot = await open();

    expect(boxes(slot)).toEqual([NEAR, FAR]);
    const near = box(slot, NEAR);
    expect(near.querySelector(".view-friend-name")!.textContent).toBe(
      t("view-friend-heading", { name: shortAddress(NEAR) }),
    );
    expect(all(near, ".evidence-list-totals")).toEqual([
      t("evidence-list-totals", { records: "3", withdrawn: "0", disputed: "1" }),
    ]);
    expect(all(near, ".view-friend-no-group-check")).toEqual([t("view-friend-no-group-check")]);
    expect(near.querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(near.querySelector(".view-friend-read")).toBeNull();

    const far = box(slot, FAR);
    expect(far.querySelector(".evidence-list-totals")).toBeNull();
    expect(all(far, ".view-friend-no-answer")).toEqual([
      t("view-friend-no-answer", { reason: t("exchanges-source-error-timed-out") }),
    ]);
    expect(far.querySelector(".view-friend-read")).not.toBeNull();

    // The exchange's own total has nothing of the friend's in it.
    const own = slot.querySelector(".view-source > .evidence-list-totals")!.textContent;
    expect(own).toBe(t("evidence-list-totals", { records: "1", withdrawn: "0", disputed: "0" }));
    const reads = calls.filter((c) => c.method === "exchange.read-evidence");
    expect(reads.map((c) => c.params.hops)).toEqual([1, 1]);
  });

  it("show a record that the exchange lists only once", async () => {
    node({
      [GUILD]: {
        records: [listed("r1", "a1")],
        parts: [ok(NEAR, { records: [listed("r1", "a1")] })],
      },
    });
    const slot = await open();

    expect(slot.querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(all(box(slot, NEAR), ".evidence-list-twice")).toEqual([t("view-already-shown")]);
  });

  it("have one box for a friend of two exchanges, which names both", async () => {
    node({
      [GUILD]: { parts: [{ source: NEAR, outcome: "timed-out" }] },
      [MARKET]: { parts: [ok(NEAR, { records: [listed("r2", "a2")] })] },
    });
    const slot = await open();

    expect(boxes(slot)).toEqual([NEAR]);
    const near = box(slot, NEAR);
    expect(near.querySelector(".view-friend-no-answer")).toBeNull();
    expect(near.querySelectorAll(".evidence-record")).toHaveLength(1);
    const names = [GUILD, MARKET].map((did) => shortAddress(did)).join(", ");
    expect(all(near, ".view-friend-asked-by")).toEqual([t("view-friend-asked-by", { names })]);
  });

  it("give no box for an exchange that is read directly, also before its read", async () => {
    let answerMarket = () => {};
    const market = new Promise<void>((done) => (answerMarket = done));
    stubRpc({
      "exchange.sources": () => ({ sources: [{ did: GUILD }, { did: MARKET }] }),
      "exchange.read-evidence": async ({ exchange }) => {
        if (exchange === MARKET) await market;
        const parts = [ok(MARKET, { records: [listed("r2", "a2")] })];
        return { records: [], totals, ...(exchange === GUILD ? { parts } : {}) };
      },
      "transaction.shown-records": () => ({ deals: [] }),
      "transaction.asked-contacts": () => ({ questions: [] }),
      "contacts.list": () => [],
    });
    const slot = opened();
    await vi.waitFor(() =>
      expect(slot.querySelector(".view-source .evidence-list-totals")).not.toBeNull(),
    );

    expect(boxes(slot)).toEqual([]);
    answerMarket();
    await settled(slot);
    expect(boxes(slot)).toEqual([]);
  });

  it.each([
    ["a part that was cut", ok(NEAR, { truncated: true })],
    ["no answer", { source: NEAR, outcome: "unreadable" } as ReadEvidencePart],
    ["a record that was not checked", ok(NEAR, { records: [uncheckedItem({ id: "r3" })] })],
  ])("are read directly after %s, when the person asks", async (_, part) => {
    const calls = node({
      [GUILD]: { parts: [part] },
      [NEAR]: { records: [listed("r9", "a9")], totals: friendTotals },
    });
    const slot = await open();
    const toNear = () => calls.filter((c) => c.params.exchange === NEAR);
    expect(toNear()).toEqual([]);

    box(slot, NEAR).querySelector<HTMLButtonElement>(".view-friend-read")!.click();
    await vi.waitFor(() =>
      expect(box(slot, NEAR).querySelector('[data-record-id="r9"]')).not.toBeNull(),
    );

    expect(toNear().map((c) => c.params)).toEqual([{ exchange: NEAR, subject_did: AUTHOR }]);
    expect(box(slot, NEAR).querySelector(".view-friend-read")).toBeNull();
    expect(all(box(slot, NEAR), ".evidence-list-totals")).toEqual([
      t("evidence-list-totals", { records: "3", withdrawn: "0", disputed: "1" }),
    ]);
    expect(all(box(slot, NEAR), ".view-friend-no-group-check")).toEqual([
      t("view-friend-no-group-check"),
    ]);
  });

  it("keep the records of a part when the direct read fails", async () => {
    const calls = node({
      [GUILD]: { parts: [ok(NEAR, { records: [listed("r2", "a2")], truncated: true })] },
      [MARKET]: { records: [listed("r2", "a2")] },
      [NEAR]: new RpcError(-32602, "source-unreachable", "Other"),
    });
    const slot = await open();

    box(slot, NEAR).querySelector<HTMLButtonElement>(".view-friend-read")!.click();
    await vi.waitFor(() =>
      expect(box(slot, NEAR).querySelector(".evidence-list-error")).not.toBeNull(),
    );

    expect(box(slot, NEAR).querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(box(slot, NEAR).querySelector(".view-friend-read")).toBeNull();
    box(slot, NEAR).querySelector<HTMLButtonElement>(".evidence-list-retry")!.click();
    await vi.waitFor(() =>
      expect(calls.filter((c) => c.params.exchange === NEAR)).toHaveLength(2),
    );
    expect(box(slot, NEAR).querySelectorAll(".evidence-record")).toHaveLength(1);
  });

  it("share one direct read between two places", async () => {
    const calls = node({
      [GUILD]: { parts: [ok(NEAR, { truncated: true })] },
      [NEAR]: { records: [listed("r9", "a9")] },
    });
    const first = await open();
    const second = opened("there");
    await settled(second);

    box(first, NEAR).querySelector<HTMLButtonElement>(".view-friend-read")!.click();
    for (const slot of [first, second]) {
      await vi.waitFor(() =>
        expect(box(slot, NEAR).querySelector('[data-record-id="r9"]')).not.toBeNull(),
      );
    }
    expect(calls.filter((c) => c.params.exchange === NEAR)).toHaveLength(1);
  });

  it("say that an answer without its text exists, and not that there is none", async () => {
    const item = listed("r2", "a2");
    item.response = {
      record_id: "response-1",
      received_at_secs: 1,
      for_record_id: item.record_id,
      state: "not-checked",
    };
    node({ [GUILD]: { parts: [ok(NEAR, { records: [item], truncated: true })] } });
    const slot = await open();

    const near = box(slot, NEAR);
    expect(all(near, ".evidence-record-line-answer-unread")).toEqual([
      t("record-answer-unread", { name: shortAddress(NEAR) }),
    ]);
    expect(near.querySelector(".evidence-record-line-no-answer")).toBeNull();
  });

  it("count for the trust warning when the reader's own opinion is there", async () => {
    node({ [GUILD]: { records: [listed("r1", "a1")], parts: [ok(NEAR)] } });
    expect((await open()).querySelector(".view-warning-nobody")).not.toBeNull();

    document.body.replaceChildren();
    vi.resetModules();
    ({ viewSlot } = await import("./view_slot"));
    await (await import("../i18n/i18n")).loadReputationTexts();
    const mine = { ...opinionItem(), author_did: me.did };
    node({ [GUILD]: { records: [listed("r1", "a1")], parts: [ok(NEAR, { opinions: [mine] })] } });

    expect((await open()).querySelector(".view-warning-nobody")).toBeNull();
  });
});
