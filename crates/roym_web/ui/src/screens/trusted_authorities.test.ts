import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import {
  offerAuthority,
  refreshTrusted,
  renderTrustedAuthorities,
  type TrustedAuthority,
} from "./trusted_authorities";

const ROW: TrustedAuthority = {
  issuer_did: "did:key:zGuild",
  address: "did:key:zAuthority",
  name: "Cycling Guild",
};

beforeEach(async () => {
  await activate("en");
});

afterEach(async () => {
  vi.unstubAllGlobals();
  await activate("en");
});

async function renderList(): Promise<HTMLElement> {
  const host = document.createElement("div");
  renderTrustedAuthorities(host);
  await vi.waitFor(() => expect(host.querySelector(".trust-authority-row")).not.toBeNull());
  return host;
}

describe("the trusted authorities list", () => {
  it("lists each authority with its DID and address", async () => {
    stubRpc({ "trust.list": () => ({ authorities: [ROW] }) });
    const host = await renderList();
    expect(host.querySelector(".trust-authority-name")?.textContent).toBe("Cycling Guild");
    expect(host.querySelector(".trust-authority-issuer")?.textContent).toContain("did:key:zGuild");
    expect(host.querySelector(".trust-authority-address")?.textContent).toContain(
      "did:key:zAuthority",
    );
  });

  it("says there is none yet when the list is empty", async () => {
    stubRpc({ "trust.list": () => ({ authorities: [] }) });
    const host = document.createElement("div");
    await renderTrustedAuthorities(host);
    expect(host.querySelector(".trust-empty")?.textContent).toContain("not trusted any authority");
  });

  it("removes one authority by its issuer DID and redraws the list", async () => {
    let rows: TrustedAuthority[] = [ROW];
    const calls = stubRpc({
      "trust.list": () => ({ authorities: rows }),
      "trust.remove": (params) => {
        rows = rows.filter((row) => row.issuer_did !== params.issuer_did);
        return { removed: true };
      },
    });
    const host = document.createElement("div");
    renderTrustedAuthorities(host);
    await vi.waitFor(() => expect(host.querySelector(".remove-trust")).not.toBeNull());

    (host.querySelector(".remove-trust") as HTMLButtonElement).click();
    await vi.waitFor(() => expect(host.querySelector(".trust-authority-row")).toBeNull());
    expect(calls.find((c) => c.method === "trust.remove")?.params).toEqual({
      issuer_did: ROW.issuer_did,
    });
    expect(host.querySelector(".trust-empty")).not.toBeNull();
  });

  it("shows a remove failure and keeps the row", async () => {
    stubRpc({
      "trust.list": () => ({ authorities: [ROW] }),
      "trust.remove": () => new Error("not now"),
    });
    const host = await renderList();
    (host.querySelector(".remove-trust") as HTMLButtonElement).click();
    await vi.waitFor(() => expect(host.querySelector(".row-error")).not.toBeNull());
    expect(host.querySelector(".row-error")?.textContent).toContain("not now");
    expect(host.querySelector(".trust-authority-row")).not.toBeNull();
  });
});

describe("offering an authority found through an exchange", () => {
  it("shows the full DID, starts unticked, and adds the confirmed DID with the address", async () => {
    const calls = stubRpc({
      "trust.list": () => ({ authorities: [] }),
      "trust.add": (params) => ({
        authority: { ...ROW, address: params.address as string, issuer_did: params.issuer_did as string },
      }),
    });
    const host = document.createElement("div");
    const onTrusted = vi.fn(async () => {});
    await offerAuthority(host, ROW.address, { name: ROW.name, issuer_did: ROW.issuer_did }, onTrusted);
    const tick = host.querySelector<HTMLInputElement>(".trust-offer-tick")!;
    expect(tick.checked).toBe(false);
    expect(host.querySelector(".trust-offer-did")?.textContent).toContain(ROW.issuer_did);

    tick.checked = true;
    tick.dispatchEvent(new Event("change"));
    await vi.waitFor(() => expect(onTrusted).toHaveBeenCalled());
    expect(calls.find((c) => c.method === "trust.add")?.params).toEqual({
      address: ROW.address,
      issuer_did: ROW.issuer_did,
    });
    expect(host.querySelector(".trust-offer-status")?.textContent).toContain("Trusted Cycling Guild");
  });

  it("shows the authority's own name and the exchange label separately", async () => {
    stubRpc({
      "trust.list": () => ({ authorities: [] }),
      "trust.add": (params) => ({
        authority: { ...ROW, address: params.address as string, issuer_did: params.issuer_did as string },
      }),
    });
    const host = document.createElement("div");
    await offerAuthority(
      host,
      ROW.address,
      { name: "Authority Reported Guild", issuer_did: ROW.issuer_did, exchange_label: "City Plumbers Guild" },
      async () => {},
    );
    expect(host.querySelector(".trust-offer-line")?.textContent).toContain("Authority Reported Guild");
    expect(host.querySelector(".trust-offer-line")?.textContent).not.toContain("City Plumbers Guild");
    expect(host.querySelector(".trust-offer-exchange-label")?.textContent).toContain("City Plumbers Guild");
  });

  it("does not offer an issuer already on the trusted list", async () => {
    const calls = stubRpc({
      "trust.list": () => ({ authorities: [ROW] }),
      "trust.add": () => {
        throw new Error("must not add an already trusted authority");
      },
    });
    const host = document.createElement("div");
    await offerAuthority(host, ROW.address, { name: ROW.name, issuer_did: ROW.issuer_did }, async () => {});
    expect(host.querySelector(".trust-offer-tick")).toBeNull();
    expect(host.querySelector(".trust-offer-already")?.textContent).toContain("already trusted");
    expect(calls.some((c) => c.method === "trust.add")).toBe(false);
  });

  it("shows an add refusal and lets the person tick again", async () => {
    const calls = stubRpc({
      "trust.list": () => ({ authorities: [] }),
      "trust.add": () =>
        new RpcError(-32602, "the authority named another issuer did", "Other", {
          code: "issuer-mismatch",
          address: "did:key:zElsewhere",
        }),
    });
    const host = document.createElement("div");
    const onTrusted = vi.fn(async () => {});
    await offerAuthority(host, ROW.address, { name: ROW.name, issuer_did: ROW.issuer_did }, onTrusted);
    const tick = host.querySelector<HTMLInputElement>(".trust-offer-tick")!;
    tick.checked = true;
    tick.dispatchEvent(new Event("change"));
    await vi.waitFor(() =>
      expect(host.querySelector(".trust-offer-status")?.textContent).toContain(
        "The authority at did:key:zElsewhere named another DID than the one you confirmed.",
      ),
    );
    expect(tick.checked).toBe(false);
    expect(tick.disabled).toBe(false);
    expect(onTrusted).not.toHaveBeenCalled();
    expect(calls.filter((c) => c.method === "trust.add")).toHaveLength(1);
  });

  it("refreshes the list on demand", async () => {
    let rows: TrustedAuthority[] = [];
    stubRpc({ "trust.list": () => ({ authorities: rows }) });
    const host = document.createElement("div");
    renderTrustedAuthorities(host);
    await vi.waitFor(() => expect(host.querySelector(".trust-empty")).not.toBeNull());
    rows = [ROW];
    await refreshTrusted(host);
    await vi.waitFor(() => expect(host.querySelector(".trust-authority-row")).not.toBeNull());
  });
});
