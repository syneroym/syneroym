import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { formatUtcDate } from "../i18n/format";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { OPEN_WORK } from "../screens/messages";
import { AGREEMENT, AUTHOR, BUYER, day, evidenceItem, uncheckedItem } from "../testing/evidence";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import type * as slots from "./outcome_slot";
import type { OutcomeStatus, OutcomeStatusOutput, ReadEvidenceItem } from "./types";

await loadReputationTexts();

const HOME = "did:key:zHomeExchangeAddress0001";

/// The person of these tests is the buyer; the other party wrote the quote.
const INPUT: slots.OutcomeInput = {
  agreement: AGREEMENT,
  myDid: BUYER,
  homeExchange: HOME,
  commitments: [
    { id: "c1", kind: "fulfilment", description: "Mow the lawn" },
    { id: "c2", kind: "fulfilment", description: "", resource_kind: "currency" },
  ],
};

/// The module keeps what it has read while the page is open, so each test
/// starts with a fresh copy.
let outcomeSlot: typeof slots.outcomeSlot;

beforeEach(async () => {
  vi.resetModules();
  ({ outcomeSlot } = await import("./outcome_slot"));
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

const status = (kind: OutcomeStatus["kind"], over: Partial<OutcomeStatus> = {}): OutcomeStatus => ({
  kind,
  state: "accepted",
  record_id: `${kind}-1`,
  published_record_id: `${kind}-1`,
  already_withdrawn: false,
  updated_at_secs: day(1),
  ...over,
});

/// This node's record of the deal, and the one the other party wrote about this
/// person.
const mine = (over: Parameters<typeof evidenceItem>[0] = {}) =>
  evidenceItem({ id: "evidence-1", ...over });
const theirs = (over: Parameters<typeof evidenceItem>[0] = {}) =>
  evidenceItem({ id: "theirs-1", publisher: "author", ...over });

interface Setup {
  records?: OutcomeStatus[];
  may_list?: string[];
  refused?: string;
  mine?: ReadEvidenceItem[];
  theirs?: ReadEvidenceItem[];
  handlers?: Record<string, Handler>;
}

const page = (records: ReadEvidenceItem[]) => ({
  records,
  totals: { records: records.length, withdrawn: 0, with_not_received: 0 },
});

function stub(setup: Setup = {}) {
  const output = (): OutcomeStatusOutput => ({
    home_exchange: HOME,
    other_did: AUTHOR,
    records: setup.records ?? [],
    may_list: setup.may_list ?? [],
    refused: setup.refused,
    opinion: {},
  });
  return stubRpc({
    "transaction.drive": () => ({}),
    "transaction.outcome": output,
    "exchange.read-opinion-state": () => ({ state: "unknown" }),
    "exchange.read-evidence": (p) =>
      page((p.subject_did === AUTHOR ? setup.mine : setup.theirs) ?? []),
    "exchange.sources": () => ({ sources: [] }),
    "exchange.probe-info": () => ({ name: "Guild", issuer_did: AUTHOR }),
    "transaction.publish-outcome": () => ({ record_id: "new", left_out: [], state: "waiting" }),
    ...setup.handlers,
  });
}

const q = <T extends HTMLElement = HTMLElement>(root: ParentNode, selector: string) =>
  root.querySelector<T>(selector)!;

const textOf = (root: ParentNode, selector: string) =>
  [...root.querySelectorAll(selector)].map((e) => e.textContent);

const button = (root: ParentNode, name: string) =>
  q<HTMLButtonElement>(root, `button.outcome-${name}`);

/// The part opened and read.
async function opened(input: slots.OutcomeInput = INPUT): Promise<HTMLElement> {
  const part = outcomeSlot(input);
  document.body.appendChild(part);
  button(part, "open").click();
  await vi.waitFor(() => {
    expect(part.querySelector(".outcome-actions, .outcome-error")).not.toBeNull();
  });
  await vi.waitFor(() => expect(part.querySelector(".outcome-reading")).toBeNull());
  return part;
}

const methods = (calls: Array<{ method: string }>) => calls.map((c) => c.method);

describe("the outcome part of a deal", () => {
  it("starts closed and asks nothing", () => {
    const calls = stub();
    const part = outcomeSlot(INPUT);
    expect(button(part, "open").textContent).toBe(t("outcome-open"));
    expect(calls).toEqual([]);
  });

  it("says that a deal with no exchange cannot be published", () => {
    const part = outcomeSlot({ ...INPUT, homeExchange: undefined });
    expect(part.textContent).toContain(t("outcome-no-exchange"));
    expect(part.querySelector("button.outcome-open")).toBeNull();
    // An opinion can still be kept on the node.
    expect(part.querySelector("button.opinion-open")).not.toBeNull();
  });

  it("has the heading about publishing only for a deal with an exchange", async () => {
    stub();
    expect(q(await opened(), "h4").textContent).toBe(t("outcome-heading"));

    stub({
      handlers: {
        "transaction.outcome": () => ({
          other_did: AUTHOR,
          records: [],
          may_list: [],
          opinion: {},
        }),
      },
    });
    const part = outcomeSlot({ ...INPUT, agreement: "no-home", homeExchange: undefined });
    document.body.appendChild(part);
    q(part, "button.opinion-open").click();
    await vi.waitFor(() => expect(part.querySelector(".opinion-part")).not.toBeNull());
    expect(part.querySelector("h4")).toBeNull();
  });

  it("sends on what waits before it reads where the records stand", async () => {
    const calls = stub();
    await opened();
    expect(methods(calls).slice(0, 2)).toEqual(["transaction.drive", "transaction.outcome"]);
  });

  it("stays open through a redraw and asks nothing more", async () => {
    const calls = stub({ theirs: [theirs()] });
    await opened();
    const asked = calls.length;

    const again = outcomeSlot(INPUT);
    document.body.appendChild(again);
    await vi.waitFor(() => expect(again.querySelector(".evidence-record")).not.toBeNull());

    expect(calls).toHaveLength(asked);
  });

  it("stays closed when it is closed during a read", async () => {
    let answer = () => {};
    const drive = new Promise<object>((resolve) => {
      answer = () => resolve({});
    });
    const calls = stub({ handlers: { "transaction.drive": () => drive } });
    const part = outcomeSlot(INPUT);
    document.body.appendChild(part);
    button(part, "open").click();
    await vi.waitFor(() => expect(part.querySelector(".outcome-reading")).not.toBeNull());

    button(part, "open").click();
    answer();
    await vi.waitFor(() => expect(methods(calls)).toContain("exchange.read-evidence"));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(q(part, ".outcome-body").children).toHaveLength(0);

    button(part, "open").click();
    await vi.waitFor(() => expect(part.querySelector(".outcome-actions")).not.toBeNull());
  });

  it("asks nothing when it is closed before its script arrives", async () => {
    const calls = stub();
    const part = outcomeSlot(INPUT);
    button(part, "open").click();
    button(part, "open").click();
    await import("./outcome_panel");
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(q(part, ".outcome-body").children).toHaveLength(0);
    expect(calls).toEqual([]);
  });

  it("keeps a redraw of the thread away while a form is open", async () => {
    stub();
    const part = await opened();
    button(part, "publish").click();
    expect(part.querySelector(OPEN_WORK)).not.toBeNull();
  });
});

describe("publishing how a deal ended", () => {
  it.each([
    ["offers to write the opinion first", [], false],
    ["says nothing to a person who wrote one", [status("opinion")], true],
  ])("when a box is ticked, the form %s", async (_, records, silent) => {
    stub({ may_list: ["c2"], records });
    const part = await opened();
    button(part, "publish").click();
    const hint = () => part.querySelector<HTMLElement>(".outcome-form-opinion-first");

    if (silent) {
      expect(hint()).toBeNull();
      return;
    }
    expect(hint()?.hidden).toBe(true);
    part.querySelector<HTMLInputElement>(".outcome-boxes input")!.click();
    expect(hint()?.hidden).toBe(false);
    expect(hint()?.textContent).toBe(t("outcome-form-opinion-first"));
  });

  it("shows a box for each commitment that may be listed and sends the ticked ids", async () => {
    const calls = stub({ may_list: ["c2"] });
    const part = await opened();
    button(part, "publish").click();

    const boxes = part.querySelectorAll<HTMLInputElement>(".outcome-boxes input");
    expect(boxes).toHaveLength(1);
    expect(part.querySelector(".outcome-boxes")!.textContent).toContain(
      `2. ${t("deal-kind-money")}`,
    );
    boxes[0].click();
    button(part, "send").click();

    await vi.waitFor(() => expect(methods(calls)).toContain("transaction.publish-outcome"));
    const sent = calls.find((c) => c.method === "transaction.publish-outcome")!;
    expect(sent.params).toEqual({ agreement: AGREEMENT, not_received: ["c2"] });
  });

  it("warns when the other person runs the exchange of the deal", async () => {
    stub();
    const part = await opened();
    button(part, "publish").click();
    await vi.waitFor(() => {
      expect(textOf(part, ".outcome-owner-warning p")).toEqual([t("home-notice-other-runs")]);
    });
  });

  it("sends the earlier tick again when the person touches no box", async () => {
    const record = mine({ not_received: ["c1"] });
    const calls = stub({ records: [status("evidence")], may_list: ["c1"], mine: [record] });
    const part = await opened();
    button(part, "publish").click();

    expect(q<HTMLInputElement>(part, ".outcome-boxes input").checked).toBe(true);
    button(part, "send").click();

    await vi.waitFor(() => expect(methods(calls)).toContain("transaction.publish-outcome"));
    const sent = calls.find((c) => c.method === "transaction.publish-outcome")!;
    expect(sent.params.not_received).toEqual(["c1"]);
  });

  it("names an earlier tick that may not be listed any more and does not send it", async () => {
    const record = mine({ not_received: ["c1"] });
    stub({ records: [status("evidence")], may_list: [], mine: [record] });
    const part = await opened();
    button(part, "publish").click();
    expect(textOf(part, ".outcome-form-cannot-keep")).toEqual([
      t("outcome-form-cannot-keep", { name: "1. Mow the lawn" }),
    ]);
    expect(part.querySelector(".outcome-boxes input")).toBeNull();
  });

  it.each(["empty", "failing"])(
    "says that the earlier record could not be read when the read is %s",
    async (how) => {
      const handlers =
        how === "failing"
          ? { "exchange.read-evidence": () => new RpcError(-32000, "gone", "Other") }
          : undefined;
      stub({ records: [status("evidence")], handlers });
      const part = await opened();
      button(part, "publish").click();
      expect(textOf(part, ".outcome-form-unreadable")).toEqual([t("outcome-form-unreadable")]);
    },
  );

  it("shows the ids that the node left out after a write", async () => {
    stub({
      handlers: {
        "transaction.publish-outcome": () => ({
          record_id: "new",
          left_out: ["receipt-9"],
          state: "waiting",
        }),
      },
    });
    const part = await opened();
    button(part, "publish").click();
    button(part, "send").click();
    await vi.waitFor(() => expect(textOf(part, ".outcome-left-out li")).toEqual(["receipt-9"]));
    expect(part.querySelector(".outcome-publish-form")).toBeNull();
  });

  it("keeps the form and says why when the node refuses", async () => {
    stub({
      handlers: {
        "transaction.publish-outcome": () =>
          new RpcError(-32602, "no", "Other", { code: "snapshot-missing" }),
      },
    });
    const part = await opened();
    button(part, "publish").click();
    button(part, "send").click();
    await vi.waitFor(() => {
      expect(textOf(part, ".outcome-form-error")).toEqual([t("outcome-refused-snapshot")]);
    });
    expect(button(part, "send").disabled).toBe(false);
  });
});

const PROMISE_INPUT: slots.OutcomeInput = {
  ...INPUT,
  commitments: [...INPUT.commitments, { id: "c3", kind: "eep-return", description: "" }],
};

describe("what a form says becomes public", () => {
  it.each([
    ["a deal with no promise", INPUT, "outcome-form-no-price", "outcome-form-promise"],
    ["a deal with a returned EEP", PROMISE_INPUT, "outcome-form-promise", "outcome-form-no-price"],
    [
      "a deal with a new EEP",
      { ...INPUT, commitments: [{ id: "c1", kind: "eep-issue", description: "" }] },
      "outcome-form-promise",
      "outcome-form-no-price",
    ],
  ] satisfies Array<[string, slots.OutcomeInput, Parameters<typeof t>[0], Parameters<typeof t>[0]]>)("in the publish form of %s", async (_, input, said, unsaid) => {
    stub();
    const part = await opened(input);
    button(part, "publish").click();
    const lines = textOf(part, ".outcome-publish-form .outcome-form-about");
    expect(lines).toContain(t("outcome-form-content"));
    expect(lines).toContain(t(said));
    expect(lines).not.toContain(t(unsaid));
  });

  it.each([
    ["a deal with no promise", INPUT, false],
    ["a deal with a returned EEP", PROMISE_INPUT, true],
  ])("in the answer form of %s", async (_, input, promise) => {
    stub({ theirs: [theirs()] });
    const part = await opened(input);
    button(part, "answer").click();
    expect(textOf(part, ".outcome-response-form .outcome-form-about")).toEqual([
      t("outcome-answer-about"),
      t("outcome-answer-records"),
      ...(promise ? [t("outcome-form-promise")] : []),
    ]);
  });
});

describe("the buttons of the part", () => {
  it("are off while a record is on its way", async () => {
    stub({
      records: [status("evidence", { state: "waiting", published_record_id: "old" })],
      theirs: [theirs()],
    });
    const part = await opened();
    expect(button(part, "publish").disabled).toBe(true);
    expect(button(part, "withdraw").disabled).toBe(true);
    expect(textOf(part, ".outcome-waiting-note")).toEqual([t("outcome-refused-in-progress")]);
  });

  it("do not offer an answer while an answer is on its way", async () => {
    stub({ records: [status("response", { state: "waiting" })], theirs: [theirs()] });
    const part = await opened();
    expect(button(part, "answer").disabled).toBe(true);
  });

  it("do not publish again while a withdrawal waits", async () => {
    stub({
      records: [status("evidence"), status("withdrawal", { state: "waiting" })],
      mine: [mine()],
    });
    const part = await opened();
    expect(button(part, "publish").disabled).toBe(true);
    expect(button(part, "publish").textContent).toBe(t("outcome-publish-again"));
  });

  it("do not publish after a withdrawal, and do not offer another", async () => {
    stub({
      records: [status("evidence"), status("withdrawal")],
      mine: [mine({ withdrawal: "forgiven" })],
    });
    const part = await opened();
    expect(button(part, "publish").disabled).toBe(true);
    expect(part.querySelector(".outcome-withdraw")).toBeNull();
  });

  it("offer a withdrawal while an earlier version is public and the new one stopped", async () => {
    stub({
      records: [
        status("evidence", { state: "stopped", code: "not-latest", published_record_id: "old" }),
      ],
    });
    const part = await opened();
    expect(button(part, "withdraw").disabled).toBe(false);
    expect(textOf(part, ".outcome-earlier")).toEqual([t("outcome-earlier-still")]);
  });

  it("offer no withdrawal when nothing is public", async () => {
    stub({
      records: [
        status("evidence", { state: "stopped", code: "store-full", published_record_id: null }),
      ],
    });
    const part = await opened();
    expect(part.querySelector(".outcome-withdraw")).toBeNull();
  });

  it("show no earlier-version line for a replacement that waits for its receipt", async () => {
    stub({
      records: [
        status("evidence", {
          state: "waiting",
          code: "receipt-pending",
          published_record_id: "old",
        }),
      ],
    });
    const part = await opened();
    expect(part.querySelector(".outcome-earlier")).toBeNull();
  });

  it("sends the chosen label with a withdrawal", async () => {
    const calls = stub({
      records: [status("evidence")],
      mine: [mine()],
      handlers: {
        "transaction.withdraw": () => ({ record_id: "w", left_out: [], state: "waiting" }),
      },
    });
    const part = await opened();
    button(part, "withdraw").click();
    q<HTMLSelectElement>(part, ".outcome-withdraw-label").value = "forgiven";
    button(part, "send").click();
    await vi.waitFor(() => expect(methods(calls)).toContain("transaction.withdraw"));
    expect(calls.find((c) => c.method === "transaction.withdraw")!.params).toEqual({
      agreement: AGREEMENT,
      target: "evidence",
      label: "forgiven",
    });
  });
});

describe("a record that the owner of the exchange removed", () => {
  const removed = () => ({ ...uncheckedItem({ id: "evidence-1" }), removed_at_secs: day(9) });

  it.each([
    ["the published id", "evidence-1"],
    ["the record id alone", null],
  ])("says so for this node's own record, matched by %s", async (_, published) => {
    stub({
      records: [status("evidence", { published_record_id: published })],
      mine: [removed()],
      theirs: [theirs()],
    });
    const part = await opened();
    const line = t("record-removed", { what: "record", date: formatUtcDate(day(9)) });
    expect(textOf(part, ".outcome-removed")).toEqual([line]);
    expect(part.textContent).not.toContain(t("outcome-not-found-newest"));
    expect(button(part, "publish").disabled).toBe(true);
    expect(button(part, "answer").disabled).toBe(true);
    expect(part.querySelector<HTMLButtonElement>(".outcome-withdraw")?.disabled ?? true).toBe(true);
  });

  it("says that a record of the other person was removed", async () => {
    stub({ theirs: [{ ...uncheckedItem({ publisher: "author" }), removed_at_secs: day(9) }] });
    const part = await opened();
    expect(textOf(part, ".outcome-removed")).toEqual([
      t("outcome-removed-of-person", { date: formatUtcDate(day(9)) }),
    ]);
  });
});

describe("a removed record of the other person on the newest pages", () => {
  it("does not stop the person from looking further", async () => {
    const removed = { ...uncheckedItem({ publisher: "author" }), removed_at_secs: day(9) };
    stub({
      handlers: {
        "exchange.read-evidence": (p) => {
          const at = Number(String(p.cursor ?? "c0").slice(1));
          if (at === 5) return page([theirs()]);
          return { ...page(at === 0 ? [removed] : []), next_cursor: `c${at + 1}` };
        },
      },
    });
    const part = await opened();
    expect(textOf(part, ".outcome-removed")).toEqual([
      t("outcome-removed-of-person", { date: formatUtcDate(day(9)) }),
    ]);
    expect(textOf(part, ".outcome-not-found")).toEqual([t("outcome-not-found-newest")]);

    button(part, "look-further").click();
    await vi.waitFor(() => expect(part.querySelector(".evidence-record")).not.toBeNull());
  });
});

/// A chat thread is drawn again while an older drawing still waits for the node.
/// The older one is thrown away, but the deal panel in it still loads.
describe("a drawing of the thread that was thrown away", () => {
  const settle = async () => {
    await vi.dynamicImportSettled();
    await new Promise((resolve) => setTimeout(resolve, 0));
  };

  it("does not leave the part on the page reading for ever", async () => {
    let release: () => void = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    stub({ handlers: { "transaction.drive": () => held } });
    const shown = outcomeSlot(INPUT);
    document.body.appendChild(shown);
    button(shown, "open").click();
    await settle();
    expect(shown.querySelector(".outcome-reading")).not.toBeNull();

    outcomeSlot(INPUT);
    await settle();
    release();

    await vi.waitFor(() => expect(shown.querySelector(".outcome-actions")).not.toBeNull());
    expect(shown.querySelector(".outcome-reading")).toBeNull();
  });

  it("does not take away a form that the person is typing in", async () => {
    stub();
    const shown = await opened();
    button(shown, "publish").click();
    const form = q(shown, ".outcome-publish-form");

    outcomeSlot(INPUT);
    await settle();

    expect(shown.querySelector(".outcome-publish-form")).toBe(form);
  });
});

describe("answering the other person's record", () => {
  async function answering() {
    const calls = stub({
      theirs: [theirs()],
      handlers: {
        "transaction.respond": () => ({ record_id: "a", left_out: [], state: "waiting" }),
      },
    });
    const part = await opened();
    button(part, "answer").click();
    const input = q<HTMLTextAreaElement>(part, ".outcome-response-text");
    const type = (value: string) => {
      input.value = value;
      input.dispatchEvent(new Event("input"));
    };
    return { calls, part, type };
  }

  it("counts bytes, so a long Hindi text is too long before 2000 letters", async () => {
    const { part, type } = await answering();
    // Each of these letters takes three bytes.
    type("क".repeat(666));
    expect(button(part, "send").disabled).toBe(false);
    expect(textOf(part, ".outcome-response-count")).toEqual([
      t("outcome-answer-bytes", { bytes: "1998", max: "2000" }),
    ]);
    type("क".repeat(667));
    expect(button(part, "send").disabled).toBe(true);
    type("   ");
    expect(button(part, "send").disabled).toBe(true);
  });

  it("sends the text in the language the person chose", async () => {
    const { calls, part, type } = await answering();
    q<HTMLSelectElement>(part, ".outcome-response-lang").value = "hi";
    type(" भेज दिया ");
    button(part, "send").click();
    await vi.waitFor(() => expect(methods(calls)).toContain("transaction.respond"));
    expect(calls.find((c) => c.method === "transaction.respond")!.params).toEqual({
      agreement: AGREEMENT,
      target: "evidence",
      author_did: AUTHOR,
      text: { lang: "hi", text: "भेज दिया" },
    });
  });
});

describe("reading where the records stand", () => {
  it("keeps what was read, and an open form, when a later read fails", async () => {
    let fail = false;
    stub({
      theirs: [theirs()],
      handlers: {
        "transaction.outcome": () =>
          fail
            ? new RpcError(-32000, "node is busy", "Other")
            : { home_exchange: HOME, other_did: AUTHOR, records: [], may_list: [], opinion: {} },
      },
    });
    const part = await opened();
    button(part, "answer").click();
    q<HTMLTextAreaElement>(part, ".outcome-response-text").value = "half a sentence";

    fail = true;
    button(part, "check").click();
    await vi.waitFor(() => expect(part.querySelector(".outcome-error")).not.toBeNull());
    await vi.waitFor(() => expect(part.querySelector(".outcome-reading")).toBeNull());

    expect(q<HTMLTextAreaElement>(part, ".outcome-response-text").value).toBe("half a sentence");
    expect(part.querySelector(".evidence-record")).not.toBeNull();
  });

  it.each([
    ["fails", () => new RpcError(-32000, "gone", "Other", { code: "source-unreachable" })],
    ["finds no record", () => page([])],
  ])("keeps a half-written answer when the later search %s", async (_, later) => {
    let changed = false;
    stub({
      handlers: {
        "exchange.read-evidence": () => (changed ? later() : page([theirs()])),
      },
    });
    const part = await opened();
    button(part, "answer").click();
    q<HTMLTextAreaElement>(part, ".outcome-response-text").value = "half a sentence";

    changed = true;
    button(part, "check").click();
    await vi.waitFor(() => expect(part.querySelector(".evidence-record")).toBeNull());
    await vi.waitFor(() => expect(part.querySelector(".outcome-reading")).toBeNull());

    expect(q<HTMLTextAreaElement>(part, ".outcome-response-text").value).toBe("half a sentence");
  });

  // An action in the deal panel draws the panel again, and then the thread.
  it("keeps the open forms through two redraws of the deal", async () => {
    stub({ may_list: ["c2"], theirs: [theirs()] });
    const first = await opened();
    const redraw = async (old: HTMLElement) => {
      const part = outcomeSlot(INPUT);
      old.replaceWith(part);
      await vi.waitFor(() => expect(part.querySelector(".outcome-form")).not.toBeNull());
      return part;
    };

    button(first, "answer").click();
    q<HTMLTextAreaElement>(first, ".outcome-response-text").value = "half a sentence";
    const answered = await redraw(await redraw(first));
    expect(q<HTMLTextAreaElement>(answered, ".outcome-response-text").value).toBe(
      "half a sentence",
    );

    button(answered, "publish").click();
    q<HTMLInputElement>(answered, ".outcome-boxes input").click();
    const ticked = await redraw(await redraw(answered));
    expect(q<HTMLInputElement>(ticked, ".outcome-boxes input").checked).toBe(true);
  });

  it("offers to try again when the first read fails", async () => {
    stub({ handlers: { "transaction.outcome": () => new RpcError(-32000, "node is busy", "Other") } });
    const part = await opened();
    expect(part.querySelector(".outcome-actions")).toBeNull();
    expect(button(part, "check")).not.toBeNull();
  });

  it("says when the newest pages hold no record of the deal and looks further", async () => {
    let n = 0;
    stub({
      handlers: {
        "exchange.read-evidence": () => ({ ...page([]), next_cursor: `c${(n += 1)}` }),
      },
    });
    const part = await opened();
    expect(part.textContent).toContain(t("outcome-not-found-newest"));
    const asked = n;
    button(part, "look-further").click();
    await vi.waitFor(() => expect(n).toBeGreaterThan(asked));
  });

  it("looks further again from the same place after a read that fails", async () => {
    let limited = true;
    const calls = stub({
      handlers: {
        "exchange.read-evidence": (p) => {
          const at = Number(String(p.cursor ?? "c0").slice(1));
          if (at < 5) return { ...page([]), next_cursor: `c${at + 1}` };
          return limited ? new RpcError(-32602, "rate-limited", "Other") : page([theirs()]);
        },
      },
    });
    const part = await opened();
    button(part, "look-further").click();
    expect(button(part, "look-further").disabled).toBe(true);
    await vi.waitFor(() => {
      expect(textOf(part, ".outcome-read-failed")).toEqual([t("record-read-busy")]);
    });
    expect(part.textContent).toContain(t("outcome-not-found-newest"));

    limited = false;
    const before = calls.length;
    button(part, "look-further").click();
    await vi.waitFor(() => expect(part.querySelector(".evidence-record")).not.toBeNull());
    expect(calls.slice(before).map((c) => c.params.cursor)).toEqual(["c5", "c5"]);
    expect(part.querySelector(".outcome-read-failed")).toBeNull();
  });
});
