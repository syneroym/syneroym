import { afterEach, describe, expect, it, vi } from "vitest";
import { shortAddress } from "../../groups/words";
import { t } from "../../i18n/i18n";
import { signerLine } from "../../reputation/signer_line";
import { stubRpc } from "../../testing/stub-rpc";
import { renderRefusedCard } from "../refused";
import { renderShownDeal } from "./shown_deal";
import { renderStandingCard } from "./standing_card";

const OTHER = "did:key:zOtherPersonOfTheDeal000001";

const named = (name?: string) =>
  stubRpc({
    "contacts.list": () => (name ? [{ person_did: OTHER, display_name: name }] : []),
  });

afterEach(() => vi.unstubAllGlobals());

const textOf = (el: HTMLElement, selector: string) => el.querySelector(selector)?.textContent;

describe("the sender's own shown cards", () => {
  it("says which deal was shown, with the contact's name and the address", async () => {
    named("Chitra");
    const card = renderShownDeal({
      agreement: "rec_a",
      other_did: OTHER,
      formed_at_secs: 1_777_593_600,
    });

    await vi.waitFor(() =>
      expect(textOf(card, ".shown-deal-kept")).toContain(`Chitra (${shortAddress(OTHER)})`),
    );
  });

  it("shows the numbers that were sent", () => {
    const card = renderStandingCard({
      first_agreement_at_secs: 1_777_593_600,
      agreements: 4,
      distinct_counterparties: 3,
      outstanding: [{ currency: "INR", total_minor: 500 }],
    });

    const lines = [...card.querySelectorAll(".standing-line")].map((e) => e.textContent);
    expect(lines).toHaveLength(3);
    expect(lines[0]).toBe(t("standing-card-deals", { count: "4", others: "3" }));
  });
});

describe("who signed a card that was received", () => {
  it("names a saved contact, and says that the sender is not checked", async () => {
    named("Chitra");
    const line = signerLine(OTHER, "unchecked");

    await vi.waitFor(() =>
      expect(textOf(line, ".shown-signer-name")).toBe(t("shown-signed-by", { name: "Chitra" })),
    );
    expect(textOf(line, ".shown-sender-unchecked")).toBe(t("shown-sender-unchecked"));
  });

  it("names a stranger by the short address", () => {
    named();

    expect(textOf(signerLine(OTHER, "unchecked"), ".shown-signer-name")).toBe(
      t("shown-signed-by", { name: shortAddress(OTHER) }),
    );
  });

  it("says in words why a card of another signer was not taken", () => {
    const card = renderRefusedCard("shown-deal", 1, "signer-not-sender");

    expect(textOf(card, ".refused-notice")).toBe(t("card-signer-not-sender"));
    expect(card.querySelector(".refused-reason")).toBeNull();
  });
});

describe("many shown cards drawn together", () => {
  it("read the contacts once, and again at the next draw", async () => {
    const calls = named("Chitra");
    const draw = () => [
      signerLine(OTHER, "unchecked"),
      renderShownDeal({ agreement: "rec_a", other_did: OTHER, formed_at_secs: 1_777_593_600 }),
      signerLine(OTHER, "unchecked"),
    ];
    const reads = () => calls.filter((c) => c.method === "contacts.list").length;
    const allNamed = (cards: HTMLElement[]) =>
      vi.waitFor(() => {
        for (const card of cards) expect(card.textContent).toContain("Chitra");
      });

    await allNamed(draw());
    expect(reads()).toBe(1);

    await allNamed(draw());
    expect(reads()).toBe(2);
  });
});
