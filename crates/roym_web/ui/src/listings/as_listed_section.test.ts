import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../testing/stub-rpc";
import { asListedSection } from "./as_listed_section";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("asListedSection", () => {
  it("fills empty deal terms from saved deal defaults", async () => {
    stubRpc({
      "transaction.signing-status": () => ({ certificate: { state: "installed" } }),
      "deal.defaults-get": () => ({
        cancellation_terms: { lang: "en", text: "24h cancellation" },
        refund_terms: { lang: "en", text: "Pro-rata refund" },
        dispute_path: { lang: "en", text: "Local mediation" },
        quote_valid_secs: 7200,
      }),
    });

    const section = asListedSection();
    await vi.waitFor(() => {
      const read = section.read();
      expect(read.cancellation_terms).toBe("24h cancellation");
    });

    const read = section.read();
    expect(read.refund_terms).toBe("Pro-rata refund");
    expect(read.dispute_path).toBe("Local mediation");
    expect(read.quote_valid_hours).toBe("2");
  });

  it("clamps quote_valid_hours to 1..168", async () => {
    stubRpc({
      "transaction.signing-status": () => ({ certificate: { state: "installed" } }),
      "deal.defaults-get": () => ({
        quote_valid_secs: 864000, // 10 days = 240 hours
      }),
    });

    const section = asListedSection();
    await vi.waitFor(() => {
      const read = section.read();
      expect(read.quote_valid_hours).toBe("168");
    });
  });

  it("does not fill defaults when isNew is false", async () => {
    let called = false;
    stubRpc({
      "transaction.signing-status": () => ({ certificate: { state: "installed" } }),
      "deal.defaults-get": () => {
        called = true;
        return {
          cancellation_terms: { lang: "en", text: "Existing cancellation" },
          quote_valid_secs: 7200,
        };
      },
    });

    const section = asListedSection(false);
    await new Promise((r) => setTimeout(r, 20));
    expect(called).toBe(false);
    const read = section.read();
    expect(read.cancellation_terms).toBe("");
    expect(read.quote_valid_hours).toBe("1");
  });

  it("offers instant only while signing is installed", async () => {
    stubRpc({
      "transaction.signing-status": () => ({ certificate: { state: "absent" } }),
      "deal.defaults-get": () => null,
    });

    const section = asListedSection();
    const select = section.element.querySelector<HTMLSelectElement>(".as-listed-acceptance")!;
    const instant = [...select.options].find((o) => o.value === "instant")!;
    await vi.waitFor(() => expect(instant.disabled).toBe(true));
    expect(section.read().acceptance).toBe("confirm-first");

    select.value = "instant";
    select.dispatchEvent(new Event("change"));
    const note = section.element.querySelector<HTMLElement>(".listing-instant-note")!;
    expect(note.hidden).toBe(false);
    expect(note.textContent).toBe("Agree at once needs this device's signing certificate.");
  });
});
