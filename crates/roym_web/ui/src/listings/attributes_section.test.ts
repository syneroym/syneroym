import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { attributesSection } from "./attributes_section";

describe("the listing's attribute section", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(async () => {
    await activate("en");
  });

  it("shows the attributes of the chosen categories", () => {
    const section = attributesSection();
    section.setCategories(["clothing"]);
    expect(section.element.querySelector(".listing-attribute-fabric")).not.toBeNull();
    expect(section.element.querySelector(".listing-attribute-home-visit")).toBeNull();
  });

  it("keeps a value of a code that is still shown", () => {
    const section = attributesSection();
    section.setCategories(["clothing"]);
    section.element.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!.value = "cotton";
    section.setCategories(["clothing", "footwear"]);
    expect(section.read()).toContainEqual({ code: "fabric", value: "cotton" });
  });

  it("keeps every control's text when a number cannot be read", () => {
    const section = attributesSection();
    section.setCategories(["taxi", "clothing"]);
    section.element.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!.value = "cotton";
    section.element.querySelector<HTMLInputElement>(".listing-attribute-seats")!.value = "4.5";

    expect(() => section.setCategories(["taxi", "clothing", "footwear"])).not.toThrow();
    expect(section.element.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!.value).toBe(
      "cotton",
    );
    expect(section.element.querySelector<HTMLInputElement>(".listing-attribute-seats")!.value).toBe(
      "4.5",
    );
  });

  it("drops a value of a code that is no longer shown", () => {
    const section = attributesSection();
    section.setCategories(["clothing"]);
    section.element.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!.value = "cotton";
    section.setCategories(["electronics"]);
    expect(section.read()).toEqual([]);
    expect(section.element.querySelector(".listing-attribute-brand")).not.toBeNull();
  });
});
