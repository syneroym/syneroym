import { afterEach, describe, expect, it, vi } from "vitest";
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
