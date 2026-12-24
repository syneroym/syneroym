import { afterEach, describe, expect, it, vi } from "vitest";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { buildAuthoritiesPanel, settingsWithAuthorities } from "./synorg_authorities";
import type { ExchangeSettings, MembershipInfo } from "./synorg_exchange";

afterEach(() => {
  vi.unstubAllGlobals();
});

const OWN = { address: "did:key:zOwnAddress", issuer_did: "did:key:zOwn", label: "Own Guild" };
const REMOTE = { address: "did:key:zRemoteAddress", issuer_did: "did:key:zRemote", label: "River Guild" };

function settings(authorities = [OWN, REMOTE]): ExchangeSettings {
  return {
    name: "Exchange",
    rules: "r",
    area: [],
    categories: ["gardening"],
    support_contact: "s",
    dispute_path: "d",
    retention_secs: 86400,
    publication_limits: { window_secs: 86400, max_per_window: 20 },
    policy: { mode: "members", authorities },
    status_cache_secs: 900,
    friends: [],
    max_hops: 1,
  };
}

const INFO: MembershipInfo = {
  name: "Own Guild",
  rules: "",
  area: [],
  categories: [],
  support_contact: "",
  dispute_path: "",
  member_count: 0,
  issuer_did: "did:key:zOwn",
  address: "did:key:zOwnAddress",
};

function state(extra: Record<string, unknown>) {
  return {
    issuer_did: REMOTE.issuer_did,
    address: REMOTE.address,
    label: REMOTE.label,
    last_ok_secs: null,
    last_full_secs: null,
    first_seen_secs: null,
    last_error: null,
    stale: false,
    reading: false,
    ...extra,
  };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  await new Promise((resolve) => setTimeout(resolve, 0));
}

