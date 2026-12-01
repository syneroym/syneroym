//! No Hub file that talks to the node still names the intent record with the
//! old word. The words a person sees, their Fluent keys and the Hub's own
//! class names keep it on purpose, so this reads wire names only.

import { describe, expect, it } from "vitest";

const files = import.meta.glob<string>("./**/*.ts", {
  query: "?raw",
  import: "default",
  eager: true,
});

const SELF = "old_record_word.test.ts";

const PATTERNS: Array<[string, RegExp]> = [
  ["the id field", /listing_id/],
  ["the id prefix", /lst_/],
  ["a method string", /"listing\./],
  ["a method that takes the old word", /from-listing/],
  ["the old list answer key", /\.listings\b(?![-\w])/],
  ["the record type value", /"listing"/],
  ["slot-not-in-listing", /"slot-not-in-listing"/],
  ["listing-not-active", /"listing-not-active"/],
  ["as-listed-needs-listing", /"as-listed-needs-listing"/],
  ["as-listed-own-listing", /"as-listed-own-listing"/],
  ["listing-id-mismatch", /"listing-id-mismatch"/],
];

describe("the Hub's wire names", () => {
  it("name the intent record, not the old word", () => {
    const found: string[] = [];
    for (const [path, text] of Object.entries(files)) {
      if (path.endsWith(SELF)) continue;
      for (const [what, pattern] of PATTERNS) {
        if (pattern.test(text)) found.push(`${path}: ${what}`);
      }
    }
    expect(found).toEqual([]);
  });
});
