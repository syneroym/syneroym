import { afterEach, describe, expect, it, vi } from "vitest";
import { formatMinor } from "../money";
import { stubRpc } from "../testing/stub-rpc";
import { renderWallet, type EepList } from "./wallet";

const HOLD_ITEM: EepList["held"] = [
  {
    eep_id: "eep_1",
    role: "holder",
    version: 1,
    state: "live",
    status: "live",
    issuer_did: "did:key:zAlice",
    holder_did: "did:key:zBob",
    currency: "INR",
    face_value_minor: 20000,
    expires_at_secs: 1_900_000_000,
    transferable: false,
    record_id: "rec_1",
    revocation: "ok",
  },
];

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("renderWallet", () => {
  it("lists held and issued EEPs with the sentence, the value and the labels", async () => {
    stubRpc({
      "demand.list": () => ({ sent: [], received: [] }),
      "eep.list": () =>
        ({
          held: [
            {
              ...HOLD_ITEM[0],
              issuer_mailbox: "none",
              revocation: "unknown",
            },
          ],
          issued: [
            {
              ...HOLD_ITEM[0],
              eep_id: "eep_2",
              role: "issuer",
              revocation: "good",
              transferable: true,
            },
          ],
        }) satisfies EepList,
    });
    const host = document.createElement("div");
    await renderWallet(host);

    expect(host.querySelector(".wallet-held")).not.toBeNull();
    expect(host.querySelector(".wallet-issued")).not.toBeNull();
    expect(host.textContent).toContain("promise against what I offer");
    expect(host.textContent).toContain(formatMinor(20000, "INR"));
    expect(host.querySelectorAll(".wallet-eep-not-transferable")).toHaveLength(1);
    expect(host.querySelector(".wallet-eep-revocation")?.textContent).toBe(
      "Revocation not checked",
    );
    expect(host.querySelector(".wallet-eep-no-mailbox")?.textContent).toContain("no mailbox");
  });

  it("shows the empty state for a list with nothing in it", async () => {
    stubRpc({
      "demand.list": () => ({ sent: [], received: [] }), "eep.list": () => ({ held: [], issued: [] }) satisfies EepList });
    const host = document.createElement("div");
    await renderWallet(host);
    expect(host.querySelectorAll(".wallet-empty")).toHaveLength(4);
  });

  it("opens one EEP and shows a later revocation with its reason", async () => {
    stubRpc({
      "demand.list": () => ({ sent: [], received: [] }),
      "eep.list": () => ({ held: HOLD_ITEM, issued: [] }) satisfies EepList,
      "eep.get": () => ({
        eep_id: "eep_1",
        role: "holder",
        state: "live",
        latest: {
          version: 1,
          status: "live",
          issued_at_secs: 1_800_000_000,
          expires_at_secs: 1_900_000_000,
          revocation: "revoked",
          revocation_reason: "the key was reported compromised",
          envelope: "{}",
        },
        versions: [],
      }),
    });
    const host = document.createElement("div");
    await renderWallet(host);
    (host.querySelector(".wallet-eep-open") as HTMLButtonElement).click();
    await vi.waitFor(() => {
      expect(host.querySelector(".wallet-eep-detail .wallet-eep-revocation")?.textContent).toBe(
        "Revoked: the key was reported compromised",
      );
    });
  });

  it("shows the cause line for returned and reinstated EEPs by role", async () => {
    stubRpc({
      "demand.list": () => ({ sent: [], received: [] }),
      "eep.list": () =>
        ({
          held: [
            {
              ...HOLD_ITEM[0],
              eep_id: "eep_h_reinstated",
              role: "holder",
              version: 2,
              cause: "reinstated",
            },
          ],
          issued: [
            {
              ...HOLD_ITEM[0],
              eep_id: "eep_i_returned",
              role: "issuer",
              version: 2,
              state: "closed",
              status: "closed",
              cause: "returned",
            },
            {
              ...HOLD_ITEM[0],
              eep_id: "eep_i_reinstated",
              role: "issuer",
              version: 2,
              cause: "reinstated",
            },
          ],
        }) satisfies EepList,
    });
    const host = document.createElement("div");
    await renderWallet(host);

    expect(host.querySelector(".wallet-eep-eep_h_reinstated .wallet-eep-cause")?.textContent).toBe(
      "Given back to you",
    );
    expect(host.querySelector(".wallet-eep-eep_i_returned .wallet-eep-cause")?.textContent).toBe(
      "Returned in a deal",
    );
    expect(host.querySelector(".wallet-eep-eep_i_reinstated .wallet-eep-cause")?.textContent).toBe(
      "Given back",
    );
  });

  it("shows a sent request with its level, decline, warning and proof check", async () => {
    const sent = {
      record_id: "rec_d1",
      eep_id: "eep_1",
      version: 1,
      issuer_did: "did:key:zAlice",
      currency: "INR",
      face_value_minor: 20000,
      offering_title: "Guitar lessons",
      state: "unanswered",
      answer_by_secs: 1_900_000_000,
      evidence: {
        delivered_receipt: false,
        call_failed: false,
        stored_proof: true,
        direct_delivered: false,
        never_through: false,
      },
      level: "stored-never-collected",
      issuer_mailbox: "none",
      answer: {
        kind: "decline",
        record_id: "rec_decl",
        at_secs: 1_800_000_000,
        code: "eep-expired",
      },
    };
    stubRpc({
      "demand.list": () => ({ sent: [sent], received: [] }),
      "eep.list": () => ({ held: [], issued: [] }),
      "demand.get": () => ({
        record_id: "rec_d1",
        eep_id: "eep_1",
        version: 1,
        holder_did: "did:key:zBob",
        intent_id: "int_1",
        offering_title: "Guitar lessons",
        conversation_address: "did:key:zConv",
        currency: "INR",
        face_value_minor: 20000,
        demand_envelope: "d",
        version_envelope: "v",
        proofs: ["proof"],
      }),
      "evidence.verify": () => ({ stored_at_secs: 1_800_000_000, mailbox: "did:key:zBox" }),
    });
    const host = document.createElement("div");
    await renderWallet(host);
    expect(host.textContent).toContain("Stored, never collected");
    expect(host.textContent).toContain("Weaker than a signed decline");
    expect(host.textContent).toContain("no mailbox");
    expect(host.textContent).toContain("The promise has expired");
    host.querySelector<HTMLButtonElement>(".wallet-demand-check-proof")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".wallet-demand-proof")?.textContent).toContain(
        "Stored by the mailbox",
      ),
    );
  });

  it("answers a received request with a prefilled quote", async () => {
    let captured: Record<string, unknown> | null = null;
    const received = {
      record_id: "rec_d2",
      eep_id: "eep_2",
      version: 1,
      holder_did: "did:key:zBob",
      intent_id: "int_1",
      offering_title: "Guitar lessons",
      conversation_address: "did:key:zConv",
      currency: "INR",
      face_value_minor: 20000,
      state: "received",
      answer_by_secs: 1_900_000_000,
      received_at_secs: 1_800_000_000,
    };
    stubRpc({
      "demand.list": () => ({ sent: [], received: [received] }),
      "eep.list": () => ({
        held: [],
        issued: [
          {
            eep_id: "eep_2",
            version: 1,
            state: "live",
            holder_did: "did:key:zBob",
            issuer_did: "did:key:zAlice",
            currency: "INR",
            face_value_minor: 20000,
            record_id: "rec_v1",
            expires_at_secs: 1_900_000_000,
          },
        ],
      }),
      "demand.get": () => ({
        record_id: "rec_d2",
        eep_id: "eep_2",
        version: 1,
        holder_did: "did:key:zBob",
        intent_id: "int_1",
        offering_title: "Guitar lessons",
        conversation_address: "did:key:zConv",
        currency: "INR",
        face_value_minor: 20000,
        demand_envelope: "d",
        version_envelope: "v",
        proofs: [],
      }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "intent.get": () => ({ envelope: "env_listing" }),
      "intent.verify": () => ({
        verified: true,
        payload: { price: { amount_minor: 25000 } },
      }),
      "eep.verify": () => ({ verified: true, record_id: "rec_v1" }),
      "deal.defaults-get": () => null,
      "quote.set": (params) => {
        captured = params as Record<string, unknown>;
        return { quote_id: "q1", record_id: "rec_q1" };
      },
    });
    const host = document.createElement("div");
    await renderWallet(host);
    host.querySelector<HTMLButtonElement>(".wallet-demand-answer")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    const form = host.querySelector<HTMLElement>(".quote-form")!;
    expect(form.querySelector<HTMLInputElement>(".quote-scope-input")?.value).toBe(
      "Guitar lessons",
    );
    const rows = [...form.querySelectorAll<HTMLElement>(".quote-commitment-row")];
    const service = rows.find(
      (row) => row.querySelector<HTMLSelectElement>(".quote-row-kind-select")?.value === "service",
    );
    expect(service?.querySelector<HTMLInputElement>(".quote-row-value-input")?.value).toBe("250.00");
    const kinds = [...form.querySelectorAll<HTMLSelectElement>(".quote-row-kind-select")].map(
      (el) => [...el.options].map((o) => o.value),
    );
    expect(kinds.flat()).toContain("eep-return");
    form.querySelector<HTMLButtonElement>(".submit-quote-button")!.click();
    await vi.waitFor(() => expect(captured).not.toBeNull());
    expect(captured!.demand).toEqual({ record_id: "rec_d2" });
    const terms = captured!.terms as { intent_id?: string; commitments?: Array<{ kind?: string }> };
    expect(terms.intent_id).toBe("int_1");
    expect(terms.commitments?.some((c) => c.kind === "eep-return")).toBe(true);
  });

  it("declines a received request with a reason", async () => {
    let captured: Record<string, unknown> | null = null;
    const received = {
      record_id: "rec_d3",
      eep_id: "eep_3",
      version: 1,
      holder_did: "did:key:zBob",
      intent_id: "int_1",
      offering_title: "Guitar lessons",
      conversation_address: "did:key:zConv",
      currency: "INR",
      face_value_minor: 20000,
      state: "received",
      answer_by_secs: 1_900_000_000,
      received_at_secs: 1_800_000_000,
    };
    stubRpc({
      "demand.list": () => ({ sent: [], received: [received] }),
      "eep.list": () => ({ held: [], issued: [] }),
      "demand.decline": (params) => {
        captured = params as Record<string, unknown>;
        return {};
      },
    });
    const host = document.createElement("div");
    await renderWallet(host);
    host.querySelector<HTMLButtonElement>(".wallet-demand-decline")!.click();
    const panel = host.querySelector<HTMLElement>(".wallet-demand-decline-panel")!;
    expect(panel.style.display).toBe("block");
    panel.querySelector<HTMLTextAreaElement>(".wallet-demand-decline-reason")!.value = "Away";
    panel.querySelector<HTMLButtonElement>(".wallet-demand-decline-confirm")!.click();
    await vi.waitFor(() => expect(captured).not.toBeNull());
    expect(captured!.reason).toEqual({ lang: "en", text: "Away" });
  });
 });
