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
    stubRpc({ "eep.list": () => ({ held: [], issued: [] }) satisfies EepList });
    const host = document.createElement("div");
    await renderWallet(host);
    expect(host.querySelectorAll(".wallet-empty")).toHaveLength(2);
  });

  it("opens one EEP and shows a later revocation with its reason", async () => {
    stubRpc({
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
});
