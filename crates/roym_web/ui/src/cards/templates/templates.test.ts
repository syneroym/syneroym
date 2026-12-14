import { afterEach, describe, expect, it, vi } from "vitest";
import { formatDateTime } from "../../i18n/format.js";
import { formatMinor } from "../../money.js";
import { stubRpc } from "../../testing/stub-rpc";
import { fakeEngine, readerReads } from "../../testing/translation";
import { setTargetsForTest } from "../../translation/translation";
import { renderRefusedCard } from "../refused.js";
import { renderAgreementReceipt } from "./agreement_receipt.js";
import { renderAgreementProgress, renderBookingProgress } from "./agreement_progress.js";
import { renderFulfilmentReceipt } from "./fulfilment_receipt.js";
import { renderCommitmentFailure } from "./commitment_failure.js";
import { declineCodeSentence, renderDealDecline } from "./deal_decline.js";
import { renderPaymentAcknowledgement } from "./payment_acknowledgement.js";
import { renderPaymentRequest } from "./payment_request.js";
import { renderQuote } from "./quote.js";
import { renderEnquiry } from "./enquiry.js";
import { renderStep } from "./step.js";
import { renderEep } from "./eep.js";
import { t } from "../../i18n/i18n.js";

/// The `datetime` of every `<time>` element under `selector`.
function datetimes(el: HTMLElement, selector: string): (string | null)[] {
  return Array.from(el.querySelectorAll(`${selector} time`)).map((t) => t.getAttribute("datetime"));
}

