import { afterEach, describe, expect, it, vi } from "vitest";
import { shortAddress } from "../groups/words";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import { renderShowForm, showErrText } from "./show_form";

await loadReputationTexts();

const NUMBERS = { agreements: 2, distinct_counterparties: 1, outstanding: [] };

const deal = (n: number) => ({
  agreement: `a${n}`,
  other_did: "did:key:zOtherPersonOfTheDeal000001",
  formed_at_secs: 1_777_593_600,
  state: "agreed",
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

function opened(extra: Record<string, Handler> = {}) {
  const calls = stubRpc({
    "transaction.standing-card": () => NUMBERS,
    "transaction.showable-deals": ({ offset }) =>
      offset === 0 ? { deals: [deal(1)], more: true } : { deals: [deal(2)], more: false },
    "transaction.show": () => ({ sent: true, record_id: "r" }),
    "contacts.list": () => [],
    ...extra,
  });
  const onSent = vi.fn(async () => {});
  const close = vi.fn();
  const host = document.body.appendChild(document.createElement("div"));
  renderShowForm(host, "conv_1", { onSent, close });
  return { host, calls, onSent, close };
}

const q = <T extends HTMLElement = HTMLElement>(root: ParentNode, selector: string) =>
  root.querySelector<T>(selector)!;

const choices = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLInputElement>(".show-choice input")];

async function drawn(host: HTMLElement) {
  await vi.waitFor(() => expect(choices(host)).toHaveLength(2));
}

describe("the form that shows a record", () => {
  it("says who will see what, and shows the numbers before anything goes", async () => {
    const { host, calls } = opened();
    await drawn(host);

    expect(q(host, ".show-warning").textContent).toBe(t("show-warning"));
    expect(host.querySelectorAll(".show-number").length).toBeGreaterThan(0);
    expect(q<HTMLButtonElement>(host, ".show-send").disabled).toBe(true);
    expect(calls.map((c) => c.method)).not.toContain("transaction.show");
  });

  it("sends the chosen deal", async () => {
    const { host, calls, onSent, close } = opened();
    await drawn(host);

    choices(host)[1].click();
    q(host, ".show-send").click();
    await vi.waitFor(() => expect(onSent).toHaveBeenCalledOnce());

    expect(close).toHaveBeenCalledOnce();
    expect(calls.find((c) => c.method === "transaction.show")!.params).toEqual({
      conversation: "conv_1",
      item: { kind: "deal", agreement: "a1" },
    });
  });

  it("reads older deals on request", async () => {
    const { host } = opened();
    await drawn(host);

    q(host, ".show-more").click();

    await vi.waitFor(() => expect(choices(host)).toHaveLength(3));
    expect(q(host, ".show-more").hidden).toBe(true);
  });

  it("stays open and says so when the card did not go", async () => {
    const { host, close } = opened({ "transaction.show": () => ({ sent: false, record_id: "r" }) });
    await drawn(host);

    choices(host)[0].click();
    q(host, ".show-send").click();

    await vi.waitFor(() => expect(q(host, ".show-error").textContent).toBe(t("show-not-sent")));
    expect(close).not.toHaveBeenCalled();
    expect(q<HTMLButtonElement>(host, ".show-send").disabled).toBe(false);
  });

  it("gives words for each refusal", () => {
    const codes = [
      "not-a-direct-chat",
      "deal-not-formed",
      "answer-too-large",
      "outstanding-unknown",
      "too-many-currencies",
      "nothing-to-show",
    ];
    for (const code of codes) {
      const refusal = new RpcError(-32602, code, "Other", { code });
      expect(showErrText(refusal), code).toBe(t(`show-refused-${code}`));
    }
  });
});

describe("what the form says about a deal and about a failed read", () => {
  const other = "did:key:zOtherPersonOfTheDeal000001";

  it("names a saved contact, with the address after the name", async () => {
    const { host } = opened({
      "contacts.list": () => [{ person_did: other, display_name: "Chitra" }],
    });
    await vi.waitFor(() => expect(choices(host).length).toBeGreaterThan(1));

    const words = q(host, ".show-choice-deal span").textContent!;
    expect(words).toContain(`Chitra (${shortAddress(other)})`);
  });

  it("clears the error when the next read starts", async () => {
    let failing = true;
    const { host } = opened({
      "transaction.showable-deals": () =>
        failing ? new Error("boom") : { deals: [deal(1)], more: false },
    });
    await vi.waitFor(() => expect(q(host, ".show-error").textContent).toBe("boom"));

    failing = false;
    q(host, ".show-more").click();

    await vi.waitFor(() => expect(host.querySelector(".show-choice-deal")).not.toBeNull());
    expect(q(host, ".show-error").textContent).toBe("");
  });

  it("reads the numbers again on request", async () => {
    let failing = true;
    const { host } = opened({
      "transaction.standing-card": () => (failing ? new Error("boom") : NUMBERS),
    });
    await vi.waitFor(() => expect(host.querySelector(".show-standing-retry")).not.toBeNull());

    failing = false;
    q(host, ".show-standing-retry").click();

    await vi.waitFor(() => expect(host.querySelector(".show-number")).not.toBeNull());
    expect(host.querySelector(".show-standing-refused")).toBeNull();
  });

  it("lists a deal once when a new deal moved the pages along", async () => {
    const { host } = opened({
      "transaction.showable-deals": ({ offset }) =>
        offset === 0 ? { deals: [deal(1)], more: true } : { deals: [deal(1), deal(2)], more: false },
    });
    await vi.waitFor(() => expect(host.querySelectorAll(".show-choice-deal")).toHaveLength(1));

    q(host, ".show-more").click();

    await vi.waitFor(() => expect(q(host, ".show-more").hidden).toBe(true));
    expect(host.querySelectorAll(".show-choice-deal")).toHaveLength(2);
  });
});
