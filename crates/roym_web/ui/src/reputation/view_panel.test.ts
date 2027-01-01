import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as i18n from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AUTHOR, day, dealView, evidenceItem } from "../testing/evidence";
import { FakeFeedSource } from "../testing/fake-event-source";
import { opinionItem } from "../testing/opinion";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import type { ReadEvidenceItem, ReadOpinionItem } from "./types";
import type * as slots from "./view_slot";

const me = vi.hoisted(() => ({ did: "did:key:zReader" }));
vi.mock("../session/login", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  whoami: () => Promise.resolve({ person_did: me.did, auth: "delegated" }),
}));

const SUBJECT = AUTHOR;
const CONTACT = "did:key:zContact";
const totals = { records: 1, withdrawn: 0, with_not_received: 0 };

interface Node {
  sources?: string[];
  records?: Record<string, ReadEvidenceItem[] | Error>;
  opinions?: Record<string, ReadOpinionItem[]>;
  shown?: () => unknown;
  extra?: Record<string, Handler>;
}

function node(held: Node = {}) {
  return stubRpc({
    "exchange.sources": () => ({
      sources: (held.sources ?? ["did:key:zGuild"]).map((did) => ({ did })),
    }),
    "exchange.read-evidence": ({ exchange }) => {
      const records = held.records?.[exchange as string] ?? [];
      if (records instanceof Error) return records;
      const opinions = held.opinions?.[exchange as string] ?? [];
      return { records, totals, opinions };
    },
    "exchange.read-counterparty-sets": () => new RpcError(-32602, "source-unreachable", "Other"),
    "transaction.shown-records": () => held.shown?.() ?? { deals: [] },
    "transaction.asked-contacts": () => ({ questions: [] }),
    "contacts.list": () => [],
    ...held.extra,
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

/// The view opened, once every read of it has ended.
async function open(foundAt?: string, subject = SUBJECT): Promise<HTMLElement> {
  const slot = document.body.appendChild(viewSlot({ subject, place: "here", foundAt }));
  slot.querySelector<HTMLButtonElement>(".view-open")!.click();
  await settled(slot);
  return slot;
}

async function settled(slot: HTMLElement): Promise<void> {
  await vi.waitFor(() => {
    expect(slot.querySelector(".view-source, .view-no-exchange, .view-sources-retry")).not.toBeNull();
    expect(slot.querySelector(".evidence-list-reading")).toBeNull();
    expect(slot.querySelector(".view-shown-line, .view-shown-retry")).not.toBeNull();
  });
}

function listed(id: string, publisher: string, agreement: string): ReadEvidenceItem {
  const item = evidenceItem({ id });
  item.publisher_did = publisher;
  item.membership = { kind: "no-credential" };
  item.record!.view.deal.agreement = agreement;
  return item;
}

const shownDeal = (agreement: string, secs = day(1)) => {
  const view = dealView();
  view.deal.agreement = agreement;
  for (const receipt of view.records) receipt.issued_at_secs = secs;
  return { record_id: `shown-${agreement}`, view };
};

const answeredByContact = (contents: unknown[]) => ({
  "contacts.list": () => [
    { person_did: CONTACT, display_name: "Sam", conversation_address: "a", favourite: false },
  ],
  "transaction.asked-contacts": () => ({
    questions: [
      {
        question_id: "q1",
        contact_did: CONTACT,
        asked_at_secs: day(1),
        expires_at_secs: day(400),
        state: "sent",
        arrived: contents.length,
      },
    ],
  }),
  "transaction.contact-answers": () => ({
    question_id: "q1",
    contact_did: CONTACT,
    answers: contents.map((content, n) => ({ part: n + 1, received_at_secs: day(2), content })),
  }),
});

const opinionContent = {
  kind: "opinion",
  rating: 2,
  text: { lang: "en", text: "Good." },
  written_at_secs: day(2),
  view: dealView(),
};

describe("the view of one person", () => {
  it("has the three sources under their own headings, and the opinions below", async () => {
    node({ records: { "did:key:zGuild": [listed("r1", "did:key:zP", "a1")] },
      opinions: { "did:key:zGuild": [{ ...opinionItem(), author_did: "did:key:zQ" }] } });
    const slot = await open();

    expect(all(slot, ".view-column-heading")).toEqual([
      t("view-shown-heading"),
      t("view-contacts-heading"),
      t("view-published-heading"),
    ]);
    expect(all(slot, ".view-lookup-note")).toEqual([t("view-lookup-note")]);
    expect(slot.querySelector(".view-columns .opinion-card")).toBeNull();
    expect(slot.querySelectorAll(".view-opinions .opinion-card")).toHaveLength(1);
    expect(all(slot, ".view-publishers")).toEqual([t("view-publishers", { count: "2" })]);
  });

  it("keeps the opinion of a contact with that contact, after the deals", async () => {
    node({ extra: answeredByContact([opinionContent, { kind: "deal", view: dealView() }]) });
    const slot = await open();
    await vi.waitFor(() => expect(slot.querySelector(".contact-answer-group")).not.toBeNull());

    const group = slot.querySelector(".contact-answer-group")!;
    const kinds = [...group.children].map((e) => e.className);
    expect(kinds.indexOf("contact-answer-subheading")).toBeGreaterThan(1);
    expect(slot.querySelector(".view-opinions")!.textContent).toBe("");
  });

  it("counts the people of shown deals once, and a publisher of two things once", async () => {
    node({
      shown: () => ({ deals: [shownDeal("a1"), shownDeal("a2")] }),
      records: { "did:key:zGuild": [listed("r1", "did:key:zP", "a3")] },
      opinions: {
        "did:key:zGuild": [{ ...opinionItem(), author_did: "did:key:zP" }],
      },
    });
    const slot = await open();

    expect(all(slot, ".view-shown-others")).toEqual([t("view-shown-others", { count: "1" })]);
    expect(all(slot, ".view-publishers")).toEqual([t("view-publishers", { count: "1" })]);
  });

  it("says who stated the numbers and who chose the deals", async () => {
    const standing_card = {
      signed_at_secs: day(3),
      agreements: 4,
      distinct_counterparties: 3,
      outstanding: [{ currency: "INR", total_minor: 500 }],
    };
    node({ shown: () => ({ deals: [shownDeal("a1")], standing_card }) });
    const slot = await open();

    expect(all(slot, ".view-shown-stated")).toEqual([t("view-shown-stated")]);
    expect(all(slot, ".view-shown-total-note")).toEqual([t("view-total-note")]);
    expect(all(slot, ".view-shown-chosen")).toEqual([t("view-shown-chosen")]);
  });

  it("reads at most four exchanges, the one the person was found at first", async () => {
    const calls = node({ sources: ["did:key:zA", "did:key:zB", "did:key:zC", "did:key:zD"] });
    const slot = await open("did:key:zB");

    const read = calls.filter((c) => c.method === "exchange.read-evidence");
    expect(read.map((c) => c.params.exchange)).toEqual([
      "did:key:zB",
      "did:key:zA",
      "did:key:zC",
      "did:key:zD",
    ]);
    expect(slot.querySelectorAll(".view-source")).toHaveLength(4);
  });

  it("shows a failed read in its own part only", async () => {
    node({
      sources: ["did:key:zA", "did:key:zB"],
      records: {
        "did:key:zA": new RpcError(-32602, "source-unreachable", "Other"),
        "did:key:zB": [listed("r1", "did:key:zP", "a1")],
      },
    });
    const slot = await open();

    const parts = [...slot.querySelectorAll(".view-source")];
    expect(parts[0].querySelector(".evidence-list-error")).not.toBeNull();
    expect(parts[0].querySelector(".evidence-list-retry")).not.toBeNull();
    expect(parts[1].querySelector(".evidence-list-error")).toBeNull();
    expect(parts[1].querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(all(slot, ".view-warning-incomplete")).toEqual([t("view-warn-incomplete")]);
  });

  it("shows a record that two exchanges list once", async () => {
    const item = listed("r1", "did:key:zP", "a1");
    node({
      sources: ["did:key:zA", "did:key:zB"],
      records: { "did:key:zA": [item], "did:key:zB": [item] },
    });
    const slot = await open();

    expect(slot.querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(all(slot, ".evidence-list-twice")).toEqual([t("view-already-shown")]);
  });

  it("keeps the view over a redraw and reads no exchange again", async () => {
    const calls = node({ records: { "did:key:zGuild": [listed("r1", "did:key:zP", "a1")] } });
    await open();
    document.body.replaceChildren();

    const slot = document.body.appendChild(viewSlot({ subject: SUBJECT, place: "here" }));
    await settled(slot);

    expect(slot.querySelectorAll(".evidence-record")).toHaveLength(1);
    expect(calls.filter((c) => c.method === "exchange.read-evidence")).toHaveLength(1);
  });

  it("reads what the person shows again when a card arrives", async () => {
    vi.stubGlobal("EventSource", FakeFeedSource);
    const events = await import("../events");
    events.startFeed();
    const deals = [shownDeal("a1")];
    node({ shown: () => ({ deals: [...deals] }) });
    const slot = await open();

    deals.push(shownDeal("a2"));
    FakeFeedSource.instance?.emit(
      "change",
      JSON.stringify({ kind: "transaction.card", subject: "conv_1" }),
    );

    await vi.waitFor(() => expect(slot.querySelectorAll(".view-shown-deal")).toHaveLength(2));
    events.closeFeed();
  });

  it("has nothing to open for the reader themself", async () => {
    node();
    const slot = document.body.appendChild(viewSlot({ subject: me.did, place: "here" }));
    await vi.waitFor(() => expect(slot.querySelector(".view-open")).toBeNull());
  });
});

describe("the warnings of the view", () => {
  const warnings = (slot: HTMLElement) => all(slot, ".view-warning");

  it("warns when nobody whom the reader trusts stands behind what was read", async () => {
    node({ records: { "did:key:zGuild": [listed("r1", "did:key:zP", "a1")] } });
    const slot = await open();

    await vi.waitFor(() => expect(warnings(slot)).toEqual([t("view-warn-nobody")]));
  });

  it("does not warn when a contact showed a deal", async () => {
    node({ extra: answeredByContact([{ kind: "deal", view: dealView() }]) });
    const slot = await open();
    await vi.waitFor(() => expect(slot.querySelector(".contact-answer-card")).not.toBeNull());

    expect(warnings(slot)).toEqual([]);
  });

  it("says that many deals were made with one person on one day, over two sources", async () => {
    const deals = [1, 2, 3].map((n) => shownDeal(`a${n}`, day(1) + n));
    const records = [4, 5, 6].map((n) => {
      const item = listed(`r${n}`, "did:key:zP", `a${n}`);
      item.record!.view = shownDeal(`a${n}`, day(1) + n).view;
      return item;
    });
    node({ shown: () => ({ deals }), records: { "did:key:zGuild": records } });
    const slot = await open();

    await vi.waitFor(() => expect(warnings(slot)).toContain(t("view-warn-many-in-day")));
  });

  it("says when the closed group could not be checked", async () => {
    const records = [1, 2, 3, 4, 5].map((n) => listed(`r${n}`, `did:key:zP${n}`, `a${n}`));
    node({ records: { "did:key:zGuild": records } });
    const slot = await open();

    await vi.waitFor(() =>
      expect(all(slot, ".view-closed-group")).toEqual([t("view-closed-group-failed")]),
    );
  });

  it("says that the exchange's list makes a closed group", async () => {
    const publishers = [1, 2, 3, 4, 5].map((n) => `did:key:zP${n}`);
    const records = publishers.map((did, n) => listed(`r${n}`, did, `a${n}`));
    node({
      records: { "did:key:zGuild": records },
      extra: {
        "exchange.read-counterparty-sets": () => ({
          sets: publishers.map((did) => ({
            did,
            counterparties: [SUBJECT, ...publishers.filter((p) => p !== did)],
          })),
        }),
      },
    });
    const slot = await open();

    await vi.waitFor(() =>
      expect(all(slot, ".view-closed-group")).toEqual([
        t("view-closed-group", { inside: "5", counted: "5" }),
      ]),
    );
  });
});

/// A read of an exchange that the test answers when it wants to.
function held<T>() {
  let answer!: (value: T) => void;
  const promise = new Promise<T>((resolve) => {
    answer = resolve;
  });
  return { promise, answer };
}

const callsOf = (calls: { method: string }[], method: string) =>
  calls.filter((c) => c.method === method).length;

const press = (root: ParentNode, selector: string) =>
  root.querySelector<HTMLButtonElement>(selector)!.click();

const five = () => [1, 2, 3, 4, 5].map((n) => listed(`r${n}`, `did:key:zP${n}`, `a${n}`));

const closedGroupSets = () => {
  const publishers = [1, 2, 3, 4, 5].map((n) => `did:key:zP${n}`);
  return {
    sets: publishers.map((did) => ({
      did,
      counterparties: [SUBJECT, ...publishers.filter((p) => p !== did)],
    })),
  };
};

const groupWords = () => t("view-closed-group", { inside: "5", counted: "5" });

describe("who the view is about", () => {
  const signerName = {
    "contacts.list": () => [{ person_did: SUBJECT, display_name: "Ravi" }],
  };

  it("names the person, and says nothing about a sender away from a card", async () => {
    node({ extra: signerName });
    const slot = await open();

    await vi.waitFor(() =>
      expect(all(slot, ".view-subject")).toEqual([t("view-about", { name: "Ravi" })]),
    );
    expect(slot.querySelector(".shown-sender-unchecked")).toBeNull();
  });

  it("says under a shown card that the sender may not be this person", async () => {
    node({ extra: signerName });
    const target = { subject: SUBJECT, place: "card:m1", sender: "unchecked" as const };
    const slot = document.body.appendChild(viewSlot(target));
    press(slot, ".view-open");
    await settled(slot);

    expect(all(slot, ".shown-sender-unchecked")).toEqual([t("shown-sender-unchecked")]);
  });
});

describe("the closed group after the first read", () => {
  it("is asked after a retry of the exchange", async () => {
    let failing = true;
    const calls = node({
      extra: {
        "exchange.read-evidence": () =>
          failing
            ? new RpcError(-32602, "source-unreachable", "Other")
            : { records: five(), totals, opinions: [] },
        "exchange.read-counterparty-sets": closedGroupSets,
      },
    });
    const slot = await open();
    failing = false;
    press(slot, ".evidence-list-retry");

    await vi.waitFor(() => expect(all(slot, ".view-closed-group")).toEqual([groupWords()]));
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(1);
  });

  it("is asked when more records bring enough publishers", async () => {
    const calls = node({
      extra: {
        "exchange.read-evidence": ({ cursor }) =>
          cursor
            ? { records: five().slice(4), totals, opinions: [] }
            : { records: five().slice(0, 4), totals, opinions: [], next_cursor: "p2" },
        "exchange.read-counterparty-sets": closedGroupSets,
      },
    });
    const slot = await open();
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(0);
    press(slot, ".evidence-list-more");

    await vi.waitFor(() => expect(all(slot, ".view-closed-group")).toEqual([groupWords()]));
  });

  it("reaches a view that was drawn again while the exchange was asked", async () => {
    const asked = held<unknown>();
    const calls = node({
      records: { "did:key:zGuild": five() },
      extra: { "exchange.read-counterparty-sets": () => asked.promise },
    });
    await open();
    await vi.waitFor(() => expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(1));

    document.body.replaceChildren();
    const slot = document.body.appendChild(viewSlot({ subject: SUBJECT, place: "here" }));
    await settled(slot);
    asked.answer(closedGroupSets());

    await vi.waitFor(() => expect(all(slot, ".view-closed-group")).toEqual([groupWords()]));
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(1);
  });

  it("can be asked again after it failed, and only by the person", async () => {
    let failing = true;
    const calls = node({
      records: { "did:key:zGuild": five() },
      extra: {
        "exchange.read-counterparty-sets": () =>
          failing ? new RpcError(-32602, "source-unreachable", "Other") : closedGroupSets(),
      },
    });
    const slot = await open();
    await vi.waitFor(() =>
      expect(all(slot, ".view-closed-group")).toEqual([t("view-closed-group-failed")]),
    );
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(1);
    failing = false;
    press(slot, ".view-closed-group-retry");

    await vi.waitFor(() => expect(all(slot, ".view-closed-group")).toEqual([groupWords()]));
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(2);
  });
});

describe("closing and opening", () => {
  it("reads the exchanges again after the person closed the view", async () => {
    const calls = node();
    const slot = await open();

    press(slot, ".view-open");
    await new Promise((r) => setTimeout(r, 0));
    press(slot, ".view-open");
    await settled(slot);

    expect(callsOf(calls, "exchange.read-evidence")).toBe(2);
  });

  it("opens each place for itself, also two places of one person", async () => {
    const calls = node();
    const places = ["card:m1", "card:m2", "deal:a1"];
    const draw = () =>
      places.map((place) => document.body.appendChild(viewSlot({ subject: SUBJECT, place })));
    const [first, second] = draw();
    press(first, ".view-open");
    await settled(first);

    press(second, ".view-open");
    await settled(second);
    expect(first.querySelector(".view-panel")).not.toBeNull();

    document.body.replaceChildren();
    const before = callsOf(calls, "transaction.shown-records");
    const [again, secondAgain, third] = draw();
    await settled(again);
    await settled(secondAgain);

    expect(third.querySelector(".view-panel")).toBeNull();
    expect(callsOf(calls, "transaction.shown-records")).toBe(before + 2);
  });

  it("asks no further exchange once the view is closed", async () => {
    const first = held<unknown>();
    const calls = node({
      sources: ["did:key:zA", "did:key:zB", "did:key:zC"],
      extra: {
        "exchange.read-evidence": () => first.promise,
        "exchange.read-counterparty-sets": closedGroupSets,
      },
    });
    const slot = document.body.appendChild(viewSlot({ subject: SUBJECT, place: "here" }));
    press(slot, ".view-open");
    await vi.waitFor(() => expect(callsOf(calls, "exchange.read-evidence")).toBe(1));

    press(slot, ".view-open");
    first.answer({ records: five(), totals, opinions: [] });
    await new Promise((r) => setTimeout(r, 20));

    expect(callsOf(calls, "exchange.read-evidence")).toBe(1);
    expect(callsOf(calls, "exchange.read-counterparty-sets")).toBe(0);
  });
});

describe("many deals in one day", () => {
  it("counts the deal of an opinion too", async () => {
    const deals = [1, 2, 3].map((n) => shownDeal(`a${n}`, day(1) + n));
    const records = [4, 5].map((n) => {
      const item = listed(`r${n}`, "did:key:zP", `a${n}`);
      item.record!.view = shownDeal(`a${n}`, day(1) + n).view;
      return item;
    });
    const opinion = { ...opinionItem(), author_did: "did:key:zQ" };
    opinion.opinion!.view = shownDeal("a6", day(1) + 6).view;
    node({
      shown: () => ({ deals }),
      records: { "did:key:zGuild": records },
      opinions: { "did:key:zGuild": [opinion] },
    });
    const slot = await open();

    await vi.waitFor(() =>
      expect(all(slot, ".view-warning")).toContain(t("view-warn-many-in-day")),
    );
  });
});