describe("the authorities panel", () => {
  it("shows the stale mark, the reading mark and the error word of each authority", async () => {
    stubRpc({
      "exchange.info": () => ({ address: "did:key:zExchangeAddress" }),
      "exchange.authority-states": () => ({
        authorities: [
          state({ issuer_did: OWN.issuer_did, address: OWN.address, label: OWN.label, last_ok_secs: 100 }),
          state({ stale: true, reading: true, last_error: "not-a-reader" }),
        ],
      }),
    });
    const panel = buildAuthoritiesPanel({ current: settings(), info: INFO, onChanged: async () => {} });
    await settle();
    const rows = [...panel.root.querySelectorAll<HTMLElement>(".exchange-authority-row")];
    expect(rows).toHaveLength(2);
    expect(rows[0].querySelector(".authority-own-tag")).not.toBeNull();
    expect(rows[0].querySelector(".remove-authority")).toBeNull();
    expect(rows[0].querySelector(".authority-last-read time")).not.toBeNull();
    expect(rows[1].dataset.stale).toBe("true");
    expect(rows[1].querySelector(".authority-stale")).not.toBeNull();
    expect(rows[1].querySelector(".authority-reading")).not.toBeNull();
    expect(rows[1].querySelector(".authority-problem")?.textContent).toContain("reader list");
    expect(rows[1].querySelector(".authority-last-read")?.textContent).toBe("Not read yet");
    expect(rows[1].querySelector(".authority-did")?.textContent).toContain("did:key:zRemote");
  });

  it("shows this exchange's address and what to do with it", async () => {
    stubRpc({
      "exchange.info": () => ({ address: "did:key:zExchangeAddress" }),
      "exchange.authority-states": () => ({ authorities: [] }),
    });
    const panel = buildAuthoritiesPanel({ current: settings([]), info: INFO, onChanged: async () => {} });
    await settle();
    const line = panel.root.querySelector(".exchange-own-address")!;
    expect(line.textContent).toContain("did:key:zExchangeAddress");
    expect(line.textContent).toContain("add your exchange as a reader");
  });

  it("probes an address, shows the name and the whole DID, and adds only after confirming", async () => {
    const onChanged = vi.fn(async () => {});
    const calls = stubRpc({
      "exchange.info": () => ({ address: "did:key:zExchangeAddress" }),
      "exchange.authority-states": () => ({ authorities: [] }),
      "trust.probe": (params) => ({
        authority: { address: params.address, issuer_did: "did:key:zNewIssuer", name: "New Guild" },
      }),
      "exchange.set-settings": (params) => params,
    });
    const panel = buildAuthoritiesPanel({ current: settings(), info: INFO, onChanged });
    await settle();
    panel.root.querySelector<HTMLInputElement>(".authority-address")!.value = " did:key:zNewAddress ";
    panel.root.querySelector<HTMLButtonElement>(".check-authority")!.click();
    await vi.waitFor(() => expect(panel.root.querySelector(".authority-found-did")).not.toBeNull());
    expect(panel.root.querySelector(".authority-found-name")?.textContent).toContain("New Guild");
    expect(panel.root.querySelector(".authority-found-did")?.textContent).toBe("did:key:zNewIssuer");
    expect(calls.some((c) => c.method === "exchange.set-settings")).toBe(false);

    panel.root.querySelector<HTMLButtonElement>(".confirm-authority")!.click();
    await vi.waitFor(() => expect(onChanged).toHaveBeenCalled());
    const saved = calls.find((c) => c.method === "exchange.set-settings")!.params;
    expect(saved.policy).toEqual({
      mode: "members",
      authorities: [
        OWN,
        REMOTE,
        { address: "did:key:zNewAddress", issuer_did: "did:key:zNewIssuer", label: "New Guild" },
      ],
    });
    expect(saved.name).toBe("Exchange");
    expect(saved.friends).toEqual([]);
  });

  it("words a refused add in the Hub's language", async () => {
    stubRpc({
      "exchange.info": () => ({ address: "x" }),
      "exchange.authority-states": () => ({ authorities: [] }),
      "trust.probe": (params) => ({
        authority: { address: params.address, issuer_did: "did:key:zNewIssuer", name: "New Guild" },
      }),
      "exchange.set-settings": () =>
        new RpcError(-32602, "authority did:key:zNewAddress could not be reached", "Other", {
          code: "authority-unreachable",
          address: "did:key:zNewAddress",
          reason: "unreachable",
        }),
    });
    const panel = buildAuthoritiesPanel({ current: settings(), info: INFO, onChanged: async () => {} });
    await settle();
    panel.root.querySelector<HTMLInputElement>(".authority-address")!.value = "did:key:zNewAddress";
    panel.root.querySelector<HTMLButtonElement>(".check-authority")!.click();
    await vi.waitFor(() => expect(panel.root.querySelector(".confirm-authority")).not.toBeNull());
    panel.root.querySelector<HTMLButtonElement>(".confirm-authority")!.click();
    await vi.waitFor(() =>
      expect(panel.root.querySelector(".authority-add-status")?.textContent).toContain(
        "The authority at did:key:zNewAddress could not be reached (unreachable)",
      ),
    );
  });

  it("removes an authority by saving the whole policy without it", async () => {
    const onChanged = vi.fn(async () => {});
    const calls = stubRpc({
      "exchange.info": () => ({ address: "x" }),
      "exchange.authority-states": () => ({ authorities: [state({})] }),
      "exchange.set-settings": (params) => params,
    });
    const panel = buildAuthoritiesPanel({ current: settings(), info: INFO, onChanged });
    await settle();
    panel.root.querySelector<HTMLButtonElement>(".remove-authority")!.click();
    await vi.waitFor(() => expect(onChanged).toHaveBeenCalled());
    const saved = calls.find((c) => c.method === "exchange.set-settings")!.params;
    expect(saved.policy).toEqual({ mode: "members", authorities: [OWN] });
  });

  it("asks for saved exchange settings before an authority can be added", async () => {
    stubRpc({});
    const panel = buildAuthoritiesPanel({ current: null, info: INFO, onChanged: async () => {} });
    expect(panel.root.querySelector(".authority-needs-exchange")).not.toBeNull();
    expect(panel.root.querySelector(".authority-address")).toBeNull();
  });

  it("keeps the authorities of other nodes when told which are remote", () => {
    stubRpc({});
    const panel = buildAuthoritiesPanel({ current: settings(), info: INFO, onChanged: async () => {} });
    expect(panel.remote()).toEqual([REMOTE]);
    expect(panel.ownChecked()).toBe(true);
  });
});

describe("settingsWithAuthorities", () => {
  it("keeps the friend list and the friends choice", () => {
    const current = {
      ...settings(),
      friends: [{ address: "did:key:zFriend", label: "F" }],
      max_hops: 0,
    };
    const input = settingsWithAuthorities(current, [OWN]);
    expect(input.friends).toEqual(current.friends);
    expect(input.max_hops).toBe(0);
  });
});
