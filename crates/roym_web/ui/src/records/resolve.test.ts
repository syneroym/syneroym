import { afterEach, describe, expect, it, vi } from "vitest";
import { RpcError } from "../rpc";
import { stubRpc, type RecordedCall } from "../testing/stub-rpc";
import { intentLink, storefrontLink } from "./link";
import { resolveIntentLink, resolveStorefront } from "./resolve";

const BOB = "did:key:zBob";
const OWN = "did:key:zOwn";
const LINK = intentLink(BOB, "int_1");
const ENVELOPE = '{"record_type":"intent"}';

function verdict(overrides: Record<string, unknown> = {}) {
  return {
    verified: true,
    issuer: BOB,
    payload: { intent_id: "int_1", status: "active" },
    ...overrides,
  };
}

function handlers(
  shopAnswer: Record<string, unknown> | RpcError,
  verifyAnswer: Record<string, unknown> | RpcError = verdict(),
) {
  return {
    "directory.shop-call": () => shopAnswer,
    "intent.verify": () => verifyAnswer,
    "storefront.verify": () => verifyAnswer,
  };
}

function shopAddress(calls: RecordedCall[]): unknown {
  return calls.find((c) => c.method === "directory.shop-call")?.params.shop_address;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("resolving a link to an offering", () => {
  it("returns a record that verifies and names the link's owner and id", async () => {
    stubRpc(handlers({ envelope: ENVELOPE }));
    const result = await resolveIntentLink(LINK, "did:key:zShop", OWN);
    expect(result).toEqual({ envelope: ENVELOPE, verdict: verdict() });
  });

  it("calls the hint, and the own address when there is none", async () => {
    const hinted = stubRpc(handlers({ envelope: ENVELOPE }));
    await resolveIntentLink(LINK, "did:key:zHint", OWN);
    expect(shopAddress(hinted)).toBe("did:key:zHint");

    const own = stubRpc(handlers({ envelope: ENVELOPE }));
    await resolveIntentLink(LINK, undefined, OWN);
    expect(shopAddress(own)).toBe(OWN);
  });

  it("sends the link text to shop.resolve", async () => {
    const calls = stubRpc(handlers({ envelope: ENVELOPE }));
    await resolveIntentLink(LINK, "did:key:zShop", OWN);
    const call = calls.find((c) => c.method === "directory.shop-call");
    expect(call?.params.method).toBe("shop.resolve");
    expect(call?.params.input).toEqual({ link: "roym:did:key:zBob/intent/int_1" });
  });

  it("calls a verified record with another issuer a mismatch", async () => {
    stubRpc(handlers({ envelope: ENVELOPE }, verdict({ issuer: "did:key:zOther" })));
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "mismatch" });
  });

  it("calls a verified record with another id a mismatch", async () => {
    stubRpc(
      handlers({ envelope: ENVELOPE }, verdict({ payload: { intent_id: "int_2", status: "active" } })),
    );
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "mismatch" });
  });

  it("calls a withdrawn record a mismatch", async () => {
    stubRpc(
      handlers({ envelope: ENVELOPE }, verdict({ payload: { intent_id: "int_1", status: "withdrawn" } })),
    );
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "mismatch" });
  });

  it("calls a record that does not verify a mismatch", async () => {
    stubRpc(handlers({ envelope: ENVELOPE }, verdict({ verified: false })));
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "mismatch" });
  });

  it("calls a remote record-not-found not-found", async () => {
    stubRpc(
      handlers(
        new RpcError(-32602, "no such record", "Other", { code: "record-not-found" }),
      ),
    );
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "not-found" });
  });

  it("calls a shop that cannot be reached unreachable", async () => {
    stubRpc(
      handlers(new RpcError(-32603, "unreachable", "Other", { code: "shop-unreachable" })),
    );
    expect(await resolveIntentLink(LINK, "did:key:zShop", OWN)).toEqual({ failed: "unreachable" });
  });

  it("has nowhere to call with no hint and no own address", async () => {
    const calls = stubRpc(handlers({ envelope: ENVELOPE }));
    expect(await resolveIntentLink(LINK, undefined, "")).toEqual({ failed: "unreachable" });
    expect(calls).toHaveLength(0);
  });
});

describe("resolving a storefront", () => {
  it("returns the storefront of the link's owner", async () => {
    const storefrontVerdict = {
      verified: true,
      issuer: BOB,
      payload: { name: "बॉब के कुर्ते" },
    };
    const calls = stubRpc(handlers({ envelope: ENVELOPE }, storefrontVerdict));
    const result = await resolveStorefront(BOB, "did:key:zShop");
    expect(result).toEqual({ envelope: ENVELOPE, verdict: storefrontVerdict });
    const call = calls.find((c) => c.method === "directory.shop-call");
    expect(call?.params.input).toEqual({
      link: `roym:${BOB}/storefront/${storefrontLink(BOB).id}`,
    });
  });

  it("calls another issuer a mismatch", async () => {
    stubRpc(
      handlers({ envelope: ENVELOPE }, { verified: true, issuer: "did:key:zOther", payload: {} }),
    );
    expect(await resolveStorefront(BOB, "did:key:zShop")).toEqual({ failed: "mismatch" });
  });

  it("calls a storefront that does not verify a mismatch", async () => {
    stubRpc(handlers({ envelope: ENVELOPE }, { verified: false }));
    expect(await resolveStorefront(BOB, "did:key:zShop")).toEqual({ failed: "mismatch" });
  });
});
