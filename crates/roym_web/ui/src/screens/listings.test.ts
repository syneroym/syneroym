import { afterEach, describe, expect, it, vi } from "vitest";
import HINDI from "../i18n/hi.ftl?raw";
import { activate, activateWith } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { clearImageCache } from "../images/cache";
import { bytesToBase64url } from "../images/codec";
import { stubRpc } from "../testing/stub-rpc";
import { PAYMENT_METHODS, unitLabel, UNITS } from "../taxonomy/taxonomy";
import { renderListings, verifyParams } from "./listings.js";

describe("listings verifyParams", () => {
  it("never sends an object and sends trimmed text", () => {
    const raw = '  {"envelope": "test"}  \n';
    const params = verifyParams(raw);
    expect(typeof params.envelope).toBe("string");
    expect(params.envelope).toBe('{"envelope": "test"}');
  });
});

describe("the listing list", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    await activate("en");
  });

  function row(status: string) {
    return {
      intent_id: "l1",
      slug: "Zq-slug",
      title: "Zq-title",
      status,
      record_id: "r1",
      updated_at_secs: 1,
      version_count: 2,
    };
  }

  async function statusWords(...statuses: string[]): Promise<string[]> {
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: statuses.map(row) }),
      "availability.list": () => ({ slots: [] }),
    });
    const host = document.createElement("div");
    await renderListings(host);
    return [...host.querySelectorAll(".listing-status")].map((el) => el.textContent ?? "");
  }

  it("shows a status as its code in English", async () => {
    expect(await statusWords("active", "draft")).toEqual(["active", "draft"]);
  });

  it("shows a status as a Hindi word, and a status it does not know as it came", async () => {
    await activateWith("hi", { hi: async () => HINDI });
    const words = await statusWords("active", "constructor", "toString", "__proto__");
    expect(words[0]).toMatch(/[ऀ-ॿ]/);
    expect(words.slice(1)).toEqual(["constructor", "toString", "__proto__"]);
  });

  it("keeps the code as the option value and shows a word in the option", async () => {
    await activateWith("hi", { hi: async () => HINDI });
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);
    const options = [...host.querySelectorAll<HTMLOptionElement>(".listing-editor select option")];
    expect(options.map((o) => o.value)).toContain("per-hour");
    const draft = options.find((o) => o.value === "draft");
    expect(draft?.textContent).toMatch(/[ऀ-ॿ]/);
  });

  it("gives every option of the editor tables a Hindi word that differs from English", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    async function labels(): Promise<string[]> {
      const host = document.createElement("div");
      await renderListings(host);
      const wanted = ["enquiry", "per-hour", "refurbished", "on-agreement", "active"];
      return [...host.querySelectorAll<HTMLOptionElement>(".listing-editor select option")]
        .filter((o) => wanted.includes(o.value))
        .map((o) => `${o.value}=${o.textContent}`);
    }
    const english = await labels();
    expect(english).toHaveLength(5);
    await activateWith("hi", { hi: async () => HINDI });
    const hindi = await labels();
    expect(hindi).toHaveLength(5);
    hindi.forEach((entry, i) => {
      expect(entry.split("=")[0]).toBe(english[i].split("=")[0]);
      expect(entry.split("=")[1]).not.toBe(english[i].split("=")[1]);
    });
  });

  it("keeps the same three booking choices, outside the booking block", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);
    const mode = host.querySelector<HTMLSelectElement>(".listing-mode-select");
    expect([...(mode?.options ?? [])].map((o) => o.value)).toEqual(["enquiry", "slots", "order"]);
    expect(mode?.value).toBe("enquiry");
    expect(host.querySelector(".block-booking")?.contains(mode ?? null)).toBe(false);
  });

  it("switches the booking block on and locks it while slots are picked", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);
    const mode = host.querySelector<HTMLSelectElement>(".listing-mode-select")!;
    const box = host.querySelector<HTMLInputElement>(".block-booking .block-enabled")!;
    expect(box.checked).toBe(false);
    expect(box.disabled).toBe(false);

    mode.value = "slots";
    mode.dispatchEvent(new Event("change"));
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(true);

    mode.value = "order";
    mode.dispatchEvent(new Event("change"));
    expect(box.disabled).toBe(false);
    expect(box.checked).toBe(true);
  });

  it("unit list starts at piece and has one option per unit with its label", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);
    const productBlock = host.querySelector(".block-product");
    const unitSelect = productBlock?.querySelector("select");
    expect(unitSelect).not.toBeNull();
    expect(unitSelect?.value).toBe("piece");
    const options = [...(unitSelect?.querySelectorAll("option") ?? [])];
    expect(options.map((o) => o.value)).toEqual([...UNITS]);
    expect(options.map((o) => o.textContent)).toEqual(UNITS.map((u) => unitLabel(u)));
  });

  it("sends the price and the accepted money in list order on save", async () => {
    let savedParams: Record<string, unknown> | undefined;
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [] }),
      "intent.set": (params) => {
        savedParams = params;
        return { intent_id: "l1", record_id: "r1", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);

    // Verify all payment methods are present as checkboxes
    const methodBoxes = [...host.querySelectorAll<HTMLInputElement>(".accepts-methods input[type='checkbox']")];
    expect(methodBoxes.map((b) => b.value)).toEqual([...PAYMENT_METHODS]);

    const title = host.querySelector<HTMLInputElement>(".listing-title-input")!;
    title.value = "Test Title";

    // Category picker: pick "plumbing"
    const filter = host.querySelector<HTMLInputElement>(".listing-categories-input .picker-filter")!;
    filter.value = "Plumbing";
    filter.dispatchEvent(new Event("input"));
    const opt = host.querySelector<HTMLButtonElement>('.picker-option[data-code="plumbing"]')!;
    opt.click();

    // Enable the price block and the money entry.
    const priceBlock = host.querySelector(".block-price")!;
    const priceEnabled = priceBlock.querySelector<HTMLInputElement>(".block-enabled")!;
    priceEnabled.checked = true;
    const amountInput = priceBlock.querySelector<HTMLInputElement>(".price-amount-input")!;
    amountInput.value = "10.00";
    const acceptsBlock = host.querySelector(".block-accepts")!;
    acceptsBlock.querySelector<HTMLInputElement>(".accepts-currency-toggle")!.checked = true;
    acceptsBlock.querySelector<HTMLInputElement>(".accepts-payee-input")!.value = "A. Gardener";

    // Tick upi and cash out of order
    const upiBox = acceptsBlock.querySelector<HTMLInputElement>(".accepts-method-upi")!;
    const cashBox = acceptsBlock.querySelector<HTMLInputElement>(".accepts-method-cash")!;
    upiBox.checked = true;
    cashBox.checked = true;

    const saveBtn = host.querySelector<HTMLButtonElement>(".save-listing")!;
    saveBtn.click();
    await vi.waitFor(() => expect(savedParams).toBeDefined());

    expect(savedParams!.categories).toEqual(["plumbing"]);
    const price = savedParams!.price as Record<string, unknown>;
    expect(price.amount_minor).toBe(1000);
    expect(savedParams!.accepts).toEqual([
      { kind: "currency", methods: ["cash", "upi"], payee: "A. Gardener" },
    ]);
  });

  it("status select has class listing-status-select and translation rows add/remove/cap at 4", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);

    const statusSel = host.querySelector(".listing-status-select");
    expect(statusSel).not.toBeNull();

    const addBtn = host.querySelector<HTMLButtonElement>(".listing-translation-add-btn")!;
    expect(addBtn).not.toBeNull();
    expect(addBtn.disabled).toBe(false);

    expect(host.querySelectorAll(".listing-translation-row")).toHaveLength(0);

    // Add row 1
    addBtn.click();
    expect(host.querySelectorAll(".listing-translation-row")).toHaveLength(1);
    expect(addBtn.disabled).toBe(false);

    // Add row 2, 3, 4
    addBtn.click();
    addBtn.click();
    addBtn.click();
    expect(host.querySelectorAll(".listing-translation-row")).toHaveLength(4);
    expect(addBtn.disabled).toBe(true);

    // Remove one row
    const rmBtn = host.querySelector<HTMLButtonElement>(".listing-translation-remove-btn")!;
    rmBtn.click();
    expect(host.querySelectorAll(".listing-translation-row")).toHaveLength(3);
    expect(addBtn.disabled).toBe(false);
  });

  it("shows the cap line while a tap waits for a place", async () => {
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [row("active")] }),
      "deal.as-listed-status": () => ({
        instant_cap: 2,
        open_instant: [],
        waiting: [{ enquiry_record_id: "rec_enq", reason: "cap-reached" }],
      }),
    });
    const host = document.createElement("div");
    await renderListings(host);
    await vi.waitFor(() => {
      const line = host.querySelector(".as-listed-limit-line");
      expect(line?.textContent).toContain("limit of 2 open instant agreements");
    });
  });

  it("cancels each open instant agreement and counts only the ones that worked", async () => {
    const cancelled: string[] = [];
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [row("active")] }),
      "deal.as-listed-status": () => ({
        instant_cap: 5,
        open_instant: ["rec_a", "rec_b"],
        waiting: [],
      }),
      "agreement.cancel": (params) => {
        const agreement = String(params.agreement);
        cancelled.push(agreement);
        if (agreement === "rec_b") {
          throw new RpcError(-32602, "commitment-moved", "Other");
        }
        return { state: "cancelled" };
      },
    });

    const host = document.createElement("div");
    await renderListings(host);
    await vi.waitFor(() => {
      expect(host.querySelector(".as-listed-cancel-open")).not.toBeNull();
    });

    host.querySelector<HTMLButtonElement>(".as-listed-cancel-open")!.click();
    host.querySelector<HTMLButtonElement>(".as-listed-cancel-confirm")!.click();

    await vi.waitFor(() => {
      const result = host.querySelector(".as-listed-cancel-result");
      expect(result?.textContent).toContain("Cancelled 1");
    });
    expect(cancelled).toEqual(["rec_a", "rec_b"]);
  });
});

