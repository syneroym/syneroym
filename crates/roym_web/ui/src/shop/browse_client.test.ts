import { describe, expect, it } from "vitest";
import { bytesToBase64url } from "../images/codec";
import { answerFor, checkFor, resultFor } from "../testing/shop";
import { shownResults } from "./browse_client";

function thumb(hash: string, data?: string, source: "shop" | "directory" = "shop") {
  return { hash, source, ...(data === undefined ? {} : { data }) };
}

describe("shownResults", () => {
  it("hides a failed, non-matching, another-owner or another-shop result and counts them", () => {
    const answer = answerFor([
      resultFor("int_1"),
      resultFor("int_2"),
      resultFor("int_3"),
      resultFor("int_4"),
    ]);
    const checks = [
      checkFor("int_1"),
      checkFor("int_2", { verified: false }),
      checkFor("int_3", { matches_query: false }),
      checkFor("int_4", { issuer: "did:key:zOther" }),
    ];
    const page = shownResults(answer, checks, {
      ownerDid: "did:key:zOwner",
      shopAddress: "did:key:zShop",
    });
    expect(page.shown).toHaveLength(1);
    expect(page.shown[0]?.intentId).toBe("int_1");
    expect(page.hidden).toBe(3);
  });

  it("hides a result whose check names another shop", () => {
    const page = shownResults(answerFor([resultFor("int_1")]), [checkFor("int_1")], {
      shopAddress: "did:key:zOtherShop",
    });
    expect(page.shown).toHaveLength(0);
    expect(page.hidden).toBe(1);
  });

  it("lists a result with no picture when the thumbnail does not hash", () => {
    const bytes = bytesToBase64url(new Uint8Array([1, 2, 3]));
    const result = resultFor("int_1", { thumb: thumb("a".repeat(64), bytes) });
    const page = shownResults(answerFor([result]), [
      checkFor("int_1", { thumb_ok: false }),
    ]);
    expect(page.shown).toHaveLength(1);
    expect(page.shown[0]?.thumbDataUrl).toBeNull();
    expect(page.shown[0]?.showPhotoHash).toBeNull();
  });

  it("takes the id from the check and drops a repeated one", () => {
    const answer = answerFor([
      resultFor("int_wrapper_1"),
      resultFor("int_wrapper_2"),
    ]);
    const checks = [checkFor("int_checked"), checkFor("int_checked")];
    const page = shownResults(answer, checks);
    expect(page.shown).toHaveLength(1);
    expect(page.shown[0]?.intentId).toBe("int_checked");
    expect(page.repeated).toBe(1);
  });

  it("always draws an inline thumbnail as image/jpeg", () => {
    const bytes = bytesToBase64url(new Uint8Array([9, 8, 7]));
    const result = resultFor("int_1", {
      thumb: thumb("b".repeat(64), bytes, "directory"),
    });
    const page = shownResults(answerFor([result]), [checkFor("int_1")]);
    expect(page.shown[0]?.thumbDataUrl?.startsWith("data:image/jpeg;base64,")).toBe(true);
  });

  it("offers Show photo only for a checked shop thumbnail with no bytes", () => {
    const result = resultFor("int_1", { thumb: thumb("c".repeat(64)) });
    const page = shownResults(answerFor([result]), [checkFor("int_1")]);
    expect(page.shown[0]?.thumbDataUrl).toBeNull();
    expect(page.shown[0]?.showPhotoHash).toBe("c".repeat(64));
  });
});
