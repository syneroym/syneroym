import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { buildWantEditor } from "./editor";
import { bidNoticeWord, renderWantBids } from "./bids";
import { buildWantPublish } from "./publish";
import { renderWants } from "./screen";
import { renderQuote } from "../cards/templates/quote";
import { buildKindSwitch } from "../exchanges/kind_switch";
import { renderWantHit } from "../exchanges/want_hit";

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function fillEditor(root: HTMLElement) {
  root.querySelector<HTMLInputElement>(".want-title-input")!.value = "Rice";
  root.querySelector<HTMLInputElement>(".want-summary-input")!.value = "A bag";
  root.querySelector<HTMLTextAreaElement>(".want-description-input")!.value = "Any local rice";
  root.querySelector<HTMLInputElement>(".want-area-label")!.value = "Near the market";
  const cats = root.querySelector<HTMLElement>(".want-categories")!;
  const input = cats.querySelector<HTMLInputElement>(".picker-filter")!;
  input.value = "grain";
  input.dispatchEvent(new Event("input", { bubbles: true }));
  cats.querySelector<HTMLElement>(".picker-option")!.click();
}

describe("the want editor", () => {
  it("refuses a circle smaller than 1 km with the IN-5 message", async () => {
    const calls = stubRpc({});
    const editor = buildWantEditor(async () => {});
    fillEditor(editor.element);
    editor.element.querySelector<HTMLSelectElement>(".want-area-kind")!.value = "circle";
    editor.element.querySelector<HTMLSelectElement>(".want-area-kind")!.dispatchEvent(new Event("change"));
    editor.element.querySelector<HTMLInputElement>(".want-area-lat")!.value = "52.00";
    editor.element.querySelector<HTMLInputElement>(".want-area-lon")!.value = "13.00";
    editor.element.querySelector<HTMLInputElement>(".want-area-radius")!.value = "500";
    editor.element.querySelector<HTMLButtonElement>(".want-editor-submit")!.click();
    await vi.waitFor(() =>
      expect(editor.element.querySelector(".want-editor-error")?.textContent).toBe(
        "Choose a named place or a circle of at least 1 km, rounded to 0.01 degrees.",
      ),
    );
    expect(calls).toHaveLength(0);
  });

  it("sends the signed want fields with a rounded circle and no street address", async () => {
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "intent.set": (params) => {
        sent = params;
        return { intent_id: "int_w", record_id: "rec_w", version_count: 1 };
      },
    });
    const editor = buildWantEditor(async () => {});
    fillEditor(editor.element);
    editor.element.querySelector<HTMLSelectElement>(".want-area-kind")!.value = "circle";
    editor.element.querySelector<HTMLSelectElement>(".want-area-kind")!.dispatchEvent(new Event("change"));
    editor.element.querySelector<HTMLInputElement>(".want-area-lat")!.value = "52.016";
    editor.element.querySelector<HTMLInputElement>(".want-area-lon")!.value = "13.004";
    editor.element.querySelector<HTMLInputElement>(".want-area-radius")!.value = "2500";
    editor.element.querySelector<HTMLButtonElement>(".want-editor-submit")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent!.kind).toBe("want");
    expect(sent!.title).toBe("Rice");
    expect(sent!.notify).toBe(true);
    expect((sent!.want as Record<string, unknown>).area).toEqual({
      kind: "circle",
      lat_e6: 52_020_000,
      lon_e6: 13_000_000,
      radius_m: 2500,
    });
    const labels = [...editor.element.querySelectorAll(".want-address-warning")].map(
      (el) => el.textContent,
    );
    expect(labels).toContain("Do not write a street address. Everyone can read a published want.");
  });

  it("ticks the new-offerings box by default and sends a cleared box as false", async () => {
    const sent: Record<string, unknown>[] = [];
    stubRpc({
      "intent.set": (params) => {
        sent.push(params);
        return { intent_id: "int_w", record_id: "rec_w", version_count: 1 };
      },
    });
    const editor = buildWantEditor(async () => {});
    const box = editor.element.querySelector<HTMLInputElement>(".want-notify")!;
    expect(box.checked).toBe(true);
    fillEditor(editor.element);
    box.checked = false;
    editor.element.querySelector<HTMLButtonElement>(".want-editor-submit")!.click();
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0].notify).toBe(false);
  });
});

