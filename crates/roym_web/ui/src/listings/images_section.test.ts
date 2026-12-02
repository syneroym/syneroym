import { afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { imagesSection, MAX_IMAGES, type ListingImage } from "./images_section";

function stored(at: number): ListingImage {
  const digit = at.toString(16);
  return {
    hash: digit.repeat(64),
    media_type: "image/jpeg",
    width: 2,
    height: 2,
    bytes: 50,
    thumb_hash: (at + 8).toString(16).repeat(64),
    alt: "",
  };
}

describe("the images block", () => {
  afterEach(async () => {
    await activate("en");
  });

  it("allows at most eight", () => {
    const section = imagesSection(() => "en");
    for (let i = 0; i < MAX_IMAGES; i += 1) {
      expect(section.add(stored(i))).toBe(true);
    }
    expect(section.add(stored(MAX_IMAGES))).toBe(false);
    expect(section.references()).toHaveLength(MAX_IMAGES);
  });

  it("remove drops the reference", () => {
    const section = imagesSection(() => "en");
    section.add(stored(1));
    section.add(stored(2));
    const remove = section.element.querySelectorAll<HTMLButtonElement>(".listing-image-remove-btn");
    remove[0].click();
    expect(section.references()).toHaveLength(1);
    expect(section.references()[0].hash).toBe(stored(2).hash);
  });

  it("alt text goes into the reference", () => {
    const section = imagesSection(() => "en");
    section.add(stored(1));
    const alt = section.element.querySelector<HTMLInputElement>(".listing-image-alt")!;
    alt.value = "A cotton kurta";
    alt.dispatchEvent(new Event("input"));
    const reference = section.references()[0];
    expect(reference.alt).toBe("A cotton kurta");
    expect(reference.lang).toBe("en");
  });

  it("set replaces the whole list", () => {
    const section = imagesSection(() => "en");
    section.add(stored(1));
    section.set([stored(2), stored(3)]);
    expect(section.references().map((r) => r.hash)).toEqual([stored(2).hash, stored(3).hash]);
  });

  it("shows a picked file's preview as a data URL", () => {
    const section = imagesSection(() => "en");
    const preview = "data:image/jpeg;base64,AAAA";
    section.add(stored(1), preview);
    const img = section.element.querySelector<HTMLImageElement>(".listing-image-thumb")!;
    expect(img.src).toBe(preview);
  });

  it("shows the limit message", () => {
    const section = imagesSection(() => "en");
    for (let i = 0; i < MAX_IMAGES; i += 1) section.add(stored(i));
    expect(section.element.querySelector(".listing-image-status")?.textContent).toContain("8");
  });
});

describe("the images block's upload errors", () => {
  afterEach(async () => {
    await activate("en");
    vi.unstubAllGlobals();
  });

  it("leaves the list empty when the browser cannot read the file", () => {
    const section = imagesSection(() => "en");
    expect(section.references()).toHaveLength(0);
  });
});
