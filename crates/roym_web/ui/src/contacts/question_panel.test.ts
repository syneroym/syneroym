import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderRefusedCard } from "../cards/refused";
import { _resetForTest } from "../events";
import { activate, loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { OPEN_WORK } from "../screens/messages";
import { FakeFeedSource } from "../testing/fake-event-source";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import { CONTACT_REFUSALS } from "./refusals";
import type * as slots from "./question_slot";
import type { ContactQuestion, OfferedDeal, WaitingQuestion } from "./types";

await loadReputationTexts();

const ASKER = "did:key:zTheOneWhoAsks0000000000";
const SUBJECT = "did:key:zThePersonAskedAbout00000";
const HOME = "did:key:zHomeExchangeOfTheDeal00";
const NOW = Math.floor(Date.now() / 1000);

const AT_EXCHANGE: OfferedDeal = {
  agreement: "a1",
  formed_at_secs: NOW,
  state: "closed",
  opinion: { at: "at-exchange", home_exchange: HOME },
};
const KEPT: OfferedDeal = { agreement: "a2", formed_at_secs: NOW, opinion: { at: "kept" } };

const view = (more: Partial<ContactQuestion> = {}): ContactQuestion => ({
  asker_did: ASKER,
  question_id: "q1",
  subject_did: SUBJECT,
  expires_at_secs: NOW + 3600,
  state: "waiting",
  deals: [AT_EXCHANGE, KEPT],
  items: [],
  ...more,
});

const waiting = (more: Partial<WaitingQuestion> = {}): WaitingQuestion => ({
  asker_did: ASKER,
  question_id: "q1",
  subject_did: SUBJECT,
  state: "waiting",
  sent: 0,
  ...more,
});

const published = {
  state: "published",
  mine: { record_id: "o1", state: "checked" },
};

/// The node as the Hub sees it. `held` can change between two reads.
function node(extra: Record<string, Handler> = {}) {
  const held = { view: view(), questions: [waiting()] };
  const calls = stubRpc({
    "contacts.list": () => [{ person_did: ASKER, display_name: "Alice" }],
    "transaction.contact-questions": () => ({ questions: held.questions }),
    "transaction.contact-question": () => held.view,
    "exchange.read-opinion-state": () => published,
    "transaction.answer-contact": ({ item, of }) => {
      const noted = item as { kind: "deal" | "opinion"; agreement: string };
      const part = held.view.items.length + 1;
      held.view = view({
        state: "begun",
        of: of as number,
        items: [...held.view.items, { ...noted, part, sent: true }],
      });
      return { part, of, sent: true };
    },
    "transaction.decline-contact": () => {
      held.questions = [];
      held.view = view({ state: "declined" });
      return {};
    },
    ...extra,
  });
  return { held, calls };
}

/// The modules keep what is open while the page is open, so each test starts
/// with a fresh copy.
let slot: typeof slots;

beforeEach(async () => {
  vi.resetModules();
  slot = await import("./question_slot");
  await (await import("../i18n/i18n")).loadReputationTexts();
});

afterEach(() => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

const card = (standing: string, direction: "incoming" | "outgoing" = "incoming") => ({
  direction,
  issuer: ASKER,
  data: { question_id: "q1", expires_at_secs: NOW + 3600, subject_did: SUBJECT, standing },
});

async function openForm(): Promise<HTMLElement> {
  const host = slot.questionCardSlot(card("waiting"));
  document.body.appendChild(host);
  await vi.waitFor(() => expect(host.querySelector(".contact-choose")).not.toBeNull());
  host.querySelector<HTMLButtonElement>(".contact-choose")?.click();
  await vi.waitFor(() => expect(host.querySelector(".contact-deal")).not.toBeNull());
  return host;
}

const boxes = (host: HTMLElement, kind: "deal" | "opinion") =>
  [...host.querySelectorAll<HTMLInputElement>(`.contact-item-${kind} input`)];
const sendButton = (host: HTMLElement) =>
  host.querySelector<HTMLButtonElement>(".contact-send")!;
const answered = (calls: ReturnType<typeof node>["calls"]) =>
  calls.filter((c) => c.method === "transaction.answer-contact").map((c) => c.params);

describe("the form that answers a contact", () => {
  it("asks where an opinion stands when it is ticked, not when the form opens", async () => {
    const { calls } = node();
    const host = await openForm();
    const reads = () => calls.filter((c) => c.method === "exchange.read-opinion-state");
    expect(reads()).toHaveLength(0);
    expect(host.textContent).toContain(t("contact-question-keeps", { asker: "Alice" }));

    boxes(host, "opinion")[0].click();

    await vi.waitFor(() => expect(sendButton(host).disabled).toBe(false));
    expect(reads().map((c) => c.params)).toEqual([{ agreement: "a1", home_exchange: HOME }]);
    expect(boxes(host, "opinion")[0].checked).toBe(true);
  });

  it.each([
    ["is not published yet", { ...published, state: "sealed" }, "opinion-not-published"],
    [
      "was taken back",
      { state: "published", mine: { ...published.mine, withdrawal: {} } },
      "opinion-withdrawn",
    ],
    ["cannot be read", new Error("no answer"), "home-exchange-silent"],
  ])("does not let a person tick an opinion that %s", async (_, read, code) => {
    node({ "exchange.read-opinion-state": () => read });
    const host = await openForm();

    boxes(host, "opinion")[0].click();

    const words = t(CONTACT_REFUSALS.get(code)!);
    await vi.waitFor(() => expect(host.textContent).toContain(words));
    expect(boxes(host, "opinion")[0].checked).toBe(false);
    expect(sendButton(host).disabled).toBe(true);
  });

  it("sends the opinions first, each card with the number of cards", async () => {
    const { calls } = node();
    const host = await openForm();
    boxes(host, "deal")[0].click();
    boxes(host, "opinion")[1].click();

    sendButton(host).click();

    await vi.waitFor(() => expect(answered(calls)).toHaveLength(2));
    expect(answered(calls).map((p) => p.item)).toEqual([
      { kind: "opinion", agreement: "a2" },
      { kind: "deal", agreement: "a1" },
    ]);
    expect(answered(calls).map((p) => p.of)).toEqual([2, 2]);
    await vi.waitFor(() =>
      expect(host.textContent).toContain(t("contact-question-sent-opinion")),
    );
    expect(document.querySelector(OPEN_WORK)).toBeNull();
  });

  it("stops when the first card cannot be made", async () => {
    const { calls } = node({
      "transaction.answer-contact": () =>
        new RpcError(-32602, "answer-too-large", "Other", { code: "answer-too-large" }),
    });
    const host = await openForm();
    boxes(host, "deal")[0].click();
    boxes(host, "deal")[1].click();

    sendButton(host).click();

    await vi.waitFor(() =>
      expect(host.textContent).toContain(t("contact-refused-answer-too-large")),
    );
    expect(answered(calls)).toHaveLength(1);
  });

  it.each([
    ["one item", 1],
    ["the first of two items", 2],
  ])("says that a card did not go when the chat refuses %s", async (_, items) => {
    // The node forgets a refused card, so the question is as it was.
    const { calls } = node({
      "transaction.answer-contact": ({ of }) => ({ part: 1, of: of as number, sent: false }),
    });
    const host = await openForm();
    for (let i = 0; i < items; i++) boxes(host, "deal")[i].click();

    sendButton(host).click();

    await vi.waitFor(() =>
      expect(host.textContent).toContain(t("contact-question-did-not-go")),
    );
    await vi.waitFor(() => expect(sendButton(host).disabled).toBe(false));
    expect(answered(calls)).toHaveLength(1);
    expect(boxes(host, "deal").filter((box) => box.checked)).toHaveLength(items);
  });

  it("offers Send again for a card that may still arrive, and goes on", async () => {
    const { calls, held } = node({
      "transaction.answer-contact": ({ item, of }) => {
        const noted = item as { kind: "deal"; agreement: string };
        const part = held.view.items.length + 1;
        const sent = part > 1;
        held.view = view({
          state: "begun",
          of: of as number,
          items: [...held.view.items, { ...noted, part, sent }],
        });
        return { part, of, sent };
      },
    });
    const host = await openForm();
    boxes(host, "deal")[0].click();
    boxes(host, "deal")[1].click();

    sendButton(host).click();

    await vi.waitFor(() =>
      expect(host.textContent).toContain(t("contact-question-sent-deal")),
    );
    expect(answered(calls)).toHaveLength(2);
    expect(host.querySelector(".contact-send-again")).not.toBeNull();
    expect(host.textContent).not.toContain(t("contact-question-did-not-go"));
    expect(document.querySelector(OPEN_WORK)).toBeNull();
  });

  it("says why Send nothing failed", async () => {
    node({
      "transaction.decline-contact": () =>
        new RpcError(-32602, "question-closed", "Other", { code: "question-closed" }),
    });
    const host = await openForm();

    host.querySelector<HTMLButtonElement>(".contact-nothing")?.click();

    const words = t("contact-refused-question-closed");
    await vi.waitFor(() => expect(host.textContent).toContain(words));
    expect(sendButton(host)).not.toBeNull();
  });

  it("says why the question could not be read again", async () => {
    let reads = 0;
    const { held, calls } = node({
      "transaction.contact-question": () =>
        ++reads === 1
          ? held.view
          : new RpcError(-32602, "question-unknown", "Other", { code: "question-unknown" }),
    });
    const host = await openForm();
    boxes(host, "deal")[0].click();

    sendButton(host).click();

    const words = t("contact-refused-question-unknown");
    await vi.waitFor(() => expect(host.textContent).toContain(words));
    expect(answered(calls)).toHaveLength(1);
  });

  it("opens again after one part, and sends the card that failed again", async () => {
    const { calls, held } = node();
    held.view = view({
      state: "begun",
      of: 3,
      items: [
        { kind: "deal", agreement: "a1", part: 1, sent: true },
        { kind: "deal", agreement: "a2", part: 2, sent: false },
      ],
    });

    const host = await openForm();

    expect(host.textContent).toContain(t("contact-question-progress", { sent: "1", of: "3" }));
    expect(host.textContent).toContain(t("contact-question-sent-deal"));
    expect(host.textContent).toContain(t("contact-question-unsent-deal"));
    expect(host.textContent).not.toContain(t("contact-question-choose-all"));
    expect(host.querySelector(".contact-nothing")?.textContent).toBe(
      t("contact-question-nothing-more"),
    );

    host.querySelector<HTMLButtonElement>(".contact-send-again")?.click();

    await vi.waitFor(() => expect(answered(calls)).toHaveLength(1));
    expect(answered(calls)[0]).toMatchObject({ item: { kind: "deal", agreement: "a2" }, of: 3 });
  });

  it("lets a person tick no more cards than are left", async () => {
    const { held } = node();
    held.view = view({
      state: "begun",
      of: 2,
      items: [{ kind: "deal", agreement: "a1", part: 1, sent: true }],
    });
    const host = await openForm();

    boxes(host, "deal")[0].click();

    expect(boxes(host, "opinion").every((box) => box.disabled)).toBe(true);
  });

  it("keeps its ticks after the chat is drawn again", async () => {
    node();
    const first = await openForm();
    boxes(first, "deal")[0].click();
    expect(document.querySelector(OPEN_WORK)).not.toBeNull();
    first.remove();

    const again = slot.questionCardSlot(card("waiting"));
    document.body.appendChild(again);

    await vi.waitFor(() => expect(boxes(again, "deal")).toHaveLength(2));
    expect(boxes(again, "deal")[0].checked).toBe(true);
  });
});

describe("the notice about waiting questions", () => {
  beforeEach(() => {
    vi.stubGlobal("EventSource", FakeFeedSource);
  });
  afterEach(() => {
    _resetForTest();
  });

  async function notice(): Promise<HTMLElement> {
    const box = slot.questionNotice();
    document.body.appendChild(box);
    return box;
  }

  it("shows a question, also one with an answer that has begun", async () => {
    const { held } = node();
    held.questions = [waiting(), waiting({ question_id: "q2", state: "begun", of: 3, sent: 1 })];

    const box = await notice();

    await vi.waitFor(() =>
      expect(box.querySelectorAll(".contact-notice-entry")).toHaveLength(2),
    );
    expect(box.textContent).toContain("Alice asks you about");
    expect(box.textContent).toContain(t("contact-question-progress", { sent: "1", of: "3" }));
  });

  it("comes with a new card", async () => {
    const events = await import("../events");
    events.startFeed();
    const { held } = node();
    held.questions = [];
    const box = await notice();
    await vi.waitFor(() => expect(box.textContent).toBe(""));

    held.questions = [waiting()];
    const event = { kind: "transaction.card", subject: "conv_1" };
    FakeFeedSource.instance?.emit("change", JSON.stringify(event));

    await vi.waitFor(() => expect(box.querySelector(".contact-notice-entry")).not.toBeNull(), {
      timeout: 3000,
    });
    events._resetForTest();
  });

  it("goes away after Send nothing", async () => {
    node();
    const box = await notice();
    await vi.waitFor(() => expect(box.querySelector(".contact-choose")).not.toBeNull());
    box.querySelector<HTMLButtonElement>(".contact-choose")?.click();
    await vi.waitFor(() => expect(box.querySelector(".contact-nothing")).not.toBeNull());

    box.querySelector<HTMLButtonElement>(".contact-nothing")?.click();

    await vi.waitFor(() => expect(box.textContent).toBe(""));
  });
});

describe("the question card in a chat", () => {
  it.each([
    ["no-match", "contact-standing-no-match"],
    ["about-the-asker", "contact-standing-about-the-asker"],
    ["answered", "contact-standing-answered"],
    ["declined", "contact-standing-declined"],
    ["off", "contact-standing-off"],
    ["expired", "contact-standing-expired"],
    ["not-a-contact", "contact-standing-not-a-contact"],
    ["too-many", "contact-standing-too-many"],
  ])("says what became of a question that is %s", async (standing, id) => {
    node();
    const host = slot.questionCardSlot(card(standing));

    await vi.waitFor(() => expect(host.textContent).toContain(t(id)));
    expect(host.querySelector(".contact-choose")).toBeNull();
  });

  it("names the person to the one who asked, and offers no form", async () => {
    node();
    const host = slot.questionCardSlot(card("waiting", "outgoing"));

    await vi.waitFor(() => expect(host.textContent).toContain("About"));
    expect(host.querySelector(".contact-choose")).toBeNull();
  });

  it("says why a card from a backup is not checked", () => {
    const host = renderRefusedCard("reputation-question", 1, "contact-card-from-backup");

    expect(host.textContent).toContain(t("card-from-backup"));
    expect(host.textContent).not.toContain("contact-card-from-backup");
  });
});

describe("the refusals of a contact question", () => {
  const CODES = [
    "subject-is-owner",
    "contact-is-subject",
    "not-a-contact",
    "already-asked",
    "too-many-contacts",
    "too-many-questions",
    "question-unknown",
    "question-expired",
    "question-closed",
    "item-not-allowed",
    "bad-count",
    "opinion-not-published",
    "opinion-withdrawn",
    "home-exchange-silent",
    "answer-too-large",
  ];

  it.each(["en", "hi"])("all have words in %s", async (language) => {
    await activate(language);

    expect([...CONTACT_REFUSALS.keys()].sort()).toEqual([...CODES].sort());
    for (const id of CONTACT_REFUSALS.values()) expect(t(id)).not.toBe(id);

    await activate("en");
  });
});
