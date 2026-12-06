import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { bytesToBase64url } from "../images/codec";
import { formatMinor } from "../money";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { renderOfferingPage } from "../shop/offering_page";
import { envelopeFor, offerPayload } from "../testing/shop";

const OWNER = "did:key:zOwner";
const SHOP = "did:key:zShop";
const WITH_ID = { ownerDid: OWNER, shopAddress: SHOP, intentId: "int_kurta" };
const WITH_ENVELOPE = {
  ...WITH_ID,
  envelope: envelopeFor(offerPayload()),
};

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function verify(payload: object, canAgree = true) {
  return { verified: true, issuer: OWNER, payload, can_agree_as_listed: canAgree };
}

describe("the offering page", () => {
  it("loads the current version when opened with an id", async () => {
    stubRpc({
      "directory.shop-call": (params) => {
        if ((params as { method: string }).method === "shop.resolve") {
          return { envelope: envelopeFor(offerPayload()) };
        }
        throw new Error("unexpected call");
      },
      "intent.verify": () => verify(offerPayload()),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ID, () => {});
    expect(host.querySelector(".shop-offering-title")?.textContent).toBe("Cotton kurta");
  });

  it("makes no resolve call when a result passes its envelope", async () => {
    let calls = 0;
    stubRpc({
      "directory.shop-call": () => {
        calls += 1;
        throw new Error("should not resolve");
      },
      "intent.verify": () => verify(offerPayload()),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    expect(calls).toBe(0);
    expect(host.querySelector(".shop-offering-title")?.textContent).toBe("Cotton kurta");
  });

  it("says a withdrawn offering is no longer offered", async () => {
    stubRpc({
      "directory.shop-call": () =>
        new RpcError(-32602, "not found", "Other", { code: "record-not-found" }),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ID, () => {});
    expect(host.textContent).toContain("no longer offered");
  });

  it("shows labels, an unknown value, a wrongly typed value and the unit", async () => {
    const payload = offerPayload({
      attributes: [
        { code: "fabric", value: "cotton" },
        { code: "foo", value: "Bar" },
        { code: "seats", value: "four" },
      ],
      product: { unit: "piece" },
    });
    stubRpc({ "intent.verify": () => verify(payload) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    const text = host.textContent ?? "";
    expect(text).toContain("Fabric: Cotton");
    expect(text).toContain("foo: Bar");
    expect(text).toContain("seats: four");
    expect(text).toContain("per piece");
    expect(text).toContain(formatMinor(120_000, "INR"));
  });

  it("shows a variant label and amount", async () => {
    const payload = offerPayload({
      variants: [
        {
          variant_id: "m",
          label: { lang: "en", text: "Size M" },
          attributes: [],
          amount_minor: 120_000,
        },
      ],
    });
    stubRpc({ "intent.verify": () => verify(payload) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(host.querySelector(".shop-variant-label")?.textContent).toBe("Size M");
    expect(host.textContent).toContain(formatMinor(120_000, "INR"));
  });

  it("reads a picture only on a tap", async () => {
    const bytes = new Uint8Array([1, 2, 3]);
    const hash = "039058c6f2c0cb492c533b0a4d14ef77cc0f78abccced5287d84a1a2011cfb81";
    const payload = offerPayload({
      images: [
        {
          hash,
          media_type: "image/jpeg",
          width: 2,
          height: 2,
          bytes: bytes.length,
          thumb_hash: "b".repeat(64),
          alt: "Kurta",
        },
      ],
    });
    let reads = 0;
    stubRpc({
      "intent.verify": () => verify(payload),
      "directory.shop-call": () => {
        reads += 1;
        return {
          hash,
          media_type: "image/jpeg",
          bytes: bytes.length,
          offset: 0,
          data: bytesToBase64url(bytes),
          done: true,
        };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(reads).toBe(0);
    host.querySelector<HTMLButtonElement>(".shop-show-photo")!.click();
    await vi.waitFor(() => expect(host.querySelector("img.shop-picture")).not.toBeNull());
    expect(reads).toBe(1);
  });

  it("resolves a link only on a tap", async () => {
    const target = offerPayload({ intent_id: "int_target", title: "Target kurta" });
    const payload = offerPayload({
      links: [
        {
          relation: "related",
          link: `roym:${OWNER}/intent/int_target`,
          shop_address: "did:key:zTargetShop",
        },
      ],
    });
    let calls = 0;
    stubRpc({
      "intent.verify": (params) => {
        const envelope = (params as { envelope: string }).envelope;
        return verify(envelope.includes("int_target") ? target : payload);
      },
      "directory.shop-call": () => {
        calls += 1;
        return { envelope: envelopeFor(target) };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(calls).toBe(0);
    host.querySelector<HTMLButtonElement>(".shop-link-show")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".shop-link-out")?.textContent).toBe("Target kurta"),
    );
    expect(calls).toBe(1);
  });

  it("shows Ask alone on a slot offering", async () => {
    const payload = offerPayload({ extension: { id: "scheduling", version: 1 } });
    stubRpc({ "intent.verify": () => verify(payload) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(host.querySelector(".shop-offering-ask")).not.toBeNull();
    expect(host.querySelector(".shop-offering-agree")).toBeNull();
  });

  it("shows Agree as listed on a complete offering with no links field", async () => {
    const payload = offerPayload();
    delete payload["links"];
    stubRpc({ "intent.verify": () => verify(payload) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(host.querySelector(".shop-offering-ask")).not.toBeNull();
    expect(host.querySelector(".shop-offering-agree")).not.toBeNull();
  });

  it("follows the node verdict for Agree, not the payload", async () => {
    const payload = offerPayload();
    stubRpc({ "intent.verify": () => verify(payload, false) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(host.querySelector(".shop-offering-ask")).not.toBeNull();
    expect(host.querySelector(".shop-offering-agree")).toBeNull();
  });

  it("uses the loaded version's verdict when opened by id", async () => {
    const payload = offerPayload({
      price: { currency: "INR", model: "fixed", amount_minor: 120_000, tax_included: false },
    });
    stubRpc({
      "directory.shop-call": (params) => {
        if ((params as { method: string }).method === "shop.resolve") {
          return { envelope: envelopeFor(payload) };
        }
        throw new Error("unexpected call");
      },
      "intent.verify": () => verify(payload, false),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ID, canAgreeAsListed: true }, () => {});
    expect(host.querySelector(".shop-offering-ask")).not.toBeNull();
    expect(host.querySelector(".shop-offering-agree")).toBeNull();
  });

  it("draws no variant amount when the offering has no price", async () => {
    const payload = offerPayload({
      variants: [
        {
          variant_id: "m",
          label: { lang: "en", text: "Size M" },
          attributes: [],
          amount_minor: 120_000,
        },
      ],
    });
    delete payload["price"];
    stubRpc({ "intent.verify": () => verify(payload) });
    const host = document.createElement("div");
    await renderOfferingPage(host, { ...WITH_ENVELOPE, envelope: envelopeFor(payload) }, () => {});
    expect(host.querySelector(".shop-variant-label")?.textContent).toBe("Size M");
    expect(host.querySelector(".shop-variant-price")).toBeNull();
  });
});