describe("Card templates", () => {
  describe("renderEnquiry", () => {
    it("renders every field it is given as text", () => {
      const data = {
        description: { lang: "en", text: "Need roof repair after storm" },
        categories: ["roofing", "repair"],
        intent_id: "list-123",
        window: {
          earliest_secs: 1700000000,
          latest_secs: 1700086400,
        },
        data_use_notice: "Standard data use notice text",
      };
      const el = renderEnquiry(data);

      expect(el.classList.contains("card-enquiry")).toBe(true);
      expect(el.textContent).toContain("Need roof repair after storm");
      expect(el.textContent).toContain("roofing, repair");
      expect(el.textContent).toContain("list-123");
      expect(datetimes(el, ".request-window")).toEqual([
        new Date(1700000000 * 1000).toISOString(),
        new Date(1700086400 * 1000).toISOString(),
      ]);
      expect(el.textContent).toContain("Standard data use notice text");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        description: xss,
        categories: [xss],
        intent_id: xss,
        data_use_notice: xss,
      };
      const el = renderEnquiry(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders taxonomy category labels and own codes as they came", () => {
      const el = renderEnquiry({ categories: ["bicycle-repair", "my-own-code"] });
      expect(el.textContent).toContain("Bicycle Repair, my-own-code");
    });

    it("marks description with lang and keeps label without lang", () => {
      const el = renderEnquiry({
        lang: "hi",
        description: "Need roof repair",
        data_use_notice: "Notice text",
      });
      const desc = el.querySelector(".request-description");
      expect(desc?.getAttribute("lang")).toBe("hi");
      const notice = el.querySelector(".request-data-use-notice");
      expect(notice?.children[0]?.getAttribute("lang")).toBeNull();
      expect(notice?.children[1]?.getAttribute("lang")).toBeNull();
    });
  });

  describe("renderQuote", () => {
    it("renders every field it is given as text", () => {
      const data = {
        scope: "Install composite roofing tiles",
        currency: "USD",
        amount_minor: 450000,
        tax_minor: 36000,
        fees_minor: 5000,
        payee: "https://pay.example.com/invoice/99",
        payment_timing: "before-work" as const,
        schedule: {
          earliest_secs: 1700000000,
          latest_secs: 1700086400,
        },
        location: {
          where: "at-receiver" as const,
          address: "123 Main Street, Town",
        },
        cancellation_terms: "Full refund up to 24 hours prior",
        refund_terms: "Pro-rated refund for uncompleted work",
        dispute_path: "https://disputes.example.com/arbitrate",
        quote_expires_at_secs: 1700100000,
      };
      const el = renderQuote(data);

      expect(el.classList.contains("card-quote")).toBe(true);
      expect(el.textContent).toContain("Install composite roofing tiles");
      expect(el.textContent).toContain("$4,500.00");
      expect(el.textContent).toContain("$360.00");
      expect(el.textContent).toContain("$50.00");
      expect(el.textContent).toContain("Payment before the work");
      expect(el.textContent).toContain("123 Main Street, Town");
      expect(el.textContent).toContain("Full refund up to 24 hours prior");
      expect(el.textContent).toContain("Pro-rated refund for uncompleted work");
      expect(el.textContent).toContain(formatDateTime(1700100000));
      expect(datetimes(el, ".quote-schedule")).toEqual([
        new Date(1700000000 * 1000).toISOString(),
        new Date(1700086400 * 1000).toISOString(),
      ]);
    });

    it("shows a demand answer and the list-price check", () => {
      const el = renderQuote({
        currency: "INR",
        answers: { kind: "demand", record_id: "rec_demand" },
        price_check: { kind: "above", listed_minor: 20000, declared_minor: 25000 },
      });
      expect(el.querySelector(".quote-answers-demand")?.textContent).toBe(
        "Answers your request",
      );
      expect(el.querySelector(".quote-price-above")?.textContent).toContain(
        formatMinor(20000, "INR"),
      );
      expect(el.querySelector(".quote-price-above")?.textContent).toContain(
        formatMinor(25000, "INR"),
      );

      const within = renderQuote({ currency: "INR", price_check: { kind: "within" } });
      expect(within.querySelector(".quote-price-within")?.textContent).toBe(
        "At or below the listed price.",
      );
      const none = renderQuote({ currency: "INR", price_check: { kind: "not-checked" } });
      expect(none.querySelector(".quote-price-not-checked")?.textContent).toBe(
        "Price not checked.",
      );
    });

    it("keeps the space between a label and its value", () => {
      const el = renderQuote({
        payee: "A. Gardener",
        dispute_path: "Write to the quote author",
        schedule: { earliest_secs: 1700000000, latest_secs: 1700086400 },
      });
      expect(el.querySelector(".quote-payee")?.textContent).toBe(
        "Payee, as agreed in this offer: A. Gardener",
      );
      expect(el.querySelector(".quote-dispute")?.textContent).toBe(
        "Dispute path: Write to the quote author",
      );
      expect(el.querySelector(".quote-schedule")?.textContent).toBe(
        `Schedule: ${formatDateTime(1700000000)} - ${formatDateTime(1700086400)}`,
      );
    });

    it("says an EEP back line gives the promise back", () => {
      const el = renderQuote({
        terms: {
          currency: "INR",
          commitments: [
            {
              commitment_id: "c1",
              giver: "counterparty",
              kind: "eep-return",
              declared_value_minor: 20000,
              eep: { version: 1 },
            },
          ],
        },
      });
      expect(el.querySelector(".quote-eep-return")?.textContent).toBe(
        "Gives back an EEP of ₹200.00 (version 1)",
      );
    });

    it("draws a time that ends the expiry row as a time element, and one in a sentence as text", () => {
      const future = Math.floor(Date.now() / 1000) + 1_000_000;
      const open = renderQuote({ quote_expires_at_secs: future });
      expect(open.querySelector(".quote-expiry time")?.getAttribute("datetime")).toBe(
        new Date(future * 1000).toISOString(),
      );
      expect(open.querySelector(".quote-expired-notice")).toBeNull();

      const past = renderQuote({ quote_expires_at_secs: 1700100000 });
      expect(past.querySelector(".quote-expiry time")).toBeNull();
      expect(past.querySelector(".quote-expiry")?.textContent).toBe(
        `Expires: ${formatDateTime(1700100000)} (expired)`,
      );
      expect(past.querySelector(".quote-expired-notice")?.textContent).toBe(
        `This offer expired on ${formatDateTime(1700100000)}. Ask for a new one.`,
      );
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        scope: xss,
        currency: "USD",
        amount_minor: 1000,
        payee: xss,
        cancellation_terms: xss,
        refund_terms: xss,
        dispute_path: xss,
        location: {
          where: "at-receiver" as const,
          address: xss,
        },
      };
      const el = renderQuote(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders javascript: payee as a text node, not an anchor", () => {
      const el = renderQuote({
        currency: "USD",
        amount_minor: 1000,
        payee: "javascript:alert(document.cookie)",
      });

      const anchors = el.querySelectorAll(".quote-payee a");
      expect(anchors.length).toBe(0);
      expect(el.querySelector(".quote-payee")?.textContent).toContain("javascript:alert(document.cookie)");
    });

    it("renders scope, address, cancellation, refund and dispute with value span having lang and label span having none", () => {
      const el = renderQuote({
        terms: {
          lang: "hi",
          scope: "Composite roofing",
          location: { where: "at-receiver", address: "123 Main Street" },
          cancellation_terms: "Full refund",
          refund_terms: "Pro-rated",
          dispute_path: "Arbitrate",
        },
      });
      for (const cls of [".quote-scope", ".quote-address", ".quote-cancellation", ".quote-refund", ".quote-dispute"]) {
        const row = el.querySelector(cls)!;
        expect(row.children[0].getAttribute("lang")).toBeNull();
        expect(row.children[1].getAttribute("lang")).toBe("hi");
      }
    });

    it("a quote with an English translation, read in English, shows the translation, the note, and record-text-original-binds", () => {
      const el = renderQuote({
        terms: {
          lang: "hi",
          scope: "छत की मरम्मत",
          cancellation_terms: "रद्द करने की शर्त",
          refund_terms: "वापसी की शर्त",
          dispute_path: "विवाद का रास्ता",
        },
        translations: [
          {
            lang: "en",
            scope: "Roof repair",
            cancellation_terms: "Cancellation terms",
            refund_terms: "Refund terms",
            dispute_path: "Dispute path",
          },
        ],
      });
      expect(el.querySelector(".quote-scope")?.textContent).toBe("Scope: Roof repair");
      expect(el.querySelector(".quote-scope")?.children[1].getAttribute("lang")).toBe("en");
      const note = el.querySelector(".record-text-note");
      expect(note?.textContent).toBe("Translated by the author from Hindi.");
      const binds = el.querySelector(".quote-original-binds");
      expect(binds?.textContent).toBe("The original text, in Hindi, is what binds.");
      const btn = el.querySelector(".record-text-switch") as HTMLButtonElement;
      expect(btn?.textContent).toBe("Show the original");

      // Switch to original
      btn.click();
      expect(el.querySelector(".quote-scope")?.textContent).toBe("Scope: छत की मरम्मत");
      expect(el.querySelector(".quote-scope")?.children[1].getAttribute("lang")).toBe("hi");
      expect(el.querySelector(".quote-original-binds")).toBeNull();
      expect(el.querySelector(".record-text-note")?.textContent).toBe("Original text, in Hindi.");
    });

    describe("with commitment details", () => {
      const commitment = (extension: object, details: object): Record<string, unknown> => ({
        commitment_id: "c1",
        giver: "quote-author",
        kind: "fulfilment",
        resource_kind: "goods-or-service",
        description: { lang: "hi", text: "सेवा" },
        declared_value_minor: 5000,
        extension,
        details,
      });
      const quoteWith = (c: Record<string, unknown>) =>
        renderQuote({ terms: { lang: "hi", scope: "काम", currency: "INR", commitments: [c] } });

      it("shows the two reference codes of a slot as labelled lines", () => {
        const el = quoteWith(
          commitment(
            { id: "scheduling", version: 1 },
            {
              extension: "scheduling",
              schema: "scheduling/slot@1",
              data: { intent_id: "int_abc", slot_id: "slot_def" },
            },
          ),
        );
        const lines = [...el.querySelectorAll(".quote-details-c1 .field-view-line")].map(
          (p) => p.textContent,
        );
        expect(lines).toEqual(["Listing code: int_abc", "Slot code: slot_def"]);
        expect(el.querySelector(".quote-details-heading")?.textContent).toBe("Extra terms");
        expect(el.querySelector(".field-view-not-checked")).toBeNull();
        // A code has no language; the heading is the Hub's own text.
        expect(el.querySelector(".field-view-code span[lang]")).toBeNull();
      });

      it("draws the free terms in the language of the quote, on every version", () => {
        const c = commitment(
          { id: "one-shot", version: 1 },
          {
            extension: "one-shot",
            schema: "one-shot/order@1",
            data: {},
            extra: [{ label: "लाओ", value: "पुरानी रिपोर्ट" }],
          },
        );
        const el = renderQuote({
          terms: { lang: "hi", scope: "काम", currency: "INR", commitments: [c] },
          translations: [
            {
              lang: "en",
              scope: "Work",
              cancellation_terms: "c",
              refund_terms: "r",
              dispute_path: "d",
            },
          ],
        });
        const langs = () =>
          [...el.querySelectorAll(".field-view-extra span")].map((s) => s.getAttribute("lang"));
        expect(langs()).toEqual(["hi", "hi"]);
        (el.querySelector(".record-text-switch") as HTMLButtonElement).click();
        expect(langs()).toEqual(["hi", "hi"]);
      });

      it("says an unknown extension was not checked and draws its data as it came", () => {
        const el = quoteWith(
          commitment(
            { id: "future", version: 2 },
            { extension: "future", schema: "future/thing@1", data: { tracking: "T-77" } },
          ),
        );
        const lines = [...el.querySelectorAll(".quote-details-c1 p")].map((p) => p.textContent);
        expect(lines).toEqual(["Extra terms", "tracking: T-77", "Not checked on this device"]);
      });

      it("draws nothing for an extension with no fields and no free terms", () => {
        const el = quoteWith(
          commitment(
            { id: "one-shot", version: 1 },
            { extension: "one-shot", schema: "one-shot/order@1", data: {} },
          ),
        );
        expect(el.querySelector(".quote-details")).toBeNull();
      });
    });
  });

  describe("renderAgreementReceipt", () => {
    it("renders every field it is given and never says verified", () => {
      const data = {
        role: "counterparty" as const,
        counterparty_did: "did:key:zCounterparty123",
        quote_author_did: "did:key:zQuoteAuthor456",
        quote_record_id: "rec-quote-789",
        pair_state: "complete" as const,
        scope: "Plumbing repair",
        currency: "EUR",
        amount_minor: 25000,
        tax_minor: 2500,
        fees_minor: 0,
        payee: "https://pay.example.com/receipt/1",
        payment_timing: "after-work" as const,
        cancellation_terms: "Non-refundable deposit",
        refund_terms: "No refunds on completed labor",
        dispute_path: "contact support@example.com",
      };
      const el = renderAgreementReceipt(data);

      expect(el.classList.contains("card-agreement-receipt")).toBe(true);
      expect(el.textContent).toContain("Both parties have signed these terms.");
      expect(el.textContent).toContain("did:key:zCounterparty123");
      expect(el.textContent).toContain("did:key:zQuoteAuthor456");
      expect(el.textContent).toContain("rec-quote-789");
      expect(el.textContent).toContain("Plumbing repair");
      expect(el.textContent).toContain("€250.00");
      expect(el.textContent).toContain("Payment after the work");
      expect(el.textContent).toContain("Non-refundable deposit");
      expect(el.textContent).toContain("No refunds on completed labor");

      // Rule: Never says "verified"
      expect(el.textContent?.toLowerCase()).not.toContain("verified");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        counterparty_did: xss,
        quote_author_did: xss,
        quote_record_id: xss,
        scope: xss,
        currency: "USD",
        amount_minor: 1000,
        payee: xss,
        cancellation_terms: xss,
        refund_terms: xss,
        dispute_path: xss,
      };
      const el = renderAgreementReceipt(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders javascript: payee as a text node, not an anchor", () => {
      const el = renderAgreementReceipt({
        currency: "USD",
        amount_minor: 1000,
        payee: "javascript:alert(1)",
      });

      const anchors = el.querySelectorAll(".receipt-payee a");
      expect(anchors.length).toBe(0);
      expect(el.querySelector(".receipt-payee")?.textContent).toContain("javascript:alert(1)");
    });

    it("shows the original terms with terms.lang", () => {
      const el = renderAgreementReceipt({
        terms: {
          lang: "ta",
          scope: "Plumbing repair",
          location: { where: "at-receiver", address: "456 Oak Ave" },
          cancellation_terms: "Non-refundable",
          refund_terms: "No refund",
          dispute_path: "Mediation",
        },
      });
      for (const cls of [".receipt-scope", ".receipt-address", ".receipt-cancellation", ".receipt-refund", ".receipt-dispute"]) {
        const row = el.querySelector(cls)!;
        expect(row.children[0].getAttribute("lang")).toBeNull();
        expect(row.children[1].getAttribute("lang")).toBe("ta");
      }
    });

    it("renders receipt with the read-in line", () => {
      const el = renderAgreementReceipt({
        viewed_lang: "en",
        viewed_via_mt: false,
        counterparty_name: "Alice",
      });
      expect(el.textContent).toContain("Alice read this in English");

      const elMt = renderAgreementReceipt({
        viewed_lang: "hi",
        viewed_via_mt: true,
        counterparty_name: "Bob",
      });
      expect(elMt.textContent).toContain("Bob read this in Hindi, machine translation");
    });
  });

  describe("renderPaymentRequest", () => {
    it("renders fields and never says verified", () => {
      const data = {
        currency: "USD",
        amount_minor: 5000,
        agreement_payee: "did:key:zQuoteAuthor123",
        note: "Initial deposit",
      };
      const el = renderPaymentRequest(data);

      expect(el.classList.contains("card-payment-request")).toBe(true);
      expect(el.textContent).toContain("$50.00");
      expect(el.textContent).toContain("did:key:zQuoteAuthor123");
      expect(el.textContent).toContain("Initial deposit");
      expect(el.textContent?.toLowerCase()).not.toContain("verif");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        currency: "USD",
        amount_minor: 1000,
        agreement_payee: xss,
        note: xss,
      };
      const el = renderPaymentRequest(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders javascript: payee as a text node, not an anchor", () => {
      const el = renderPaymentRequest({
        currency: "USD",
        amount_minor: 1000,
        agreement_payee: "javascript:alert(1)",
      });

      const anchors = el.querySelectorAll(".payment-request-payee a");
      expect(anchors.length).toBe(0);
      expect(el.querySelector(".payment-request-payee")?.textContent).toContain("javascript:alert(1)");
    });
  });

  describe("renderPaymentAcknowledgement", () => {
    it("renders fields and never says verified", () => {
      const data = {
        role: "quote-author" as const,
        currency: "EUR",
        amount_minor: 12500,
        observed_at_secs: 1700000000,
        method: "bank-transfer",
        reference: "TX-9988",
      };
      const el = renderPaymentAcknowledgement(data);

      expect(el.classList.contains("card-payment-acknowledgement")).toBe(true);
      expect(el.textContent).toContain("€125.00");
      expect(el.textContent).toContain("Bank Transfer");
      expect(el.textContent).toContain("TX-9988");
      expect(datetimes(el, ".payment-ack-observed")).toEqual([new Date(1700000000 * 1000).toISOString()]);
      expect(el.textContent?.toLowerCase()).not.toContain("verif");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        role: "counterparty" as const,
        currency: "USD",
        amount_minor: 1000,
        method: xss,
        reference: xss,
      };
      const el = renderPaymentAcknowledgement(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders javascript: reference without anchor", () => {
      const el = renderPaymentAcknowledgement({
        reference: "javascript:alert(1)",
      });

      expect(el.querySelectorAll("a").length).toBe(0);
      expect(el.textContent).toContain("javascript:alert(1)");
    });

    it("renders method label for taxonomy method and raw for unknown method", () => {
      const elKnown = renderPaymentAcknowledgement({ method: "upi" });
      expect(elKnown.textContent).toContain("UPI");
      const elUnknown = renderPaymentAcknowledgement({ method: "barter-tokens" });
      expect(elUnknown.textContent).toContain("barter-tokens");
    });
  });

  describe("renderStep", () => {
    const started = {
      agreement: "rec_agreement",
      commitment_id: "c1",
      role: "giver" as const,
      extension: { id: "scheduling", version: 1 },
      step_type: "scheduling/started",
      data: {},
    };

    it("names a known step from the catalog and shows who recorded it", () => {
      const el = renderStep(started);
      expect(el.classList.contains("card-step")).toBe(true);
      expect(el.querySelector("h3")?.textContent).toBe("Work started");
      expect(el.querySelector(".step-role")?.textContent).toBe("Giver");
      expect(el.querySelector(".step-commitment")?.textContent).toBe("c1");
      expect(el.querySelector(".field-view")).toBeNull();
      expect(el.textContent).not.toContain("Not checked");
    });

    it("says Receiver for the receiver's step", () => {
      const el = renderStep({ ...started, role: "receiver" });
      expect(el.querySelector(".step-role")?.textContent).toBe("Receiver");
    });

    it("draws a step of an extension this build does not know as it came", () => {
      const el = renderStep({
        ...started,
        extension: { id: "future", version: 2 },
        step_type: "future/inspected",
        data: { note: "all fine", count: 3 },
      });
      expect(el.querySelector("h3")?.textContent).toBe("future/inspected");
      expect(el.querySelector("h3 [lang]")?.getAttribute("lang")).toBe("");
      const lines = Array.from(el.querySelectorAll(".field-view-data")).map((l) => l.textContent);
      expect(lines).toEqual(["note: all fine", "count: 3"]);
      expect(el.querySelector(".field-view-not-checked")?.textContent).toBe(
        "Not checked on this device",
      );
    });

    it("draws a step type that a known extension does not declare as it came", () => {
      const el = renderStep({ ...started, step_type: "scheduling/finished" });
      expect(el.querySelector("h3")?.textContent).toBe("scheduling/finished");
      expect(el.querySelector(".field-view-not-checked")).not.toBeNull();
    });

    it("renders a malicious payload as plain text", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const el = renderStep({
        commitment_id: xss,
        role: "giver",
        extension: { id: "future", version: 1 },
        step_type: `future/${xss}`,
        data: { [xss]: xss },
      });
      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("draws nothing for a card with no data", () => {
      const el = renderStep(undefined);
      expect(el.classList.contains("card-step")).toBe(true);
      expect(el.querySelector(".field-view")).toBeNull();
    });
  });

  describe("renderCommitmentFailure", () => {
    it("says which part cannot go ahead and why", () => {
      const el = renderCommitmentFailure({
        agreement: "rec_agreement",
        conversation: "conv_1",
        commitment_id: "c1",
        reason: "reservation-lost",
      });
      expect(el.classList.contains("card-commitment-failure")).toBe(true);
      expect(el.querySelector("h3")?.textContent).toBe("This part of the deal cannot go ahead");
      expect(el.querySelector(".failure-commitment")?.textContent).toBe("c1");
      expect(el.querySelector(".failure-reason")?.textContent).toBe(
        "The slot was given to someone else.",
      );
    });

    it("says a claim failure in words", () => {
      const el = renderCommitmentFailure({ commitment_id: "c1", reason: "eep-claimed" });
      expect(el.querySelector(".failure-reason")?.textContent).toBe(
        "The other deal already claimed this promise.",
      );
    });

    it("shows a reason it does not know as it came, and nothing for a missing field", () => {
      for (const reason of ["out-of-stock", "constructor", "__proto__"]) {
        const el = renderCommitmentFailure({ commitment_id: "c1", reason });
        expect(el.querySelector(".failure-reason")?.textContent).toBe(reason);
      }
      const empty = renderCommitmentFailure(undefined);
      expect(empty.querySelector(".failure-commitment")).toBeNull();
      expect(empty.querySelector(".failure-reason")).toBeNull();
    });

    it("draws a malicious commitment id as plain text", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const el = renderCommitmentFailure({ commitment_id: xss, reason: xss });
      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });
  });

  describe("renderFulfilmentReceipt", () => {
    it("renders fields and never says verified", () => {
      const data = {
        role: "quote-author" as const,
        terms: {
          scope: "Replaced faulty electrical panel",
        },
      };
      const el = renderFulfilmentReceipt(data);

      expect(el.classList.contains("card-fulfilment-receipt")).toBe(true);
      expect(el.textContent).toContain("Replaced faulty electrical panel");
      expect(el.textContent?.toLowerCase()).not.toContain("verif");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        role: "counterparty" as const,
        terms: {
          scope: xss,
        },
      };
      const el = renderFulfilmentReceipt(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("renders javascript: scope without anchor", () => {
      const el = renderFulfilmentReceipt({
        terms: {
          scope: "javascript:alert(1)",
        },
      });

      expect(el.querySelectorAll("a").length).toBe(0);
      expect(el.textContent).toContain("javascript:alert(1)");
    });

    it("displays terms.scope with terms-scope-label and terms.lang", () => {
      const el = renderFulfilmentReceipt({
        terms: {
          lang: "mr",
          scope: "Replaced panel",
        },
      });
      const row = el.querySelector(".fulfilment-scope")!;
      expect(row.textContent).toBe("Scope: Replaced panel");
      expect(row.children[0].getAttribute("lang")).toBeNull();
      expect(row.children[1].getAttribute("lang")).toBe("mr");
    });
  });

  describe("renderBookingProgress", () => {
    it("renders fields and never says verified", () => {
      const data = {
        state: "in-progress" as const,
        payment: "acknowledged" as const,
        fulfilment: "claimed" as const,
        cancel_reason: "Rescheduled by mutual agreement",
      };
      const el = renderBookingProgress(data);

      expect(el.classList.contains("card-booking-progress")).toBe(true);
      expect(el.textContent).toContain("In progress");
      expect(el.textContent).toContain("Rescheduled by mutual agreement");
      expect(el.textContent?.toLowerCase()).not.toContain("verif");
    });

    it("renders malicious payload as plain text with no img elements", () => {
      const xss = "<img src=x onerror=alert(1)>";
      const data = {
        state: "cancelled" as const,
        cancel_reason: xss,
      };
      const el = renderBookingProgress(data);

      expect(el.querySelectorAll("img").length).toBe(0);
      expect(el.textContent).toContain(xss);
    });

    it("shows a state or conflict that is no known value as it came", () => {
      for (const value of ["constructor", "toString", "__proto__"]) {
        const el = renderBookingProgress({
          state: value as "scheduled",
          conflict: value as "slot-taken",
        });
        expect(el.querySelector(".progress-state")?.textContent).toBe(`Status: ${value}`);
        expect(el.querySelector(".progress-conflict")?.textContent).toBe(value);
      }
    });

    it("renders javascript: cancel reason without anchor", () => {
      const el = renderBookingProgress({
        cancel_reason: "javascript:alert(1)",
      });

      expect(el.querySelectorAll("a").length).toBe(0);
      expect(el.textContent).toContain("javascript:alert(1)");
    });

    it("renders agreement progress with commitment states", () => {
      const el = renderAgreementProgress({
        state: "agreed",
        commitments: [
          { commitment_id: "c1", state: "promised" },
          { commitment_id: "c2", state: "promised" },
        ],
      });
      expect(el.classList.contains("card-agreement-progress")).toBe(true);
      expect(el.textContent).toContain("Agreed");
      expect(el.textContent).toContain("c1: Promised");
      expect(el.textContent).toContain("c2: Promised");
    });

    it("gives a word to claimed, failed and cancelled, and a sentence to each reason", () => {
      const el = renderAgreementProgress({
        state: "agreed",
        commitments: [
          { commitment_id: "c1", state: "failed", reason: "reservation-lost" },
          { commitment_id: "c2", state: "cancelled", reason: "other-commitment-failed" },
          { commitment_id: "c3", state: "claimed" },
        ],
      });
      const line = (id: string) => el.querySelector(`.progress-commitment-${id}`)?.textContent;
      expect(line("c1")).toBe("c1: Failed (The slot was given to someone else)");
      expect(line("c2")).toBe("c2: Cancelled (Another part of the deal failed)");
      expect(line("c3")).toBe("c3: Claimed");
    });

    it("words an EEP claim in a not-formed line", () => {
      const el = renderAgreementProgress({ state: "not-formed", state_reason: "eep-claimed" });
      expect(el.querySelector(".progress-conflict")?.textContent).toBe(
        "Another deal already claimed this promise.",
      );
    });

    it("shows a commitment state or reason it does not know as it came", () => {
      const el = renderAgreementProgress({
        state: "agreed",
        commitments: [{ commitment_id: "c1", state: "other-failed" as "failed", reason: "future-code" }],
      });
      expect(el.textContent).toContain("c1: other-failed (future-code)");
    });
  });

  describe("formatMinor", () => {
    it("formats exponent 0, 2, and 3 currencies", () => {
      expect(formatMinor(1500, "JPY")).toBe("JP¥1,500");
      expect(formatMinor(1500, "USD")).toBe("$15.00");
      expect(formatMinor(1500, "KWD")).toBe("KWD\u00a01.500");
    });
  });

  describe("renderRefusedCard", () => {
    it("carries data-verified=false and never the type's own class", () => {
      const el = renderRefusedCard("quote", 1, "tampered signature bytes");

      expect(el.getAttribute("data-verified")).toBe("false");
      expect(el.classList.contains("card-refused")).toBe(true);
      expect(el.classList.contains("card-quote")).toBe(false);
      expect(el.classList.contains("card-request")).toBe(false);
      expect(el.classList.contains("card-agreement-receipt")).toBe(false);
      expect(el.textContent).toContain("Unverified quote card (v1)");
      expect(el.textContent).toContain("tampered signature bytes");
    });
  });
});

describe("Card templates with a translation engine", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    setTargetsForTest([]);
  });

  const HINDI_QUOTE = {
    terms: {
      lang: "hi",
      scope: "छत की मरम्मत",
      cancellation_terms: "रद्द करने की शर्त",
      refund_terms: "वापसी की शर्त",
      dispute_path: "https://example.org/dispute",
    },
  };

  it("a request offers its description and sends the exact text", async () => {
    readerReads([]);
    setTargetsForTest(["en"]);
    const seen: Record<string, unknown>[] = [];
    stubRpc({ "translation.translate": fakeEngine(seen) });
    const el = renderEnquiry({ lang: "hi", description: "नल ठीक करना है" });
    el.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(seen).toHaveLength(1));
    expect(seen[0]).toEqual({ texts: ["नल ठीक करना है"], source_lang: "hi", target_lang: "en" });
    await vi.waitFor(() =>
      expect(el.querySelector(".request-description")!.textContent).toBe("T:नल ठीक करना है"),
    );
  });

  it("a quote sends its four terms, except a link, and keeps the signed link", async () => {
    readerReads([]);
    setTargetsForTest(["en"]);
    const seen: Record<string, unknown>[] = [];
    stubRpc({ "translation.translate": fakeEngine(seen) });
    const el = renderQuote(HINDI_QUOTE);
    el.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(seen).toHaveLength(1));
    expect(seen[0]).toEqual({
      texts: ["छत की मरम्मत", "रद्द करने की शर्त", "वापसी की शर्त"],
      source_lang: "hi",
      target_lang: "en",
    });
    await vi.waitFor(() =>
      expect(el.querySelector(".quote-scope")!.textContent).toBe("Scope: T:छत की मरम्मत"),
    );
    // The machine version draws the author's link, not text from the engine.
    const link = el.querySelector<HTMLAnchorElement>(".quote-dispute a")!;
    expect(link.textContent).toBe("https://example.org/dispute");
  });

  it("a machine version of a quote says the original binds", async () => {
    readerReads([]);
    setTargetsForTest(["en"]);
    stubRpc({ "translation.translate": fakeEngine([]) });
    const el = renderQuote(HINDI_QUOTE);
    expect(el.querySelector(".quote-original-binds")).toBeNull();
    el.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(el.querySelector(".quote-original-binds")).not.toBeNull());
    expect(el.querySelector(".quote-original-binds")!.textContent).toBe(
      "The original text, in Hindi, is what binds.",
    );
  });

  it("a node with no engine draws no translate action on a request or a quote", () => {
    readerReads([]);
    const calls = stubRpc({});
    const request = renderEnquiry({ lang: "hi", description: "नल ठीक करना है" });
    const quote = renderQuote(HINDI_QUOTE);
    expect(request.querySelector(".record-text-translate")).toBeNull();
    expect(quote.querySelector(".record-text-translate")).toBeNull();
    expect(calls).toEqual([]);
  });

  describe("renderDealDecline", () => {
    it("renders deal and reason", () => {
      const data = {
        deal: "quote-123",
        reason: { lang: "en", text: "Too expensive" },
      };
      const el = renderDealDecline(data);
      expect(el.classList.contains("card-deal-decline")).toBe(true);
      expect(el.textContent).toContain("Declined");
      expect(el.textContent).toContain("quote-123");
      expect(el.textContent).toContain("Too expensive");
    });
  });
});

