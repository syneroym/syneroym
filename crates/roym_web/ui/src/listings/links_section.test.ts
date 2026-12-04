import { afterEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { linksSection, type ListingOption } from "./links_section";

const OWN = "did:key:zMe";
const LISTINGS: ListingOption[] = [
  { intent_id: "int_1", slug: "cotton-kurta", title: "Cotton kurta" },
  { intent_id: "int_2", slug: "cotton-scarf", title: "Cotton scarf" },
];

afterEach(async () => {
  await activate("en");
});

function addRow(section: ReturnType<typeof linksSection>): HTMLElement {
  section.element.querySelector<HTMLButtonElement>(".listing-link-add-btn")!.click();
  return section.element.querySelector<HTMLElement>(".listing-link-row")!;
}

describe("the related listings part", () => {
  it("offers the four relation codes with their labels", () => {
    const section = linksSection(OWN, () => LISTINGS);
    const row = addRow(section);
    const relation = row.querySelector<HTMLSelectElement>(".listing-link-relation")!;
    expect([...relation.options].map((o) => o.value)).toEqual([
      "related",
      "accessory",
      "alternative",
      "part-of",
    ]);
    expect([...relation.options].map((o) => o.textContent)).toEqual([
      "Related",
      "Accessory",
      "Alternative",
      "Part of",
    ]);
  });

  it("does not offer the listing whose slug is being edited", () => {
    const section = linksSection(OWN, () => LISTINGS, () => "cotton-kurta");
    const row = addRow(section);
    const target = row.querySelector<HTMLSelectElement>(".listing-link-target")!;
    expect([...target.options].map((o) => o.value)).toEqual(["int_2"]);
  });

  it("offers every listing while the slug is empty", () => {
    const section = linksSection(OWN, () => LISTINGS, () => "  ");
    const row = addRow(section);
    const target = row.querySelector<HTMLSelectElement>(".listing-link-target")!;
    expect([...target.options].map((o) => o.value)).toEqual(["int_1", "int_2"]);
  });

  it("builds an own link with no hint", () => {
    const section = linksSection(OWN, () => LISTINGS);
    const row = addRow(section);
    row.querySelector<HTMLSelectElement>(".listing-link-target")!.value = "int_2";
    row.querySelector<HTMLSelectElement>(".listing-link-relation")!.value = "accessory";
    expect(section.read()).toEqual([
      { relation: "accessory", link: "roym:did:key:zMe/intent/int_2" },
    ]);
  });

  it("adds nothing when the person has no other listing", () => {
    const section = linksSection(OWN, () => [LISTINGS[0]], () => "cotton-kurta");
    section.element.querySelector<HTMLButtonElement>(".listing-link-add-btn")!.click();
    expect(section.element.querySelectorAll(".listing-link-row")).toHaveLength(0);
  });

  it("Remove drops a row", () => {
    const section = linksSection(OWN, () => LISTINGS);
    addRow(section);
    addRow(section);
    expect(section.element.querySelectorAll(".listing-link-row")).toHaveLength(2);
    section.element.querySelector<HTMLButtonElement>(".listing-link-remove-btn")!.click();
    expect(section.element.querySelectorAll(".listing-link-row")).toHaveLength(1);
    expect(section.read()).toHaveLength(1);
  });
});
