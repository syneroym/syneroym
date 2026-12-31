//! The texts that load later: the main script draws none of them, and the code
//! that does draw them waits until they are there.

import { afterEach, describe, expect, it, vi } from "vitest";
import english from "./reputation/en.ftl?raw";
import { findMessageIds } from "./scan";

const sources = import.meta.glob<string>(["../**/*.ts", "!../**/*.test.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});
/// The glob names a file of this folder `./x.ts`; make every path `../dir/x.ts`.
const modules = new Map(
  Object.entries(sources).map(([path, source]) => [
    path.startsWith("./") ? `../i18n/${path.slice(2)}` : path,
    source,
  ]),
);

const LATER = new Set([...english.matchAll(/^([a-z][a-z0-9-]*) *=/gm)].map((match) => match[1]));
const STATIC_IMPORT = /^(?:import|export)\s+(?!type\b)(?:[^;]*?\sfrom\s+)?["'](\.[^"']*)["']/gm;

function resolve(from: string, to: string): string | undefined {
  const parts = from.split("/").slice(0, -1);
  for (const part of to.split("/")) {
    if (part === ".") continue;
    if (part === ".." && parts.length > 0 && parts[parts.length - 1] !== "..") parts.pop();
    else parts.push(part);
  }
  const base = parts.join("/");
  return [`${base}.ts`, `${base}/index.ts`].find((path) => modules.has(path));
}

/// The modules that the entry script carries: all it reaches with `import`
/// lines, and not with `import()`.
function mainScript(): string[] {
  const seen = new Set(["../main.ts"]);
  for (const path of seen) {
    for (const match of (modules.get(path) ?? "").matchAll(STATIC_IMPORT)) {
      const next = resolve(path, match[1]);
      if (next !== undefined) seen.add(next);
    }
  }
  return [...seen];
}

describe("the main script", () => {
  it("reaches the modules it imports", () => {
    expect(mainScript()).toContain("../reputation/outcome_slot.ts");
    expect(mainScript()).not.toContain("../reputation/outcome_panel.ts");
  });

  it("draws no text that loads later", () => {
    const early = mainScript().flatMap((path) =>
      findMessageIds(modules.get(path) ?? "", path)
        .ids.filter((id) => LATER.has(id))
        .map((id) => `${path}: ${id}`),
    );
    expect(early).toEqual([]);
  });
});

describe("a lazy part that is the first to load", () => {
  afterEach(() => {
    vi.resetModules();
    vi.unstubAllGlobals();
  });

  it("waits for its texts before it draws", async () => {
    vi.resetModules();
    vi.stubGlobal("fetch", () => Promise.reject(new Error("no node")));
    const { homeNoticeSlot } = await import("../reputation/home_notice_slot");
    const { t } = await import("./i18n");
    expect(t("home-notice-where")).toBe("home-notice-where");

    const box = homeNoticeSlot({
      homeExchange: "did:key:zHomeExchangeAddress0001",
      otherDid: "did:key:zSomebody",
    });

    await vi.waitFor(() => expect(box.textContent).not.toContain("Checking"));
    expect(box.textContent).toContain("Opinions about this deal will be published at");
    expect(box.textContent).not.toMatch(/home-notice-/);
  });

  it("has its Hindi texts with Hindi", async () => {
    vi.resetModules();
    const { activate, t } = await import("./i18n");
    await activate("hi");

    expect(t("outcome-heading")).toMatch(/[ऀ-ॿ]/);

    await activate("en");
  });
});
