import { afterEach, describe, expect, it, vi } from "vitest";
import { loadReputationTexts, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { AUTHOR, evidenceItem, uncheckedItem } from "../testing/evidence";
import { opinionItem, uncheckedOpinion } from "../testing/opinion";
import { stubRpc } from "../testing/stub-rpc";
import { type ListState, newList, openList, renderList } from "./evidence_list";
import type { ReadEvidenceItem, ReadOpinionItem } from "./types";

await loadReputationTexts();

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

const opinionTotals = {
  opinions: 3,
  withdrawn: 1,
  rated_0: 1,
  rated_1: 0,
  rated_2: 1,
  unrated: 1,
};

function opinion(
  id: string,
  agreement: string,
  rating: number | null,
  author: "author" | "buyer" = "author",
): ReadOpinionItem {
  const item = opinionItem({ id, rating, author, text: `words of ${id}` });
  const { view } = item.opinion!;
  item.opinion!.view = { ...view, deal: { ...view.deal, agreement } };
  return item;
}

const shownOpinions = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLElement>(".opinion-card")].map((e) => e.dataset.recordId);

describe("the opinions about a person", () => {
  const page = (opinions: ReadOpinionItem[], next?: string) => ({
    records: [listed("r1", "a1")],
    totals,
    opinions,
    opinion_totals: opinionTotals,
    next_opinions_cursor: next,
  });

  it("are listed beside the records, with the exchange's counts", async () => {
    stubRpc({ "exchange.read-evidence": () => page([opinion("o1", "a1", 2)]) });
    const { host } = await opened();
    expect(shown(host)).toEqual(["r1"]);
    expect(shownOpinions(host)).toEqual(["o1"]);
    expect(q(host, ".opinion-list-totals").textContent).toBe(
      t("opinion-list-totals", {
        opinions: "3",
        good: "1",
        fair: "0",
        bad: "1",
        unrated: "1",
        withdrawn: "1",
      }),
    );
  });

  it("show no heading when there is none", async () => {
    stubRpc({ "exchange.read-evidence": () => page([]) });
    const { host } = await opened();
    expect(host.querySelector(".opinion-list-heading")).toBeNull();
    expect(host.querySelector(".opinion-list-low-first")).toBeNull();
  });

  it("put the low ratings first on request, and those with none last", async () => {
    stubRpc({
      "exchange.read-evidence": () =>
        page([
          opinion("none", "a1", null),
          opinion("good", "a2", 2),
          opinion("bad", "a3", 0),
        ]),
    });
    const { host } = await opened();
    expect(shownOpinions(host)).toEqual(["none", "good", "bad"]);
    q<HTMLInputElement>(host, ".opinion-list-low-first input").click();
    expect(shownOpinions(host)).toEqual(["bad", "good", "none"]);
  });

  it("note one that is listed twice, and keep one for each author", async () => {
    stubRpc({
      "exchange.read-evidence": () =>
        page([
          opinion("o1", "a1", 2),
          opinion("again", "a1", 0),
          opinion("o2", "a1", 1, "buyer"),
        ]),
    });
    const { host } = await opened();
    expect(shownOpinions(host)).toEqual(["o1", "o2"]);
    expect(q(host, ".evidence-list-twice").textContent).toBe(t("opinion-list-twice"));
  });

  it("read their next page with their own cursor, and keep the records' one", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": (p) => {
        if (p.opinions_cursor) {
          return { records: [], totals, opinions: [opinion("o2", "a2", 1)] };
        }
        if (p.cursor) return { records: [listed("r2", "a2")], totals };
        return { ...page([opinion("o1", "a1", 2)], "op-2"), next_cursor: "rec-2" };
      },
    });
    const { host } = await opened();

    q<HTMLButtonElement>(host, ".opinion-list-more").click();
    await vi.waitFor(() => expect(shownOpinions(host)).toEqual(["o1", "o2"]));
    expect(calls[1].params).not.toHaveProperty("cursor");
    expect(calls[1].params.opinions_cursor).toBe("op-2");

    q<HTMLButtonElement>(host, ".evidence-list-more").click();
    await vi.waitFor(() => expect(shown(host)).toEqual(["r1", "r2"]));
    expect(calls[2].params.cursor).toBe("rec-2");
    expect(calls[2].params).not.toHaveProperty("opinions_cursor");
    expect(shownOpinions(host)).toEqual(["o1", "o2"]);
  });

  it("read one by its id from the page that holds it", async () => {
    const unchecked = { ...uncheckedOpinion({ id: "o2" }) };
    const calls = stubRpc({
      "exchange.read-evidence": (p) => {
        if (p.record_ids) {
          return { records: [], totals, opinions: [opinion("o2", "a2", 0)] };
        }
        if (p.opinions_cursor) return { records: [], totals, opinions: [unchecked] };
        return page([opinion("o1", "a1", 2)], "op-2");
      },
    });
    const { host } = await opened();
    q<HTMLButtonElement>(host, ".opinion-list-more").click();
    await vi.waitFor(() => expect(shownOpinions(host)).toEqual(["o1", "o2"]));

    q<HTMLButtonElement>(host, ".opinion-card-read").click();
    await vi.waitFor(() => expect(host.textContent).toContain("words of o2"));
    expect(calls[2].params.opinions_cursor).toBe("op-2");
    expect(calls[2].params.record_ids).toEqual(["o2"]);
  });
});
