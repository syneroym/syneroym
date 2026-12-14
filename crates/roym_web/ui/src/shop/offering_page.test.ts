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

  function ownListing(id: string, title: string, status: string) {
    return { intent_id: id, title, status };
  }

  it("loads the link panel only when its button is pressed", async () => {
    let listed = 0;
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "intent.list": () => {
        listed += 1;
        return { intents: [ownListing("int_mine", "My scarf", "active")] };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    expect(listed).toBe(0);
    host.querySelector<HTMLButtonElement>(".shop-link-from-mine")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-link-own")).not.toBeNull());
    expect(listed).toBe(1);
  });

  it("links from my listing with the target's shop address as the hint", async () => {
    let saved: Record<string, unknown> | undefined;
    const mine = offerPayload({ intent_id: "int_mine", title: "My scarf" });
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "intent.list": () => ({
        intents: [
          ownListing("int_mine", "My scarf", "active"),
          ownListing("int_draft", "My draft", "draft"),
          ownListing("int_gone", "My old scarf", "withdrawn"),
        ],
      }),
      "intent.get": () => ({ envelope: envelopeFor(mine) }),
      "intent.set": (params) => {
        saved = params;
        return { intent_id: "int_mine", record_id: "r2", version_count: 2 };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    host.querySelector<HTMLButtonElement>(".shop-link-from-mine")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-link-own")).not.toBeNull());

    const own = host.querySelector<HTMLSelectElement>(".shop-link-own")!;
    expect([...own.options].map((option) => option.value)).toEqual(["int_mine", "int_draft"]);
    own.value = "int_mine";
    own.dispatchEvent(new Event("change"));
    const relation = host.querySelector<HTMLSelectElement>(".shop-link-relation")!;
    relation.value = "accessory";
    relation.dispatchEvent(new Event("change"));
    expect(host.querySelector(".shop-link-summary")?.textContent).toContain("Cotton kurta");
    expect(host.querySelector(".shop-link-summary")?.textContent).toContain("Accessory");

    host.querySelector<HTMLButtonElement>(".shop-link-save")!.click();
    await vi.waitFor(() => expect(saved).toBeDefined());
    expect(saved!.links).toEqual([
      {
        relation: "accessory",
        link: `roym:${OWNER}/intent/int_kurta`,
        shop_address: SHOP,
      },
    ]);
  });

  it("links from a listing whose picture has no description", async () => {
    let saved: Record<string, unknown> | undefined;
    const mine = offerPayload({
      intent_id: "int_mine",
      title: "My scarf",
      images: [
        {
          hash: "a".repeat(64),
          media_type: "image/jpeg",
          width: 2,
          height: 2,
          bytes: 4,
          thumb_hash: "b".repeat(64),
        },
      ],
    });
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "intent.list": () => ({ intents: [ownListing("int_mine", "My scarf", "active")] }),
      "intent.get": () => ({ envelope: envelopeFor(mine) }),
      "intent.set": (params) => {
        saved = params;
        return { intent_id: "int_mine", record_id: "r2", version_count: 2 };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    host.querySelector<HTMLButtonElement>(".shop-link-from-mine")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-link-save")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-link-save")!.click();
    await vi.waitFor(() => expect(saved).toBeDefined());
    expect(saved!.links).toEqual([
      {
        relation: "related",
        link: `roym:${OWNER}/intent/int_kurta`,
        shop_address: SHOP,
      },
    ]);
    const images = saved!.images as Array<Record<string, unknown>>;
    expect(images[0].alt).toBe("");
  });

  it("refuses a seventeenth link before it saves", async () => {
    let saves = 0;
    const links = Array.from({ length: 16 }, (_, index) => ({
      relation: "related",
      link: `roym:${OWNER}/intent/int_${index}`,
    }));
    const mine = offerPayload({ intent_id: "int_mine", title: "My scarf", links });
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "intent.list": () => ({ intents: [ownListing("int_mine", "My scarf", "active")] }),
      "intent.get": () => ({ envelope: envelopeFor(mine) }),
      "intent.set": () => {
        saves += 1;
        return { intent_id: "int_mine", record_id: "r2", version_count: 2 };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    host.querySelector<HTMLButtonElement>(".shop-link-from-mine")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-link-save")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-link-save")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".shop-link-result")?.textContent).toContain("16 links"),
    );
    expect(saves).toBe(0);
  });

  it("says to publish again when the listing is published", async () => {
    const mine = offerPayload({ intent_id: "int_mine", title: "My scarf" });
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "intent.list": () => ({ intents: [ownListing("int_mine", "My scarf", "active")] }),
      "intent.get": () => ({ envelope: envelopeFor(mine) }),
      "intent.set": () => ({ intent_id: "int_mine", record_id: "r2", version_count: 2 }),
      "directory.publications": () => ({
        publications: [{ intent_id: "int_mine" }],
      }),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    host.querySelector<HTMLButtonElement>(".shop-link-from-mine")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-link-save")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-link-save")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".shop-link-result")?.textContent).toContain("Publish again"),
    );
  });

  const HELD_PROMISE = {
    eep_id: "eep_1",
    version: 1,
    state: "live",
    issuer_did: OWNER,
    currency: "INR",
    face_value_minor: 20_000,
    record_id: "rec_eep_1",
  };

  it("offers a redeem button only with a live promise from the owner", async () => {
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "eep.list": () => ({ held: [HELD_PROMISE], issued: [] }),
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    expect(host.querySelector(".shop-demand-open")).not.toBeNull();

    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "eep.list": () => ({
        held: [{ ...HELD_PROMISE, issuer_did: "did:key:zOther" }],
        issued: [],
      }),
    });
    const other = document.createElement("div");
    await renderOfferingPage(other, WITH_ENVELOPE, () => {});
    expect(other.querySelector(".shop-demand-open")).toBeNull();
  });

  it("sends a demand with the profile's conversation address", async () => {
    let sent: Record<string, unknown> | null = null;
    stubRpc({
      "intent.verify": () => verify(offerPayload()),
      "eep.list": () => ({ held: [HELD_PROMISE], issued: [] }),
      "profile.get": () => ({
        envelope: JSON.stringify({ payload: { conversation_address: "did:key:zMyConv" } }),
      }),
      "demand.send": (params) => {
        sent = params as Record<string, unknown>;
        return { record_id: "rec_demand", answer_by_secs: 1_900_000_000 };
      },
    });
    const host = document.createElement("div");
    await renderOfferingPage(host, WITH_ENVELOPE, () => {});
    host.querySelector<HTMLButtonElement>(".shop-demand-open")!.click();
    const form = host.querySelector<HTMLFormElement>(".shop-demand-form")!;
    form.querySelector<HTMLTextAreaElement>(".shop-demand-note")!.value = "Please";
    form.querySelector<HTMLButtonElement>(".shop-demand-send")!.click();
    await vi.waitFor(() => expect(sent, host.textContent ?? "").not.toBeNull());
    expect(sent!.eep_id).toBe("eep_1");
    expect(sent!.conversation_address).toBe("did:key:zMyConv");
    expect(sent!.note).toEqual({ lang: "en", text: "Please" });
  });
 });
