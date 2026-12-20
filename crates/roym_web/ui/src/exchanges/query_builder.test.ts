import { describe, expect, it } from "vitest";
import { buildFindQuery, wireSort } from "./query_builder";

describe("the Exchanges find query builder", () => {
  it("maps For you to relevance and Newest to newest", () => {
    expect(wireSort("for-you")).toBe("relevance");
    expect(wireSort("relevance")).toBe("relevance");
    expect(wireSort("newest")).toBe("newest");
  });

  it("builds the kind, text, first category and sort", () => {
    expect(
      buildFindQuery({ kind: "offer", text: "  kurta ", categories: ["clothing", "footwear"], sort: "for-you" }),
    ).toEqual({ kind: "offer", text: "kurta", category: "clothing", sort: "relevance" });
    expect(buildFindQuery({ kind: "want", text: " ", categories: [], sort: "newest" })).toEqual({
      kind: "want",
      sort: "newest",
    });
  });
});