describe("the listing notification checkbox", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    await activate("en");
  });

  it("starts unticked and sends notify true when ticked", async () => {
    const sent: Record<string, unknown>[] = [];
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [] }),
      "availability.list": () => ({ slots: [] }),
      "intent.set": (params) => {
        sent.push(params);
        return { intent_id: "l1", record_id: "r1", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);
    const box = host.querySelector<HTMLInputElement>(".listing-notify")!;
    expect(box.checked).toBe(false);
    host.querySelector<HTMLInputElement>(".listing-title-input")!.value = "Cotton kurta";
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0].notify).toBe(false);
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLButtonElement>(".save-listing")!.disabled).toBe(false),
    );
    box.checked = true;
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1].notify).toBe(true);
  });
});

describe("listings and their images", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    clearImageCache();
    await activate("en");
  });

  async function hashOf(bytes: Uint8Array): Promise<string> {
    const digest = await crypto.subtle.digest("SHA-256", bytes as unknown as BufferSource);
    return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
  }

  async function rowWithImage() {
    const bytes = new Uint8Array([0xff, 0xd8, 0xff, 0xd9]);
    const hash = await hashOf(bytes);
    return {
      row: {
        intent_id: "l1",
        slug: "cotton-kurta",
        title: "Cotton kurta",
        status: "active",
        record_id: "r1",
        updated_at_secs: 1,
        version_count: 1,
        thumb_hash: hash,
      },
      answer: {
        hash,
        media_type: "image/jpeg",
        bytes: bytes.length,
        offset: 0,
        data: bytesToBase64url(bytes),
        done: true,
      },
    };
  }

  it("a row shows its first image", async () => {
    const { row, answer } = await rowWithImage();
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [row] }),
      "availability.list": () => ({ slots: [] }),
      "intent.image-get": () => answer,
    });
    const host = document.createElement("div");
    await renderListings(host);
    await vi.waitFor(() =>
      expect(host.querySelector(".listing-row img")?.getAttribute("src")).toMatch(
        /^data:image\/jpeg;base64,/,
      ),
    );
  });

  it("a missing image shows image missing", async () => {
    const { row } = await rowWithImage();
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [row] }),
      "availability.list": () => ({ slots: [] }),
      "intent.image-get": () => {
        throw new RpcError(-32602, "no such image", "Other", { code: "image-not-found" });
      },
    });
    const host = document.createElement("div");
    await renderListings(host);
    await vi.waitFor(() =>
      expect(host.querySelector(".listing-image-missing")).not.toBeNull(),
    );
  });

  it("the active note is shown", async () => {
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [] }),
      "availability.list": () => ({ slots: [] }),
    });
    const host = document.createElement("div");
    await renderListings(host);
    expect(host.querySelector(".listing-active-note")?.textContent).toContain("shop address");
  });
});

