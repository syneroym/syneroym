import { afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc, type RecordedCall } from "../testing/stub-rpc";
import { listingErrorText } from "./editor_parts";
import { storefrontEditor } from "./storefront_editor";

interface Row {
  intent_id: string;
  slug: string;
  title: string;
  status: string;
}

function rows(count: number): Row[] {
  return Array.from({ length: count }, (_, at) => ({
    intent_id: `int_${at}`,
    slug: `listing-${at}`,
    title: `Listing ${at}`,
    status: "active",
  }));
}

function handle() {
  return (opts: {
    list?: Row[];
    saved?: { payload: Record<string, unknown> } | null;
    onSet?: (params: Record<string, unknown>) => unknown;
  } = {}) =>
    ({
      "storefront.get": () =>
        opts.saved ? { envelope: JSON.stringify(opts.saved) } : null,
      "intent.list": () => ({ intents: opts.list ?? [] }),
      "storefront.set": (params: Record<string, unknown>) =>
        opts.onSet ? opts.onSet(params) : { record_id: "rec_1", version_count: 1 },
    }) satisfies Parameters<typeof stubRpc>[0];
}

function editor() {
  const panel = storefrontEditor(async () => undefined);
  return panel;
}

function setParams(calls: RecordedCall[]): Record<string, unknown> | undefined {
  return calls.find((c) => c.method === "storefront.set")?.params;
}

afterEach(async () => {
  vi.unstubAllGlobals();
  await activate("en");
});

