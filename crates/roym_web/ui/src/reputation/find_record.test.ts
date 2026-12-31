import { afterEach, describe, expect, it, vi } from "vitest";
import { loadReputationTexts } from "../i18n/i18n";
import { AGREEMENT, AUTHOR, BUYER, day, evidenceItem, uncheckedItem } from "../testing/evidence";
import { stubRpc } from "../testing/stub-rpc";
import { findRecord, MAX_SEARCH_PAGES, type SearchInput } from "./find_record";

await loadReputationTexts();

const HOME = "did:key:zHomeExchangeAddress0001";

const INPUT: SearchInput = {
  exchange: HOME,
  subject: AUTHOR,
  publisher: BUYER,
  agreement: AGREEMENT,
};

const totals = { records: 0, withdrawn: 0, with_not_received: 0 };
const page = (records: unknown[], next_cursor?: string) => ({ records, totals, next_cursor });

const ids = (params: Record<string, unknown>) => params.record_ids as string[];

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("finding the record of a deal", () => {
  it("lists a page with nothing checked and then checks what the publisher wrote", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": (p) =>
        page(
          ids(p).length === 0
            ? [uncheckedItem({ id: "r1", publisher: "author" }), uncheckedItem({ id: "r2" })]
            : [evidenceItem({ id: "r2" })],
        ),
    });

    const found = await findRecord(INPUT);

    expect(found.state).toBe("found");
    expect(calls.map((c) => ids(c.params))).toEqual([[], ["r2"]]);
    expect(calls[0].params).toMatchObject({ exchange: HOME, subject_did: AUTHOR });
  });

  it("reads again a record that one call did not reach", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": (p) => {
        const wanted = ids(p);
        if (wanted.length === 0) return page([uncheckedItem({ id: "r1" }), uncheckedItem({ id: "r2" })]);
        // Each call checks one record only.
        const first = wanted[0] === "r1";
        return page(
          first
            ? [
                evidenceItem({ id: "r1" }),
                uncheckedItem({ id: "r2" }),
              ].map((item, at) => {
                if (at === 0) item.record!.view.deal.agreement = "another";
                return item;
              })
            : [evidenceItem({ id: "r2" })],
        );
      },
    });

    const found = await findRecord(INPUT);

    expect(found.state).toBe("found");
    expect(calls.map((c) => ids(c.params))).toEqual([[], ["r1", "r2"], ["r2"]]);
  });

  it("stops when a call checks nothing new", async () => {
    const calls = stubRpc({
      "exchange.read-evidence": () => page([uncheckedItem({ id: "r1" })]),
    });

    expect(await findRecord(INPUT)).toMatchObject({ state: "not-found" });
    expect(calls).toHaveLength(2);
  });

  it("reads at most the page limit and says that there are more", async () => {
    let n = 0;
    const calls = stubRpc({
      "exchange.read-evidence": () => page([], `cursor-${(n += 1)}`),
    });

    const got = await findRecord(INPUT);

    expect(got).toEqual({
      state: "not-found",
      cursor: `cursor-${MAX_SEARCH_PAGES}`,
      removedAt: undefined,
    });
    expect(calls).toHaveLength(MAX_SEARCH_PAGES);
    expect(calls[1].params.cursor).toBe("cursor-1");
  });

  it("sees that the owner removed this node's own record, by its id", async () => {
    const gone = { ...uncheckedItem({ id: "mine" }), removed_at_secs: day(9) };
    stubRpc({ "exchange.read-evidence": () => page([gone]) });

    expect(await findRecord({ ...INPUT, ownIds: ["mine"] })).toEqual({
      state: "removed",
      atSecs: day(9),
    });
  });

  it("notes a removed record of the other person and keeps looking", async () => {
    const gone = { ...uncheckedItem({ id: "theirs" }), removed_at_secs: day(9) };
    const calls = stubRpc({ "exchange.read-evidence": () => page([gone]) });

    expect(await findRecord(INPUT)).toEqual({ state: "not-found", removedAt: day(9) });
    // A removed record has nothing to check.
    expect(calls).toHaveLength(1);
  });
});
