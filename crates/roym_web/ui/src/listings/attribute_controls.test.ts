import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { attributesFor, type RawAttribute } from "../taxonomy/taxonomy";
import { attributeControls } from "./attribute_controls";
import { ListingInputError } from "./input_error";

function attribute(code: string, categories: string[]): RawAttribute {
  const found = attributesFor(categories).find((candidate) => candidate.code === code);
  if (found === undefined) throw new Error(`the taxonomy does not define ${code}`);
  return found;
}

const fabric = attribute("fabric", ["clothing"]);
const seats = attribute("seats", ["taxi"]);
const homeVisit = attribute("home-visit", ["home-repair"]);
const brand = attribute("brand", ["electronics"]);

describe("attribute controls", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(async () => {
    await activate("en");
  });

  it("reads each type back as its JSON type", () => {
    const controls = attributeControls([fabric, seats, homeVisit, brand], "listing-attribute");
    controls.root.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!.value = "cotton";
    controls.root.querySelector<HTMLInputElement>(".listing-attribute-seats")!.value = "4";
    controls.root.querySelector<HTMLSelectElement>(".listing-attribute-home-visit")!.value = "yes";
    controls.root.querySelector<HTMLInputElement>(".listing-attribute-brand")!.value = "Acme";

    expect(controls.read()).toEqual([
      { code: "fabric", value: "cotton" },
      { code: "seats", value: 4 },
      { code: "home-visit", value: true },
      { code: "brand", value: "Acme" },
    ]);
  });

  it("reads a number as an exact integer and refuses a decimal or an unsafe one", () => {
    function read(raw: string) {
      const controls = attributeControls([seats], "listing-attribute");
      controls.root.querySelector<HTMLInputElement>(".listing-attribute-seats")!.value = raw;
      return controls.read();
    }

    expect(read("4")).toEqual([{ code: "seats", value: 4 }]);
    expect(read("1e3")).toEqual([{ code: "seats", value: 1000 }]);
    expect(() => read("4.5")).toThrow(ListingInputError);
    expect(() => read("9007199254740993")).toThrow(ListingInputError);
  });

  it("does not send an empty control", () => {
    const controls = attributeControls([fabric, seats, homeVisit, brand], "listing-attribute");
    controls.root.querySelector<HTMLInputElement>(".listing-attribute-brand")!.value = "Acme";
    expect(controls.read()).toEqual([{ code: "brand", value: "Acme" }]);
  });

  it("keeps a value it is given", () => {
    const controls = attributeControls(
      [fabric, seats],
      "listing-attribute",
      [
        { code: "fabric", value: "silk" },
        { code: "seats", value: 2 },
      ],
    );
    expect(controls.read()).toEqual([
      { code: "fabric", value: "silk" },
      { code: "seats", value: 2 },
    ]);
  });
});