describe("the wants screen", () => {
  it("lists published rows, and Close shows pending declines", async () => {
    const calls = stubRpc({
      "intent.list": () => ({
        intents: [
          { intent_id: "int_w", title: "Rice", slug: "rice", status: "active", updated_at_secs: 1, version_count: 1 },
        ],
      }),
      "intent.get": () => ({
        envelope: JSON.stringify({ payload: { want: { closes_at_secs: 4_000_000_000 } } }),
      }),
      "exchange.published-to": () => ({
        rows: [{ address: "did:key:zEx", record_id: "rec_pub", published_at_secs: 2, withdrawn: false, withdrawal: { record_id: "rec_pub", tries: 2, stopped: true } }],
      }),
      "transaction.close-want": () => ({
        withdrawn_record_id: "rec_w2",
        declined: [],
        pending_declines: 3,
        already_closed: false,
      }),
      "exchange.sources": () => ({ sources: [] }),
      "transaction.bids": () => ({ intent_id: "int_w", latest_record_id: "rec_w", bids: [], truncated: false }),
    });
    vi.spyOn(window, "confirm").mockReturnValue(true);
    const host = document.createElement("div");
    await renderWants(host);
    expect(host.querySelector(".want-title")?.textContent).toBe("Rice");
    expect(host.querySelector(".want-published-stopped")?.textContent).toBe(
      "Withdrawal stopped after five tries",
    );
    host.querySelector<HTMLButtonElement>(".want-close-button")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".want-close-out")?.textContent).toContain("3 still to answer"),
    );
    expect(calls.some((c) => c.method === "transaction.close-want")).toBe(true);
  });
});

