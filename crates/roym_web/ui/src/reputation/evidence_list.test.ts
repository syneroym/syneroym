import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AUTHOR, evidenceItem, uncheckedItem } from "../testing/evidence";
import { stubRpc } from "../testing/stub-rpc";
import { type ListState, newList, openList, renderList } from "./evidence_list";
import type { ReadEvidenceItem } from "./types";

const HOME = "did:key:zHomeExchangeAddress0001";
const totals = { records: 7, withdrawn: 2, with_not_received: 3 };

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

function listed(id: string, agreement: string, notReceived: string[] = []): ReadEvidenceItem {
  const item = evidenceItem({ id, not_received: notReceived });
  item.record!.view.deal.agreement = agreement;
  return item;
}

/// The list opened on the first page.
async function opened(): Promise<{ host: HTMLElement; list: ListState }> {
  // A checkbox reports a change only while it is in the page.
  const host = document.body.appendChild(document.createElement("div"));
  const list = newList(HOME, AUTHOR);
  renderList(host, list);
  openList(list);
  await vi.waitFor(() => expect(host.querySelector(".evidence-list-reading")).toBeNull());
  return { host, list };
}

const q = <T extends HTMLElement = HTMLElement>(root: ParentNode, selector: string) =>
  root.querySelector<T>(selector)!;

const shown = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLElement>(".evidence-record")].map((e) => e.dataset.recordId);

describe("every record about a person", () => {
  it("shows the totals that the exchange counted", async () => {
    stubRpc({ "exchange.read-evidence": () => ({ records: [listed("r1", "a1")], totals }) });
    const { host } = await opened();
    expect(q(host, ".evidence-list-totals").textContent).toBe(
      t("evidence-list-totals", { records: "7", withdrawn: "2", disputed: "3" }),
    );
    expect(q(host, ".evidence-list-shown").textContent).toBe(
      t("evidence-list-shown", { count: "1" }),
    );
  });

  it("puts the disputed ones first on request", async () => {
    stubRpc({
      "exchange.read-evidence": () => ({
        records: [listed("plain", "a1"), listed("disputed", "a2", ["c1"])],
        totals,
      }),
    });
    const { host } = await opened();
    expect(shown(host)).toEqual(["plain", "disputed"]);
    q<HTMLInputElement>(host, ".evidence-list-sort input").click();
    expect(shown(host)).toEqual(["disputed", "plain"]);
  });

  it("reads the next page from its cursor and notes a record listed twice", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": (p) =>
        p.cursor
          ? { records: [listed("again", "a1"), listed("r3", "a3")], totals }
          : { records: [listed("r1", "a1")], totals, next_cursor: "c1" },
    });
    const { host } = await opened();
    q<HTMLButtonElement>(host, ".evidence-list-more").click();
    await vi.waitFor(() => expect(shown(host)).toEqual(["r1", "r3"]));

    expect(calls[1].params.cursor).toBe("c1");
    expect(q(host, ".evidence-list-twice").textContent).toBe(t("evidence-list-twice"));
    expect(q(host, ".evidence-list-shown").textContent).toBe(
      t("evidence-list-shown", { count: "2" }),
    );
    expect(host.querySelector(".evidence-list-more")).toBeNull();
  });

  it("checks one record that was not checked when the button asks", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": (p) => ({
        records: p.record_ids ? [listed("r1", "a1")] : [uncheckedItem({ id: "r1" })],
        totals,
      }),
    });
    const { host } = await opened();
    q<HTMLButtonElement>(host, ".evidence-record-read").click();
    await vi.waitFor(() => expect(host.querySelector(".evidence-record-read")).toBeNull());

    expect(calls[1].params.record_ids).toEqual(["r1"]);
    expect(host.querySelector(".evidence-record-commitment")).not.toBeNull();
  });

  it("says why a read failed and tries again on request", async () => {
    let fail = true;
    const calls = stubRpc({
      "exchange.read-evidence": () =>
        fail ? new RpcError(-32602, "rate-limited", "Other") : { records: [], totals },
    });
    const { host, list } = await opened();
    expect(q(host, ".evidence-list-error").textContent).toBe(t("record-read-busy"));

    // Drawing the list again does not read by itself.
    openList(list);
    expect(calls).toHaveLength(1);

    fail = false;
    q<HTMLButtonElement>(host, ".evidence-list-retry").click();
    await vi.waitFor(() => expect(host.querySelector(".evidence-list-totals")).not.toBeNull());
  });
});
