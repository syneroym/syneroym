import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { _resetForTest } from "../events";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { OPEN_WORK } from "../screens/messages";
import { AUTHOR, BUYER, dealView } from "../testing/evidence";
import { FakeFeedSource } from "../testing/fake-event-source";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import type * as panels from "./ask_panel";
import type { AskedQuestion, ContactAnswer, ContactRow } from "./types";

await loadReputationTexts();

/// The person asked about wrote the quote of each deal that a contact shows.
const SUBJECT = AUTHOR;
const BOB = BUYER;
const NOW = Math.floor(Date.now() / 1000);

const contact = (did: string, name: string, favourite = false): ContactRow => ({
  person_did: did,
  display_name: name,
  conversation_address: `${did}-address`,
  favourite,
});

const question = (contact_did: string, more: Partial<AskedQuestion> = {}): AskedQuestion => ({
  question_id: `q-${contact_did}`,
  contact_did,
  asked_at_secs: NOW,
  expires_at_secs: NOW + 3600,
  state: "sent",
  arrived: 0,
  ...more,
});

const opinion = (part: number, words: string): ContactAnswer => ({
  part,
  received_at_secs: NOW,
  content: {
    kind: "opinion",
    rating: 2,
    text: { lang: "en", text: words },
    written_at_secs: NOW,
    view: dealView(),
  },
});

/// The node as the panel sees it. `questions` and `answers` can change between
/// two reads.
function node(contacts: ContactRow[], extra: Record<string, Handler> = {}) {
  const held = {
    questions: [] as AskedQuestion[],
    answers: new Map<string, ContactAnswer[]>(),
  };
  const calls = stubRpc({
    "contacts.list": () => contacts,
    "transaction.asked-contacts": () => ({ questions: held.questions }),
    "transaction.contact-answers": ({ question_id }) => ({
      question_id,
      answers: held.answers.get(question_id as string) ?? [],
    }),
    "transaction.ask-contact": ({ contact_did }) => {
      held.questions = [...held.questions, question(contact_did as string)];
      return { question_id: `q-${contact_did}`, state: "sent", expires_at_secs: NOW + 3600 };
    },
    ...extra,
  });
  return { held, calls };
}

/// The module keeps what was ticked while the page is open, so each test starts
/// with a fresh copy.
let renderAskPanel: typeof panels.renderAskPanel;

beforeEach(async () => {
  vi.resetModules();
  ({ renderAskPanel } = await import("./ask_panel"));
  // The fresh copy of the modules has its own copy of the texts.
  await (await import("../i18n/i18n")).loadReputationTexts();
});