describe("agree as listed", () => {
  it("shows the offering on an enquiry that carries a consent and no description", () => {
    const card = renderEnquiry({
      intent_id: "list-1",
      as_listed: { record_id: "rec_listing", valid_until_secs: 1_000 },
    });
    expect(card.querySelector(".request-listing")?.textContent).toContain("Agree as listed: list-1");
    expect(card.querySelector(".request-description")).toBeNull();
  });

  it("shows the reason sentence a decline code names", () => {
    const card = renderDealDecline({ deal: "quo_1", code: "offering-withdrawn" });
    expect(card.querySelector(".decline-code")?.textContent).toBe("The offering was withdrawn.");
  });

  it("draws nothing for a code this build does not know", () => {
    const card = renderDealDecline({ deal: "quo_1", code: "made-up" });
    expect(card.querySelector(".decline-code")).toBeNull();
  });

  it("gives the slot sentence for slot-not-in-offering", () => {
    expect(declineCodeSentence("slot-not-in-offering")).toBe("That slot is not in the offering.");
  });
});

describe("renderEnquiry with a variant", () => {
  it("names the kind of an as-listed request", () => {
    const el = renderEnquiry({
      intent_id: "int_1",
      as_listed: { record_id: "rec_1", variant: "size-l" },
    });
    expect(el.textContent).toContain("Agree as listed: int_1, kind size-l");
  });
});

