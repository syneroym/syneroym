import { describe, expect, it } from "vitest";
import {
  base64urlToBytes,
  bytesToBase64,
  bytesToBase64url,
  dataUrl,
  hexOf,
} from "./codec";

describe("base64url", () => {
  it("round trips every byte, without padding", () => {
    const bytes = new Uint8Array([0, 1, 2, 250, 251, 252, 253, 254, 255]);
    const encoded = bytesToBase64url(bytes);
    expect(encoded).not.toContain("=");
    expect(Array.from(base64urlToBytes(encoded))).toEqual(Array.from(bytes));
  });

  it("round trips a full part", () => {
    const bytes = new Uint8Array(262_144);
    for (let i = 0; i < bytes.length; i += 1) bytes[i] = i & 0xff;
    expect(Array.from(base64urlToBytes(bytesToBase64url(bytes)))).toEqual(Array.from(bytes));
  });

  it("refuses a character outside the alphabet", () => {
    expect(() => base64urlToBytes("ab+/")).toThrow();
  });

  it("spells a data URL in standard base64", () => {
    const bytes = new Uint8Array([0xfb, 0xff]);
    expect(bytesToBase64(bytes)).toBe("+/8=");
    expect(dataUrl("image/jpeg", bytes)).toBe("data:image/jpeg;base64,+/8=");
  });

  it("spells a digest in lowercase hex", () => {
    expect(hexOf(new Uint8Array([0, 15, 16, 255]).buffer)).toBe("000f10ff");
  });
});
