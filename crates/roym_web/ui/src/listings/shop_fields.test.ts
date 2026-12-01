import { describe, expect, it } from "vitest";
import { activeNote, shopAddressField } from "./shop_fields";

describe("the shop address field", () => {
  it("the shop address goes into the form", () => {
    const field = shopAddressField();
    expect(field.element.querySelector(".listing-shop-address-input")).toBe(field.input);
    field.input.value = "did:key:zShop";
    expect(field.input.value).toBe("did:key:zShop");
  });

  it("starts from the stored value", () => {
    const field = shopAddressField("did:key:zStored");
    expect(field.input.value).toBe("did:key:zStored");
  });

  it("the active note says who may see the listing", () => {
    expect(activeNote().textContent).toContain("shop address");
  });
});
