import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { ListingInputError } from "./editor";
import { variantIdFromLabel, variantParams } from "./variants";

function row(label: string, amount: string, variant_id = "v1") {
  return { variant_id, label, amount, sku: "", attributes: [] };
}

describe("variant ids and params", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(async () => {
    await activate("en");
  });

  it("makes a lower-case id from a Latin label", () => {
    expect(variantIdFromLabel("Size M", [])).toBe("size-m");
  });

  it("takes the lowest free v<n> when nothing Latin is left", () => {
    expect(variantIdFromLabel("छोटा", [])).toBe("v1");
    expect(variantIdFromLabel("बड़ा", ["v1"])).toBe("v2");
  });

  it("takes the lowest free v<n> when the id is taken or too long", () => {
    expect(variantIdFromLabel("Size M", ["size-m"])).toBe("v1");
    expect(variantIdFromLabel("x".repeat(40), [])).toBe("x".repeat(32));
  });

  it("answers the lowest amount", () => {
    const built = variantParams([row("Size M", "12.00"), row("Size L", "13.00", "v2")], "en", 2, []);
    expect(built.lowestMinor).toBe(1200);
    expect(built.variants).toHaveLength(2);
    expect(built.variants[1].amount_minor).toBe(1300);
  });

  it("refuses an empty label, a bad id, an empty amount, and a code the offering sets", () => {
    expect(() => variantParams([row("", "12.00")], "en", 2, [])).toThrow(ListingInputError);
    expect(() => variantParams([row("Size", "12.00", "Bad Id")], "en", 2, [])).toThrow(
      ListingInputError,
    );
    expect(() => variantParams([row("Size", "")], "en", 2, [])).toThrow(ListingInputError);
    expect(() =>
      variantParams(
        [{ ...row("Size", "12.00"), attributes: [{ code: "fabric", value: "cotton" }] }],
        "en",
        2,
        ["fabric"],
      ),
    ).toThrow(ListingInputError);
  });
});