describe("the listing editor with related listings", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    await activate("en");
  });

  function listing(intentId: string, slug: string, title: string) {
    return {
      intent_id: intentId,
      slug,
      title,
      status: "active",
      record_id: `r-${intentId}`,
      updated_at_secs: 1,
      version_count: 1,
    };
  }

  it("does not offer the listing whose slug is typed", async () => {
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({
        intents: [listing("l1", "cotton-kurta", "Cotton kurta"), listing("l2", "cotton-scarf", "Cotton scarf")],
      }),
    });
    const host = document.createElement("div");
    await renderListings(host, "did:key:zMe");
    host.querySelector<HTMLInputElement>(".listing-slug-input")!.value = "cotton-kurta";

    host.querySelector<HTMLButtonElement>(".listing-link-add-btn")!.click();
    const target = host.querySelector<HTMLSelectElement>(".listing-link-target")!;
    expect([...target.options].map((option) => option.value)).toEqual(["l2"]);
  });

  it("offers a listing saved after the panel loaded", async () => {
    let list = [listing("l1", "cotton-kurta", "Cotton kurta")];
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: list }),
      "intent.set": () => {
        list = [...list, listing("l_new", "new-scarf", "New scarf")];
        return { intent_id: "l_new", record_id: "r-l_new", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host, "did:key:zMe");
    expect(host.querySelectorAll(".storefront-featured-listing")).toHaveLength(1);

    host.querySelector<HTMLInputElement>(".listing-title-input")!.value = "New scarf";
    host.querySelector<HTMLInputElement>(".listing-slug-input")!.value = "new-scarf";
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();

    await vi.waitFor(() =>
      expect(host.querySelectorAll(".storefront-featured-listing")).toHaveLength(2),
    );
  });

  it("sends a link to one of the owner's own offerings", async () => {
    let savedParams: Record<string, unknown> | undefined;
    const first = {
      intent_id: "l1",
      slug: "Zq-slug",
      title: "Zq-title",
      status: "active",
      record_id: "r1",
      updated_at_secs: 1,
      version_count: 2,
    };
    const second = { ...first, intent_id: "l2", slug: "Zq-slug2", title: "Zq-other" };
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [first, second] }),
      "availability.list": () => ({ slots: [] }),
      "intent.set": (params) => {
        savedParams = params;
        return { intent_id: "l1", record_id: "r1", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host, "did:key:zMe");
    host.querySelector<HTMLInputElement>(".listing-title-input")!.value = "Zq-title";

    host.querySelector<HTMLButtonElement>(".listing-link-add-btn")!.click();
    const target = host.querySelector<HTMLSelectElement>(".listing-link-target")!;
    target.value = "l2";
    target.dispatchEvent(new Event("change"));

    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(savedParams).toBeDefined());
    expect(savedParams?.links).toEqual([
      { relation: "related", link: "roym:did:key:zMe/intent/l2" },
    ]);
  });
});