describe("the shop panel", () => {
  it("draws the note that says who may see the shop", async () => {
    stubRpc(handle()({ list: [] }));
    const panel = editor();
    await panel.load();
    const note = panel.element.querySelector(".shop-visible-note")?.textContent ?? "";
    expect(note).toContain("name");
    expect(note).toContain("shop address");
  });

  it("offers only active listings, and asks for a shop-sized page", async () => {
    const calls = stubRpc(handle()({ list: rows(2) }));
    const panel = editor();
    await panel.load();
    const ask = calls.find((c) => c.method === "intent.list");
    expect(ask?.params).toEqual({ status: "active", limit: 500 });
    expect(panel.element.querySelectorAll(".storefront-featured-listing")).toHaveLength(2);
  });

  it("notes that a full page was cut at 500", async () => {
    stubRpc(handle()({ list: rows(500) }));
    const panel = editor();
    await panel.load();
    expect(panel.element.querySelector(".storefront-list-note")?.textContent).toContain("500");
  });

  it("re-reads the active listings and keeps the ticks left", async () => {
    let list = rows(1);
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: list }),
      "storefront.set": () => ({ record_id: "rec_1", version_count: 1 }),
    });
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLInputElement>(".storefront-featured-listing")!.checked = true;
    list = [
      ...rows(1),
      { intent_id: "int_new", slug: "new", title: "New scarf", status: "active" },
    ];
    await panel.refreshListings();
    const boxes = [
      ...panel.element.querySelectorAll<HTMLInputElement>(".storefront-featured-listing"),
    ];
    expect(boxes.map((box) => box.value)).toEqual(["int_0", "int_new"]);
    expect(boxes[0].checked).toBe(true);
  });

  it("keeps the translations of an unchanged text", async () => {
    const about = {
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    };
    const sectionName = {
      lang: "en",
      text: "Summer",
      translations: [{ lang: "hi", text: "गर्मी" }],
    };
    const calls = stubRpc(
      handle()({
        list: rows(1),
        saved: {
          payload: {
            name: "Shop",
            lang: "en",
            about,
            collections: [{ name: sectionName, intent_ids: ["int_0"] }],
          },
        },
      }),
    );
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.about).toEqual(about);
    const collections = setParams(calls)?.collections as Array<{ name: unknown }>;
    expect(collections[0].name).toEqual(sectionName);
  });

  it("keeps a shown translation after the text changes", async () => {
    const about = {
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    };
    const calls = stubRpc(
      handle()({
        list: [],
        saved: { payload: { name: "Shop", lang: "en", about } },
      }),
    );
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLTextAreaElement>(".storefront-about")!.value =
      "Cotton and silk.";
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.about).toEqual({
      lang: "en",
      text: "Cotton and silk.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    });
  });

  it("shows a row per translation and keeps an edited one", async () => {
    const about = {
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    };
    const sectionName = {
      lang: "en",
      text: "Summer",
      translations: [{ lang: "hi", text: "गर्मी" }],
    };
    const calls = stubRpc(
      handle()({
        list: rows(1),
        saved: {
          payload: {
            name: "Shop",
            lang: "en",
            about,
            collections: [{ name: sectionName, intent_ids: ["int_0"] }],
          },
        },
      }),
    );
    const panel = editor();
    await panel.load();
    expect(panel.element.querySelectorAll(".storefront-about-translations .storefront-translation-row")).toHaveLength(
      1,
    );
    expect(
      panel.element.querySelectorAll(".storefront-section-translations .storefront-translation-row"),
    ).toHaveLength(1);
    panel.element.querySelector<HTMLInputElement>(
      ".storefront-about-translations .storefront-translation-text",
    )!.value = "केवल कपास, बदला हुआ।";
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.about).toEqual({
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास, बदला हुआ।" }],
    });
  });

  it("keeps a shop picture with no description empty", async () => {
    const calls = stubRpc(
      handle()({
        list: rows(1),
        saved: {
          payload: {
            name: "Shop",
            lang: "en",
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
          },
        },
      }),
    );
    const panel = editor();
    await panel.load();
    expect(
      panel.element.querySelector<HTMLInputElement>(".listing-image-alt")?.value,
    ).toBe("");
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    const images = setParams(calls)?.images as Array<Record<string, unknown>>;
    expect(images[0].alt).toBe("");
    expect(images[0].lang).toBeUndefined();
  });

  it("drops translations when the shop language changes", async () => {
    const about = {
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    };
    const sectionName = {
      lang: "en",
      text: "Summer",
      translations: [{ lang: "hi", text: "गर्मी" }],
    };
    const calls = stubRpc(
      handle()({
        list: rows(1),
        saved: {
          payload: {
            name: "Shop",
            lang: "en",
            about,
            collections: [{ name: sectionName, intent_ids: ["int_0"] }],
          },
        },
      }),
    );
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLSelectElement>(".storefront-lang")!.value = "hi";
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.about).toEqual({ lang: "hi", text: "Cotton only." });
    const collections = setParams(calls)?.collections as Array<{ name: unknown }>;
    expect(collections[0].name).toEqual({ lang: "hi", text: "Summer" });
  });

  it("leaves out a kept translation in the text's own language", async () => {
    const about = {
      lang: "en",
      text: "Cotton only.",
      translations: [
        { lang: "en", text: "Stale English." },
        { lang: "hi", text: "केवल कपास।" },
      ],
    };
    const calls = stubRpc(
      handle()({ list: [], saved: { payload: { name: "Shop", lang: "en", about } } }),
    );
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.about).toEqual({
      lang: "en",
      text: "Cotton only.",
      translations: [{ lang: "hi", text: "केवल कपास।" }],
    });
  });

  it("keeps a saved id that the cut page cannot show", async () => {
    const collections = [
      { name: { lang: "en", text: "Archive" }, intent_ids: ["int_hidden", "int_0"] },
    ];
    const calls = stubRpc(
      handle()({
        list: rows(500),
        saved: {
          payload: { name: "Shop", lang: "en", collections, featured: ["int_hidden"] },
        },
      }),
    );
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    const saved = setParams(calls)?.collections as Array<{ intent_ids: string[] }>;
    expect(saved[0].intent_ids).toEqual(["int_0", "int_hidden"]);
    expect(setParams(calls)?.featured).toEqual(["int_hidden"]);
  });

  it("loads a saved storefront into the fields", async () => {
    const payload = {
      name: "बॉब के कुर्ते",
      lang: "hi",
      about: { lang: "hi", text: "A stall of cotton kurtas." },
      images: [
        {
          hash: "a".repeat(64),
          media_type: "image/jpeg",
          width: 2,
          height: 2,
          bytes: 50,
          thumb_hash: "b".repeat(64),
          alt: "The stall",
          lang: "hi",
        },
      ],
      collections: [{ name: { lang: "hi", text: "Summer" }, intent_ids: ["int_1"] }],
      featured: ["int_1"],
    };
    stubRpc(handle()({ list: rows(2), saved: { payload } }));
    const panel = editor();
    await panel.load();
    expect(panel.element.querySelector<HTMLInputElement>(".storefront-name")?.value).toBe(
      "बॉब के कुर्ते",
    );
    expect(panel.element.querySelector<HTMLSelectElement>(".storefront-lang")?.value).toBe("hi");
    expect(panel.element.querySelector<HTMLTextAreaElement>(".storefront-about")?.value).toBe(
      "A stall of cotton kurtas.",
    );
    expect(panel.element.querySelectorAll(".listing-image-row")).toHaveLength(1);
    const section = panel.element.querySelector(".storefront-section")!;
    expect(section.querySelector<HTMLInputElement>(".storefront-section-name")?.value).toBe(
      "Summer",
    );
    expect(
      [...section.querySelectorAll<HTMLInputElement>(".storefront-section-listing")]
        .filter((box) => box.checked)
        .map((box) => box.value),
    ).toEqual(["int_1"]);
    expect(
      [...panel.element.querySelectorAll<HTMLInputElement>(".storefront-featured-listing")]
        .filter((box) => box.checked)
        .map((box) => box.value),
    ).toEqual(["int_1"]);
  });

  it("saves the name, language, about, sections in order and featured", async () => {
    const calls = stubRpc(handle()({ list: rows(3) }));
    const panel = editor();
    await panel.load();

    panel.element.querySelector<HTMLInputElement>(".storefront-name")!.value = "Bob's kurtas";
    panel.element.querySelector<HTMLSelectElement>(".storefront-lang")!.value = "hi";
    panel.element.querySelector<HTMLTextAreaElement>(".storefront-about")!.value = "Cotton only.";

    panel.element.querySelector<HTMLButtonElement>(".storefront-section-add")!.click();
    const section = panel.element.querySelector<HTMLElement>(".storefront-section")!;
    section.querySelector<HTMLInputElement>(".storefront-section-name")!.value = "Summer";
    const boxes = section.querySelectorAll<HTMLInputElement>(".storefront-section-listing");
    boxes[2].checked = true;
    boxes[0].checked = true;

    const featured = panel.element.querySelectorAll<HTMLInputElement>(
      ".storefront-featured-listing",
    );
    featured[1].checked = true;

    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());

    expect(setParams(calls)).toEqual({
      name: "Bob's kurtas",
      lang: "hi",
      about: { lang: "hi", text: "Cotton only." },
      images: [],
      collections: [
        {
          name: { lang: "hi", text: "Summer" },
          intent_ids: ["int_0", "int_2"],
        },
      ],
      featured: ["int_1"],
    });
  });

  it("saves the images it loaded", async () => {
    const image = {
      hash: "a".repeat(64),
      media_type: "image/jpeg",
      width: 2,
      height: 2,
      bytes: 50,
      thumb_hash: "b".repeat(64),
      alt: "",
    };
    const calls = stubRpc(handle()({ list: [], saved: { payload: { name: "Shop", lang: "en", images: [image] } } }));
    const panel = editor();
    await panel.load();
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() => expect(setParams(calls)).toBeDefined());
    expect(setParams(calls)?.images).toEqual([image]);
  });

  it("Add section and Remove add and drop a section", async () => {
    stubRpc(handle()({ list: rows(1) }));
    const panel = editor();
    await panel.load();
    const add = panel.element.querySelector<HTMLButtonElement>(".storefront-section-add")!;
    add.click();
    add.click();
    expect(panel.element.querySelectorAll(".storefront-section")).toHaveLength(2);
    panel.element.querySelector<HTMLButtonElement>(".storefront-section-remove")!.click();
    expect(panel.element.querySelectorAll(".storefront-section")).toHaveLength(1);
  });

  it("refuses more than 8 featured before it calls the node", async () => {
    const calls = stubRpc(handle()({ list: rows(9) }));
    const panel = editor();
    await panel.load();
    for (const box of panel.element.querySelectorAll<HTMLInputElement>(
      ".storefront-featured-listing",
    )) {
      box.checked = true;
    }
    panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
    await vi.waitFor(() =>
      expect(panel.element.querySelector(".storefront-save-result")?.textContent).not.toBe(""),
    );
    expect(panel.element.querySelector(".storefront-save-result")?.textContent).toContain(
      "At most 8 featured listings",
    );
    expect(calls.some((c) => c.method === "storefront.set")).toBe(false);
  });

  it("shows a message for each refusal code", async () => {
    const cases: Array<[string, string]> = [
      ["storefront-name", "name of 1 to 128 bytes"],
      ["storefront-intent-unknown", "not one of your active offerings"],
      ["shop-address-required", "shop address"],
    ];
    for (const [code, words] of cases) {
      stubRpc(
        handle()({
          list: [],
          onSet: () => new RpcError(-32602, "refused", "Other", { code }),
        }),
      );
      const panel = editor();
      await panel.load();
      panel.element.querySelector<HTMLInputElement>(".storefront-name")!.value = "Shop";
      panel.element.querySelector<HTMLButtonElement>(".storefront-save")!.click();
      await vi.waitFor(() =>
        expect(panel.element.querySelector(".storefront-save-result")?.textContent).not.toBe(""),
      );
      expect(panel.element.querySelector(".storefront-save-result")?.textContent).toContain(words);
      vi.unstubAllGlobals();
    }
  });

  it("names a link refusal in its own words", () => {
    const err = new RpcError(-32602, "refused", "Other", { code: "link-unknown" });
    expect(listingErrorText(err)).toContain("not one of your active offerings");
  });
});
