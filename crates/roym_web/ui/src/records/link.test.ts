import { describe, expect, it } from "vitest";
import {
  formatLink,
  intentLink,
  isRecordId,
  parseLink,
  storefrontLink,
  type LinkErrorWord,
  type RecordLink,
} from "./link";

interface Vectors {
  valid: Array<RecordLink & { text: string }>;
  invalid: Array<{ text: string; error: LinkErrorWord }>;
}

const FILES = import.meta.glob<Vectors>("../../../../roym_core/src/link/vectors.json", {
  import: "default",
  eager: true,
});
const VECTORS = Object.values(FILES)[0];

function parsed(text: string): RecordLink {
  const result = parseLink(text);
  if ("error" in result) throw new Error(`expected a link, got ${result.error}`);
  return result;
}

describe("the record link", () => {
  it("parses every valid vector and formats it back", () => {
    expect(VECTORS.valid.length).toBeGreaterThan(0);
    for (const row of VECTORS.valid) {
      const link = parsed(row.text);
      expect(link.owner_did).toBe(row.owner_did);
      expect(link.record_type).toBe(row.record_type);
      expect(link.id).toBe(row.id);
      expect(formatLink(link)).toBe(row.text);
    }
  });

  it("answers the same error word for every invalid vector", () => {
    expect(VECTORS.invalid.length).toBeGreaterThan(0);
    for (const row of VECTORS.invalid) {
      const result = parseLink(row.text);
      expect("error" in result ? result.error : "no error").toBe(row.error);
    }
  });

  it("does not trim a space at either end", () => {
    expect(parseLink(" roym:did:key:abc/intent/main")).toEqual({ error: "scheme" });
    expect(parseLink("roym:did:key:abc/intent/main ")).toEqual({ error: "record-id" });
  });

  it("builds an offering link and a storefront link", () => {
    const intent = intentLink("did:key:zAbc", "int_1");
    expect(formatLink(intent)).toBe("roym:did:key:zAbc/intent/int_1");
    const storefront = storefrontLink("did:key:zAbc");
    expect(formatLink(storefront)).toBe("roym:did:key:zAbc/storefront/main");
    expect(storefront.id).toBe("main");
  });

  it("reads an id of the shape a link can carry", () => {
    expect(isRecordId("int_abc-1")).toBe(true);
    expect(isRecordId("")).toBe(false);
    expect(isRecordId("UPPER")).toBe(false);
    expect(isRecordId("a".repeat(81))).toBe(false);
  });
});