afterEach(() => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

function drawn(subject = SUBJECT): HTMLElement {
  const host = document.body.appendChild(document.createElement("div"));
  renderAskPanel(host, subject);
  return host;
}

async function open(subject = SUBJECT): Promise<HTMLElement> {
  const slot = drawn(subject);
  await vi.waitFor(() => expect(slot.querySelector(".ask-contact")).not.toBeNull());
  return slot;
}

const names = (slot: HTMLElement) =>
  [...slot.querySelectorAll(".ask-contact-name")].map((el) => el.textContent);
const boxes = (slot: HTMLElement) =>
  [...slot.querySelectorAll<HTMLInputElement>(".ask-contact input")];
const statuses = (slot: HTMLElement) =>
  [...slot.querySelectorAll(".ask-contact-status")].map((el) => el.textContent);
const send = (slot: HTMLElement) => slot.querySelector<HTMLButtonElement>(".ask-send")!;

describe("the list of contacts to ask", () => {
  it("has the favourites first, and not the person asked about", async () => {
    node([
      contact("did:key:zCarol", "Carol"),
      contact(SUBJECT, "The subject"),
      contact("did:key:zZed", "Zed", true),
      contact("did:key:zAmy", "Amy"),
      { ...contact("did:key:zNoAddress", "Nobody"), conversation_address: "" },
    ]);

    const slot = await open();

    expect(names(slot)).toEqual(["Zed ★", "Amy", "Carol"]);
    expect(slot.textContent).toContain(t("contact-ask-warning"));
  });

  it("lets a person tick 20 at most", async () => {
    node(Array.from({ length: 23 }, (_, at) => contact(`did:key:z${at}`, `C${100 + at}`)));
    const slot = await open();

    for (const box of boxes(slot).slice(0, 20)) box.click();

    expect(boxes(slot).filter((box) => box.disabled)).toHaveLength(3);
    expect(slot.querySelector<HTMLElement>(".ask-limit")?.hidden).toBe(false);
  });

  it("asks one after another, and a refusal stops no other question", async () => {
    const { calls, held } = node([contact("did:key:zAmy", "Amy"), contact(BOB, "Bob")], {
      "transaction.ask-contact": ({ contact_did }) => {
        if (contact_did === "did:key:zAmy") {
          return new RpcError(-32602, "too-many-questions", "Other", {
            code: "too-many-questions",
          });
        }
        held.questions = [question(BOB)];
        return { question_id: "q", state: "sent", expires_at_secs: NOW + 3600 };
      },
    });
    const slot = await open();
    for (const box of boxes(slot)) box.click();
    expect(document.querySelector(OPEN_WORK)).not.toBeNull();

    send(slot).click();

    await vi.waitFor(() => expect(statuses(slot)[1]).toBe(t("contact-ask-waiting")));
    expect(statuses(slot)[0]).toBe(t("contact-refused-too-many-questions"));
    expect(calls.filter((c) => c.method === "transaction.ask-contact")).toHaveLength(2);
    expect(boxes(slot)[1].disabled).toBe(true);
    await vi.waitFor(() => expect(document.querySelector(OPEN_WORK)).toBeNull());
  });

  it("keeps its ticks after the screen is drawn again", async () => {
    node([contact(BOB, "Bob")]);
    const slot = await open();
    boxes(slot)[0].click();
    slot.remove();

    const again = drawn();

    await vi.waitFor(() => expect(boxes(again)).toHaveLength(1));
    await vi.waitFor(() => expect(boxes(again)[0].checked).toBe(true));
  });
});

describe("what the contacts showed", () => {
  it("counts contacts and never cards", async () => {
    const contacts = ["Bob", "Carol", "Dan", "Eve", "Fay"].map((name) =>
      contact(name === "Bob" ? BOB : `did:key:z${name}`, name),
    );
    const { held } = node(contacts);
    held.questions = contacts.map((c) =>
      question(c.person_did, c.person_did === BOB ? { of: 3, arrived: 3 } : {}),
    );
    held.questions[1] = question("did:key:zCarol", { of: 1, arrived: 1 });
    held.answers.set(`q-${BOB}`, [opinion(1, "Good work"), opinion(2, "B"), opinion(3, "C")]);
    held.answers.set("q-did:key:zCarol", [opinion(1, "Fine")]);

    const slot = await open();

    await vi.waitFor(() => expect(slot.querySelector(".contact-answer-card")).not.toBeNull());
    expect(slot.querySelector(".contact-ask-count")?.textContent).toBe(
      t("contact-ask-count", { answered: "2", asked: "5" }),
    );
    expect(slot.textContent).toContain(t("contact-answer-from", { name: "Bob" }));
    expect(slot.textContent).toContain("Good work");
    expect(slot.querySelector(".contact-answer-parts")).toBeNull();
  });

  it("names who gave each thing, and says how many parts arrived", async () => {
    const { held } = node([contact(BOB, "Bob")]);
    held.questions = [question(BOB, { of: 2, arrived: 1 })];
    held.answers.set(`q-${BOB}`, [
      { part: 1, received_at_secs: NOW, content: { kind: "deal", view: dealView() } },
    ]);

    const slot = await open();

    await vi.waitFor(() => expect(slot.querySelector(".contact-answer-card")).not.toBeNull());
    expect(slot.querySelector(".evidence-record-heading")?.textContent).toContain("other person");
    expect(slot.querySelector(".contact-answer-parts")?.textContent).toBe(
      t("contact-answer-parts", { arrived: "1", of: "2" }),
    );
  });

  it("says that no answer says nothing about the person", async () => {
    const { held } = node([contact(BOB, "Bob"), contact("did:key:zCarol", "Carol")]);
    held.questions = [
      question(BOB),
      question("did:key:zCarol", { expires_at_secs: NOW - 1 }),
    ];

    const slot = await open();

    await vi.waitFor(() =>
      expect(statuses(slot)).toEqual([t("contact-ask-waiting"), t("contact-ask-no-answer")]),
    );
    expect(slot.textContent).not.toMatch(/no deal|declined/i);
    expect(boxes(slot).map((box) => box.disabled)).toEqual([true, false]);
  });

  it("does not say No answer after a restore lost one, and lets the person ask again", async () => {
    const { held } = node([contact(BOB, "Bob")]);
    held.questions = [question(BOB, { of: 1, arrived: 1 })];

    const slot = await open();

    await vi.waitFor(() =>
      expect(slot.textContent).toContain(t("contact-answer-lost", { name: "Bob" })),
    );
    expect(slot.textContent).not.toContain("No answer");
    expect(statuses(slot)).toEqual([t("contact-ask-answered")]);
    expect(boxes(slot)[0].disabled).toBe(false);
  });
});

describe("a new card", () => {
  beforeEach(() => {
    vi.stubGlobal("EventSource", FakeFeedSource);
  });
  afterEach(() => {
    _resetForTest();
  });

  it.each([
    ["its own event", ["transaction.card"]],
    ["events of one chat that are joined", ["transaction.card", "conversation.message"]],
  ])("shows a new answer after %s", async (_, kinds) => {
    // The fresh modules of this test have their own feed.
    const events = await import("../events");
    events.startFeed();
    const { held } = node([contact(BOB, "Bob")]);
    held.questions = [question(BOB)];
    const slot = await open();
    await vi.waitFor(() => expect(statuses(slot)).toEqual([t("contact-ask-waiting")]));

    held.questions = [question(BOB, { of: 1, arrived: 1 })];
    held.answers.set(`q-${BOB}`, [opinion(1, "Good work")]);
    for (const kind of kinds) {
      FakeFeedSource.instance?.emit("change", JSON.stringify({ kind, subject: "conv_1" }));
    }

    await vi.waitFor(() => expect(slot.textContent).toContain("Good work"), { timeout: 3000 });
    events._resetForTest();
  });
});

describe("a read of the panel that failed", () => {
  const failure = () => new RpcError(-32602, "source-unreachable", "Other");

  function drawn(extra: Record<string, Handler>) {
    node([contact(BOB, "Bob")], extra);
    const host = document.body.appendChild(document.createElement("div"));
    renderAskPanel(host, SUBJECT);
    return host;
  }

  const retryOf = (host: HTMLElement) => host.querySelector<HTMLButtonElement>(".ask-retry")!;

  it.each(["contacts.list", "transaction.asked-contacts"])(
    "reads again on request after %s failed",
    async (method) => {
      let failing = true;
      const answer = { "contacts.list": [contact(BOB, "Bob")], "transaction.asked-contacts": { questions: [] } };
      const host = drawn({
        [method]: () => (failing ? failure() : answer[method as keyof typeof answer]),
      });
      await vi.waitFor(() => expect(retryOf(host).hidden).toBe(false));

      failing = false;
      retryOf(host).click();

      await vi.waitFor(() => expect(host.querySelector(".ask-contact-name")).not.toBeNull());
      await vi.waitFor(() => expect(retryOf(host).hidden).toBe(true));
      expect(host.querySelector(".error-text")!.textContent).toBe("");
      expect(host.querySelectorAll(".ask-contact")).toHaveLength(1);
    },
  );
});