describe("publishing a want", () => {
  it("publishes to every ticked source", async () => {
    const calls = stubRpc({
      "exchange.sources": () => ({
        sources: [
          { did: "did:key:zA", label: "A" },
          { did: "did:key:zB", label: "B" },
        ],
      }),
      "exchange.publish-to-source": () => ({ intent_id: "int_w" }),
      "exchange.find-for-want": () => ({
        run_id: "run_1",
        outcomes: [],
        hits: [],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    host.appendChild(buildWantPublish("int_w"));
    await vi.waitFor(() => expect(host.querySelectorAll(".want-publish-source").length).toBe(2));
    for (const box of host.querySelectorAll<HTMLInputElement>(".want-publish-source")) {
      box.checked = true;
    }
    host.querySelector<HTMLButtonElement>(".want-publish-submit")!.click();
    await vi.waitFor(() => expect(host.querySelector(".want-publish-status")?.textContent).toBe("Published to 2 exchanges."));
    expect(calls.filter((c) => c.method === "exchange.publish-to-source").map((c) => c.params.source)).toEqual([
      "did:key:zA",
      "did:key:zB",
    ]);
  });
});

describe("the bids list", () => {
  const bid = (state: string, id: string) => ({
    conversation: "conv:1",
    bidder_did: "did:key:zBidder",
    quote_id: "quo_1",
    quote_record_id: id,
    sequence: 1,
    version_count: 1,
    state,
    answers_record_id: "rec_w",
    gives: [],
    receives: [],
    totals: { currency: "EUR", gives_minor: 50000, receives_minor: 50000 },
    difference_minor: 0,
    quote_expires_at_secs: 4_000_000_000,
    notices: ["kind-not-in-gives"],
  });

  it("words the notice about another category", () => {
    expect(bidNoticeWord("category-differs")).toBe("This bid names another category than your want.");
  });

  it("does not offer Decline on accepting or not-formed, and offers it on open", async () => {
    stubRpc({
      "transaction.bids": () => ({
        intent_id: "int_w",
        latest_record_id: "rec_w",
        bids: [bid("open", "rec_open"), bid("accepting", "rec_acc"), bid("not-formed", "rec_nf")],
        truncated: true,
      }),
    });
    const host = document.createElement("div");
    await renderWantBids(host, "int_w");
    expect(host.querySelector(".want-bids-truncated")).not.toBeNull();
    const card = (state: string) => host.querySelector<HTMLElement>(`.want-bid[data-state="${state}"]`)!;
    expect(card("open").querySelector(".want-bid-decline")).not.toBeNull();
    expect(card("accepting").querySelector(".want-bid-decline")).toBeNull();
    expect(card("not-formed").querySelector(".want-bid-decline")).toBeNull();
    expect(card("open").querySelector(".want-bid-notice")?.textContent).toBe(
      "The want does not give that kind in return.",
    );
  });
});

describe("the want hit and quote form bid mode", () => {
  const hit = {
    intent_id: "int_w",
    record_id: "rec_w",
    issuer: "did:key:zWanter",
    title: "Rice",
    summary: "Need rice",
    categories: ["grain"],
    conversation_address: "did:key:zConv",
    status: "active",
    kind: "want" as const,
    want: {
      description: { lang: "en", text: "Any local rice" },
      area: { kind: "named", label: "Near the market" },
      window: { earliest_secs: 1_700_000_000, latest_secs: 1_700_003_600 },
      closes_at_secs: 1_700_086_400,
      gives: [{ kind: "currency", methods: ["cash"] }],
      budget: { currency: "INR", max_minor: 50_000 },
    },
    verified: true,
    revocation_status: "good",
    age_secs: 5,
    sources: [{ source: "did:key:zExchange", record_id: "rec_w", received_at_secs: 1, membership: null }],
    versions_differ: false,
    lang: "en",
    translations: [],
  };

  it("draws the want fields and opens a bid form that sends want and home_exchange", async () => {
    let sent: Record<string, unknown> | undefined;
    const calls = stubRpc({
      "exchange.run-envelope": () => ({ envelope: "want-env" }),
      "quote.set": (params) => {
        sent = params;
        return { quote_id: "quo_1", record_id: "rec_q1", version_count: 1, message_id: "m1", state: "sent" };
      },
    });
    const host = document.createElement("div");
    host.appendChild(renderWantHit(hit, "run_1", "Bob's exchange"));
    expect(host.querySelector(".want-text-title")?.textContent).toBe("Rice");
    expect(host.querySelector(".want-hit-area")?.textContent).toContain("Near the market");
    expect(host.querySelector(".want-hit-source")?.textContent).toContain("Bob's exchange");
    host.querySelector<HTMLButtonElement>(".want-hit-bid")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    expect(host.querySelector(".quote-bid-on")?.textContent).toBe(
      "Bid on: Rice — found on Bob's exchange",
    );
    const form = host.querySelector<HTMLElement>(".quote-form")!;
    form.querySelector<HTMLInputElement>(".quote-scope-input")!.value = "Rice";
    form.querySelector<HTMLInputElement>(".quote-currency-input")!.value = "EUR";
    form.querySelector<HTMLInputElement>(".quote-amount-input")!.value = "100";
    form.querySelector<HTMLInputElement>(".quote-payee-input")!.value = "Bidder";
    form.querySelector<HTMLButtonElement>(".submit-quote-button")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent!.want).toEqual({ envelope: "want-env" });
    expect(sent!.enquiry_record_id).toBeUndefined();
    expect((sent!.terms as Record<string, unknown>).home_exchange).toBe("did:key:zExchange");
    expect(calls.some((c) => c.method === "quote.set")).toBe(true);
  });
});

describe("the kind switch", () => {
  it("reports Offers and Wants as query.kind", () => {
    let shown = "";
    const sw = buildKindSwitch("offer", (k) => {
      shown = k;
    });
    expect(sw.kind()).toBe("offer");
    const btns = sw.element.querySelectorAll<HTMLButtonElement>(".exchange-kind-option");
    btns[1].click();
    expect(shown).toBe("want");
    expect(sw.kind()).toBe("want");
  });
});

describe("the quote card want wording", () => {
  it("says Your bid on a want for the bidder and Answers your want with the title for the wanter", async () => {
    stubRpc({
      "intent.get": () => ({
        envelope: JSON.stringify({ payload: { title: "Rice" } }),
      }),
    });
    const bidder = renderQuote({
      quote_id: "quo_1",
      role: "quote-author",
      answers: { kind: "want", intent_id: "int_w", record_id: "rec_w" },
    });
    expect(bidder.querySelector(".quote-answers-want")?.textContent).toBe("Your bid on a want");
    const wanter = renderQuote({
      quote_id: "quo_1",
      role: "counterparty",
      answers: { kind: "want", intent_id: "int_w", record_id: "rec_w" },
    });
    await vi.waitFor(() =>
      expect(wanter.querySelector(".quote-answers-want")?.textContent).toBe(
        "Answers your want: Rice",
      ),
    );
    expect(t("quote-answers-your-want-no-title")).toBe("Answers your want");
    expect(new RpcError(-32602, "x", "Other").code).toBe(-32602);
  });
});

describe("the want editor's required attributes", () => {
  it("sends the chosen attribute values as required_attributes", async () => {
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "intent.set": (params) => {
        sent = params;
        return { intent_id: "int_w", record_id: "rec_w", version_count: 1 };
      },
    });
    const editor = buildWantEditor(async () => {});
    const root = editor.element;
    root.querySelector<HTMLInputElement>(".want-title-input")!.value = "Kurta";
    root.querySelector<HTMLInputElement>(".want-summary-input")!.value = "Cotton";
    root.querySelector<HTMLTextAreaElement>(".want-description-input")!.value = "Size M";
    root.querySelector<HTMLInputElement>(".want-area-label")!.value = "Near the market";
    const cats = root.querySelector<HTMLElement>(".want-categories")!;
    const filter = cats.querySelector<HTMLInputElement>(".picker-filter")!;
    filter.value = "clothing";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    cats.querySelector<HTMLElement>(".picker-option")!.click();
    const fabric = root.querySelector<HTMLSelectElement>(".listing-attribute-fabric")!;
    fabric.value = "cotton";
    root.querySelector<HTMLButtonElement>(".want-editor-submit")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect((sent!.want as Record<string, unknown>).required_attributes).toEqual([
      { code: "fabric", value: "cotton" },
    ]);
  });
});

describe("the want editor's multiple gives", () => {
  it("sends money and EEPs together", async () => {
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "intent.set": (params) => {
        sent = params;
        return { intent_id: "int_w", record_id: "rec_w", version_count: 1 };
      },
    });
    const editor = buildWantEditor(async () => {});
    fillEditor(editor.element);
    const root = editor.element;
    root.querySelector<HTMLInputElement>(".want-gives-eep")!.checked = true;
    root.querySelector<HTMLButtonElement>(".want-editor-submit")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect((sent!.want as Record<string, unknown>).gives).toEqual([
      { kind: "currency", methods: [] },
      { kind: "eep" },
    ]);
  });
});
