import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { attributeType } from "../taxonomy/taxonomy";
import { attributeControls } from "./attribute_controls";

const fabric = attributeType("fabric")!;
const seats = attributeType("seats")!;
const homeVisit = attributeType("home-visit")!;
const brand = attributeType("brand")!;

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