describe("the listing editor with kinds", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    await activate("en");
  });

  it("loads a saved offering and keeps its kind ids when it is saved again", async () => {
    const payload = {
      intent_id: "int_kurta",
      kind: "offer",
      slug: "cotton-kurta",
      title: "Cotton kurta",
      summary: "Old summary",
      lang: "en",
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      shop_address: "did:key:zShop",
      status: "active",
      price: { currency: "INR", model: "fixed", amount_minor: 120_000, tax_included: true },
      accepts: [{ kind: "currency", methods: ["cash"], payee: "Ravi" }],
      product: { unit: "piece", pack_size: 1, condition: "new" },
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: 20,
      attributes: [{ code: "fabric", value: "cotton" }],
      variants: [
        {
          variant_id: "size-m",
          label: { lang: "en", text: "Size M" },
          attributes: [{ code: "size", value: "m" }],
          amount_minor: 120_000,
        },
      ],
      links: [],
      images: [],
    };
    let saved: Record<string, unknown> | undefined;
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({
        intents: [
          {
            intent_id: "int_kurta",
            slug: "cotton-kurta",
            title: "Cotton kurta",
            status: "active",
            record_id: "r1",
            updated_at_secs: 1,
            version_count: 1,
          },
        ],
      }),
      "intent.get": () => ({ envelope: JSON.stringify({ payload }) }),
      "intent.set": (params) => {
        saved = params;
        return { intent_id: "int_kurta", record_id: "r2", version_count: 2 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);
    host.querySelector<HTMLButtonElement>(".edit-listing")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLInputElement>(".listing-title-input")?.value).toBe(
        "Cotton kurta",
      ),
    );
    expect(host.querySelector<HTMLInputElement>(".listing-variant-id")?.value).toBe("size-m");

    host.querySelector<HTMLInputElement>(".listing-summary-input")!.value = "New summary";
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(saved).toBeDefined());
    const variants = saved!.variants as Array<Record<string, unknown>>;
    expect(variants.map((variant) => variant.variant_id)).toEqual(["size-m"]);
    expect(variants[0].attributes).toEqual([{ code: "size", value: "m" }]);
    expect(saved!.attributes).toEqual([{ code: "fabric", value: "cotton" }]);
    expect(saved!.summary).toBe("New summary");
  });

  it("locks the slug while editing and offers a new listing", async () => {
    const payload = {
      intent_id: "int_kurta",
      kind: "offer",
      slug: "cotton-kurta",
      title: "Cotton kurta",
      summary: "",
      lang: "en",
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      status: "active",
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: 20,
    };
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({
        intents: [
          {
            intent_id: "int_kurta",
            slug: "cotton-kurta",
            title: "Cotton kurta",
            status: "active",
            record_id: "r1",
            updated_at_secs: 1,
            version_count: 1,
          },
        ],
      }),
      "intent.get": () => ({ envelope: JSON.stringify({ payload }) }),
      "deal.defaults-get": () => ({
        cancellation_terms: "Cancel default",
        refund_terms: "Refund default",
        dispute_path: "Dispute default",
        quote_valid_secs: 7200,
      }),
    });
    const host = document.createElement("div");
    await renderListings(host);
    const slug = host.querySelector<HTMLInputElement>(".listing-slug-input")!;
    host.querySelector<HTMLButtonElement>(".edit-listing")!.click();
    await vi.waitFor(() => expect(slug.value).toBe("cotton-kurta"));
    const bar = host.querySelector<HTMLElement>(".listing-edit-bar")!;
    expect(slug.readOnly).toBe(true);
    expect(bar.hidden).toBe(false);
    expect(bar.textContent).toContain("Cotton kurta");

    host.querySelector<HTMLButtonElement>(".listing-new-listing")!.click();
    expect(slug.readOnly).toBe(false);
    expect(slug.value).toBe("");
    expect(bar.hidden).toBe(true);
    expect(host.querySelector<HTMLInputElement>(".listing-title-input")!.value).toBe("");
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLInputElement>(".as-listed-cancellation")?.value).toBe(
        "Cancel default",
      ),
    );
    expect(host.querySelector<HTMLInputElement>(".as-listed-refund")?.value).toBe("Refund default");
    expect(host.querySelector<HTMLInputElement>(".as-listed-dispute")?.value).toBe("Dispute default");
    expect(host.querySelector<HTMLInputElement>(".as-listed-quote-hours")?.value).toBe("2");
  });

  it("saves a picture with no description without inventing one", async () => {
    const payload = {
      intent_id: "int_kurta",
      kind: "offer",
      slug: "cotton-kurta",
      title: "Cotton kurta",
      summary: "",
      lang: "en",
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      status: "active",
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: 20,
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
    };
    let saved: Record<string, unknown> | undefined;
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({
        intents: [
          {
            intent_id: "int_kurta",
            slug: "cotton-kurta",
            title: "Cotton kurta",
            status: "active",
            record_id: "r1",
            updated_at_secs: 1,
            version_count: 1,
          },
        ],
      }),
      "intent.get": () => ({ envelope: JSON.stringify({ payload }) }),
      "intent.set": (params) => {
        saved = params;
        return { intent_id: "int_kurta", record_id: "r2", version_count: 2 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);
    host.querySelector<HTMLButtonElement>(".edit-listing")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLInputElement>(".listing-image-alt")?.value).toBe(""),
    );
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(saved).toBeDefined());
    const images = saved!.images as Array<Record<string, unknown>>;
    expect(images[0].alt).toBe("");
    expect(images[0].lang).toBeUndefined();
  });

  it("turns the price on and makes the amount read-only when the first kind exists", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);

    host.querySelector<HTMLButtonElement>(".listing-variant-add-btn")!.click();
    const enabled = host.querySelector<HTMLInputElement>(".block-price .block-enabled")!;
    const amount = host.querySelector<HTMLInputElement>(".price-amount-input")!;
    expect(enabled.checked).toBe(true);
    expect(amount.readOnly).toBe(true);
    expect(host.querySelector(".listing-price-from-lowest")?.textContent).toContain(
      "From the lowest kind",
    );

    const rowAmount = host.querySelector<HTMLInputElement>(".listing-variant-amount")!;
    rowAmount.value = "12.00";
    rowAmount.dispatchEvent(new Event("input"));
    expect(amount.value).toBe("12.00");
  });

  it("shows the number message and does not save a malformed number", async () => {
    let saves = 0;
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [] }),
      "intent.set": () => {
        saves += 1;
        return { intent_id: "l1", record_id: "r1", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);

    const filter = host.querySelector<HTMLInputElement>(".listing-categories-input .picker-filter")!;
    filter.value = "Taxi";
    filter.dispatchEvent(new Event("input"));
    host.querySelector<HTMLButtonElement>('.picker-option[data-code="taxi"]')!.click();

    host.querySelector<HTMLInputElement>(".listing-attribute-seats")!.value = "4.5";
    host.querySelector<HTMLButtonElement>(".save-listing")!.click();

    const result = host.querySelector(".listing-save-result")!;
    await vi.waitFor(() => expect(result.textContent).toContain("whole number"));
    expect(saves).toBe(0);
  });

  it("redraws the amount when the currency changes", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);

    host.querySelector<HTMLButtonElement>(".listing-variant-add-btn")!.click();
    const rowAmount = host.querySelector<HTMLInputElement>(".listing-variant-amount")!;
    rowAmount.value = "1200";
    rowAmount.dispatchEvent(new Event("input"));
    const amount = host.querySelector<HTMLInputElement>(".price-amount-input")!;
    expect(amount.value).toBe("1200.00");

    const currency = host.querySelector<HTMLInputElement>(".price-currency-input")!;
    currency.value = "JPY";
    currency.dispatchEvent(new Event("change"));
    expect(amount.value).toBe("1200");
  });
});
