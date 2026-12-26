import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../testing/stub-rpc";
import { renderSynOrg } from "./synorg";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("the SynOrg screen", () => {
  it("sets up both the membership authority and the exchange with the own authority as policy", async () => {
    const state: {
      authority: Record<string, unknown> | null;
      exchange: Record<string, unknown> | null;
      info: Record<string, unknown> | null;
    } = { authority: null, exchange: null, info: null };
    const calls = stubRpc({
      "membership.settings": () => state.authority,
      "exchange.settings": () => state.exchange,
      "membership.info": () => state.info,
      "exchange.limits": () => ({ window_secs: 86400, max_per_window: 20 }),
      "exchange.publications": () => ({ publications: [] }),
      "exchange.decisions": () => ({ decisions: [] }),
      "member.list": () => ({ members: [] }),
      "credential.list": () => ({ records: [] }),
      "revocation.list": () => ({ records: [] }),
      "member.decisions": () => ({ records: [] }),
      "membership.set-settings": (params) => {
        state.authority = params;
        state.info = {
          ...params,
          member_count: 0,
          issuer_did: "did:key:zIssuer",
          address: "did:key:zAuthority",
        };
        return params;
      },
      "exchange.set-settings": (params) => {
        state.exchange = params;
        return params;
      },
    });
    const host = document.createElement("div");
    await renderSynOrg(host);
    (host.querySelector(".synorg-name") as HTMLInputElement).value = "Test Guild";
    (host.querySelector(".synorg-rules") as HTMLTextAreaElement).value = "Be kind.";
    (host.querySelector(".synorg-support") as HTMLInputElement).value = "help@example.org";
    (host.querySelector(".synorg-dispute") as HTMLTextAreaElement).value = "Write first.";
    (host.querySelector(".setup-both") as HTMLButtonElement).click();
    await vi.waitFor(() =>
      expect(host.querySelector(".setup-both-status")?.textContent).toBe("Saved."),
    );

    const setIndex = calls.findIndex((c) => c.method === "membership.set-settings");
    const infoIndex = calls.findIndex((c, i) => i > setIndex && c.method === "membership.info");
    const exchangeIndex = calls.findIndex(
      (c, i) => i > infoIndex && c.method === "exchange.set-settings",
    );
    expect(setIndex).toBeGreaterThanOrEqual(0);
    expect(infoIndex).toBeGreaterThan(setIndex);
    expect(exchangeIndex).toBeGreaterThan(infoIndex);
    const exchangeSettings = calls[exchangeIndex].params;
    expect(exchangeSettings.name).toBe("Test Guild");
    expect(exchangeSettings.friends).toEqual([]);
    expect(exchangeSettings.max_hops).toBe(1);
    expect(exchangeSettings.rules).toBe("Be kind.");
    expect(exchangeSettings.policy).toEqual({
      mode: "members",
      authorities: [
        { address: "did:key:zAuthority", issuer_did: "did:key:zIssuer", label: "Test Guild" },
      ],
    });
    const screen = host.querySelector<HTMLElement>(".synorg-screen")!;
    expect(screen.dataset.authority).toBe("true");
    expect(screen.dataset.exchange).toBe("true");
  });
});