describe("renderEep", () => {
  const data = {
    eep_id: "eep_1",
    version: 1,
    status: "live",
    issuer_did: "did:key:zAlice",
    holder_did: "did:key:zBob",
    currency: "INR",
    face_value_minor: 20000,
    expires_at_secs: 1_900_000_000,
    transferable: false,
    cause: { kind: "issued" },
  };

  it("shows the sentence, the face value, the expiry and the cause", () => {
    const card = renderEep(data);
    expect(card.querySelector(".eep-sentence")?.textContent).toBe(t("eep-sentence-v1"));
    expect(card.querySelector(".eep-face-value")?.textContent).toContain(formatMinor(20000, "INR"));
    expect(card.querySelector(".eep-expiry time")?.getAttribute("datetime")).toBe(
      new Date(1_900_000_000 * 1000).toISOString(),
    );
    expect(card.querySelector(".eep-cause")?.textContent).toBe("Issued in this deal");
    expect(card.querySelector(".eep-version")?.textContent).toBe("Version 1");
  });

  it("says when the promise is not transferable", () => {
    expect(renderEep(data).querySelector(".eep-not-transferable")?.textContent).toBe(
      "Not transferable",
    );
    expect(
      renderEep({ ...data, transferable: true }).querySelector(".eep-not-transferable"),
    ).toBeNull();
  });

  it("shows the sentence for every chain version of the record", () => {
    const card = renderEep({ ...data, version: 2 });
    expect(card.querySelector(".eep-sentence")?.textContent).toBe(t("eep-sentence-v1"));
    expect(card.querySelector(".eep-version")?.textContent).toBe("Version 2");
  });
});

describe("a quote with an eep-issue commitment", () => {
  const terms = {
    currency: "EUR",
    commitments: [
      {
        commitment_id: "c1",
        giver: "counterparty",
        resource_kind: "eep",
        kind: "eep-issue",
        description: { lang: "en", text: "EEP" },
        declared_value_minor: 20000,
        eep: { face_value_minor: 20000, expires_in_secs: 12 * 30 * 86400, transferable: false },
      },
    ],
    scope: "A lesson",
    cancellation_terms: "24h",
    refund_terms: "Full",
    dispute_path: "Talk",
    quote_expires_at_secs: 1_900_000_000,
  };

  it("shows the life and 'not transferable' on both sides", () => {
    const receiver = renderQuote({ terms, role: "quote-author" });
    expect(receiver.textContent).toContain("12 months");
    expect(receiver.textContent).toContain("Not transferable");
    expect(receiver.querySelector(".quote-eep-offering-not-checked")?.textContent).toBe(
      "Offering rule not checked",
    );

    const giver = renderQuote({ terms, role: "counterparty" });
    expect(giver.querySelector(".quote-eep-offering-not-checked")).toBeNull();
  });
});
