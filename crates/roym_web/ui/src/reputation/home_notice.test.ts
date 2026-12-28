import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { shortAddress } from "../groups/words";
import type * as notices from "./home_notice";

const HOME = "did:key:zHomeExchangeAddress0001";
const ELSEWHERE = "did:key:zOtherExchangeAddress0002";
const OWNER = "did:key:zExchangeOwnerPersonDid0003";
const OTHER = "did:key:zTheOtherPartyPersonDid0004";

const ANSWER = { name: "Guild", issuer_did: OWNER };

/// The module keeps what it has read while the page is open, so each test
/// starts with a fresh copy.
let homeNotice: typeof notices.homeNotice;

beforeEach(async () => {
  vi.resetModules();
  ({ homeNotice } = await import("./home_notice"));
});

afterEach(() => vi.unstubAllGlobals());

const lines = (box: HTMLElement) => [...box.children].map((child) => child.textContent);

/// The lines of a notice once the exchange has answered.
async function drawn(input: notices.HomeNoticeInput): Promise<HTMLElement> {
  const box = homeNotice(input);
  await vi.waitFor(() => expect(box.children.length).toBeGreaterThan(0));
  return box;
}

function stub(info: unknown = ANSWER, sources: unknown[] = []) {
  return stubRpc({
    "exchange.sources": () => ({ sources }),
    "exchange.probe-info": () => info,
  });
}

const where = (name: string) =>
  t("home-notice-where", { name, owner: shortAddress(OWNER) });
const answered = `Guild (${shortAddress(HOME)})`;

describe("the notice about where opinions are published", () => {
  it("says that nothing can be published when the deal names no exchange", () => {
    const calls = stub();
    const box = homeNotice({ otherDid: OTHER });
    expect(lines(box)).toEqual([t("home-notice-none")]);
    expect(calls).toEqual([]);
  });

  it("names the exchange and its owner, with the full DID on hover", async () => {
    stub();
    const box = await drawn({ homeExchange: HOME, foundAt: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([where(answered)]);
    expect((box.firstElementChild as HTMLElement).title).toBe(OWNER);
  });

  it("says the same when it does not know where the offering was found", async () => {
    stub();
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([where(answered)]);
  });

  it("says so when the deal names another exchange than the one found", async () => {
    stub();
    const box = await drawn({ homeExchange: HOME, foundAt: ELSEWHERE, otherDid: OTHER });
    expect(lines(box)).toEqual([where(answered), t("home-notice-elsewhere")]);
  });

  it("says that it could not check an exchange that does not answer", async () => {
    stub(new RpcError(-32000, "unreachable", "Other"));
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([
      t("home-notice-unchecked", { name: shortAddress(HOME) }),
    ]);
  });

  it("says the same for an address that runs no exchange", async () => {
    stub(null);
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([
      t("home-notice-unchecked", { name: shortAddress(HOME) }),
    ]);
  });

  it("says when the exchange does not say who runs it", async () => {
    stub({ name: "Guild" });
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([t("home-notice-no-owner", { name: answered })]);
  });

  it("warns when the other person runs the exchange", async () => {
    stub({ name: "Guild", issuer_did: OTHER });
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(box.querySelector(".home-notice-warning")?.textContent).toBe(
      t("home-notice-other-runs"),
    );
  });

  it("uses the person's own label, read once for two notices", async () => {
    const calls = stub(ANSWER, [{ did: HOME, label: "My Guild" }]);
    const input = { homeExchange: HOME, otherDid: OTHER };
    const first = await drawn(input);
    const second = await drawn(input);
    expect(lines(first)).toEqual([where("My Guild")]);
    expect(lines(second)).toEqual([where("My Guild")]);
    expect(calls.filter((c) => c.method === "exchange.sources")).toHaveLength(1);
  });

  it("asks an exchange once for two cards", async () => {
    const calls = stub();
    const input = { homeExchange: HOME, otherDid: OTHER };
    const [first, second] = [homeNotice(input), homeNotice(input)];
    await vi.waitFor(() => {
      expect(first.children.length).toBeGreaterThan(0);
      expect(second.children.length).toBeGreaterThan(0);
    });
    expect(calls.filter((c) => c.method === "exchange.probe-info")).toHaveLength(1);
  });

  it("asks again after a failed answer and a failed read of the labels", async () => {
    let failing = true;
    const calls = stubRpc({
      "exchange.sources": () =>
        failing ? new RpcError(-32000, "busy", "Other") : { sources: [{ did: HOME, label: "My Guild" }] },
      "exchange.probe-info": () => (failing ? new RpcError(-32000, "busy", "Other") : ANSWER),
    });
    const input = { homeExchange: HOME, otherDid: OTHER };
    await drawn(input);
    failing = false;
    const box = await drawn(input);
    expect(lines(box)).toEqual([where("My Guild")]);
    expect(calls).toHaveLength(4);
  });

  it("shows the given name with the address when the labels cannot be read", async () => {
    stubRpc({
      "exchange.sources": () => new RpcError(-32000, "busy", "Other"),
      "exchange.probe-info": () => ANSWER,
    });
    const box = await drawn({ homeExchange: HOME, otherDid: OTHER });
    expect(lines(box)).toEqual([where(answered)]);
  });
});
