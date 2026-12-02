import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { MAX_VARIANT_ROWS, variantsSection } from "./variants_section";

function add(section: ReturnType<typeof variantsSection>): void {
  section.element.querySelector<HTMLButtonElement>(".listing-variant-add-btn")!.click();
}

describe("the kinds and sizes section", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(async () => {
    await activate("en");
  });

  it("derives the code from the first label and keeps it when the label changes", () => {
    const section = variantsSection();
    add(section);
    const row = section.element.querySelector(".listing-variant-row")!;
    const code = row.querySelector<HTMLInputElement>(".listing-variant-id")!;
    expect(code.value).toBe("v1");
    const label = row.querySelector<HTMLInputElement>(".listing-variant-label")!;
    label.value = "Medium";
    label.dispatchEvent(new Event("input"));
    expect(code.value).toBe("medium");
    label.value = "Large";
    label.dispatchEvent(new Event("input"));
    expect(code.value).toBe("medium");
  });

  it("keeps the ids of the rows when another row is added", () => {
    const section = variantsSection();
    add(section);
    add(section);
    const codes = [...section.element.querySelectorAll<HTMLInputElement>(".listing-variant-id")].map(
      (input) => input.value,
    );
    expect(codes).toEqual(["v1", "v2"]);
  });

  it("gives a new row the lowest free v<n> when another row already holds one", () => {
    const section = variantsSection();
    add(section);
    const first = section.element.querySelector<HTMLInputElement>(".listing-variant-id")!;
    first.value = "v2";
    add(section);
    const codes = [...section.element.querySelectorAll<HTMLInputElement>(".listing-variant-id")].map(
      (input) => input.value,
    );
    expect(codes).toEqual(["v2", "v1"]);
  });

  it("gives the second row a v<n> id when its label equals the first's", () => {
    const section = variantsSection();
    add(section);
    add(section);
    const rows = [...section.element.querySelectorAll(".listing-variant-row")];
    const firstLabel = rows[0].querySelector<HTMLInputElement>(".listing-variant-label")!;
    const secondLabel = rows[1].querySelector<HTMLInputElement>(".listing-variant-label")!;
    firstLabel.value = "Size M";
    firstLabel.dispatchEvent(new Event("input"));
    secondLabel.value = "Size M";
    secondLabel.dispatchEvent(new Event("input"));
    const codes = [...section.element.querySelectorAll<HTMLInputElement>(".listing-variant-id")].map(
      (input) => input.value,
    );
    expect(codes).toEqual(["size-m", "v1"]);
  });

  it("removes a row", () => {
    const section = variantsSection();
    add(section);
    expect(section.count()).toBe(1);
    section.element.querySelector<HTMLButtonElement>(".listing-variant-remove-btn")!.click();
    expect(section.count()).toBe(0);
  });

  it("stops at the largest number of rows", () => {
    const section = variantsSection();
    for (let i = 0; i < MAX_VARIANT_ROWS + 1; i += 1) add(section);
    expect(section.count()).toBe(MAX_VARIANT_ROWS);
  });

  it("keeps every control's text in a row when a number cannot be read", () => {
    const section = variantsSection();
    add(section);
    section.setCategories(["taxi", "clothing"]);
    section.element.querySelector<HTMLSelectElement>(
      ".listing-variant-attribute-fabric",
    )!.value = "cotton";
    section.element.querySelector<HTMLInputElement>(
      ".listing-variant-attribute-seats",
    )!.value = "4.5";

    expect(() => section.setCategories(["taxi", "clothing", "footwear"])).not.toThrow();
    expect(
      section.element.querySelector<HTMLSelectElement>(
        ".listing-variant-attribute-fabric",
      )!.value,
    ).toBe("cotton");
    expect(
      section.element.querySelector<HTMLInputElement>(
        ".listing-variant-attribute-seats",
      )!.value,
    ).toBe("4.5");
  });

  it("reads each row with its code", () => {
    const section = variantsSection();
    add(section);
    const row = section.element.querySelector(".listing-variant-row")!;
    row.querySelector<HTMLInputElement>(".listing-variant-label")!.value = "Size L";
    row.querySelector<HTMLInputElement>(".listing-variant-amount")!.value = "13.00";
    row.querySelector<HTMLInputElement>(".listing-variant-sku")!.value = "SKU-9";
    expect(section.read()).toEqual([
      { variant_id: "v1", label: "Size L", amount: "13.00", sku: "SKU-9", attributes: [] },
    ]);
  });
});
