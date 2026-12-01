import { afterEach, describe, expect, it, vi } from "vitest";
import { acceptsSection } from "./accepts_section";

afterEach(() => {
  vi.unstubAllGlobals();
});

function box(element: HTMLFieldSetElement, selector: string): HTMLInputElement {
  return element.querySelector<HTMLInputElement>(selector)!;
}

describe("acceptsSection", () => {
  it("returns one entry per ticked kind", () => {
    const section = acceptsSection();
    const element = section.element;

    box(element, ".accepts-currency-toggle").checked = true;
    box(element, ".accepts-method-cash").checked = true;
    element.querySelector<HTMLInputElement>(".accepts-payee-input")!.value = "A. Gardener";
    box(element, ".accepts-eep-toggle").checked = true;
    box(element, ".accepts-goods-toggle").checked = true;
    element.querySelector<HTMLButtonElement>('.accepts-categories .picker-option[data-code="plumbing"]')!.click();

    const read = section.read();
    expect(read.currency).toBe(true);
    expect(read.methods).toEqual(["cash"]);
    expect(read.payee).toBe("A. Gardener");
    expect(read.eep).toBe(true);
    expect(read.goods).toBe(true);
    expect(read.categories).toEqual(["plumbing"]);
  });

  it("reads nothing when no box is ticked", () => {
    const section = acceptsSection();
    expect(section.read()).toEqual({
      currency: false,
      methods: [],
      payee: "",
      eep: false,
      goods: false,
      categories: [],
    });
  });
});
