import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../testing/stub-rpc";
import { buildReadersPanel } from "./synorg_readers";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("the readers panel", () => {
  it("lists the readers and says what the list is for", async () => {
    stubRpc({
      "membership.readers": () => ({
        readers: [{ address: "did:key:zExchange", label: "River exchange", added_at_secs: 5 }],
      }),
    });
    const panel = await buildReadersPanel();
    expect(panel.querySelector(".readers-help")?.textContent).toContain("only after you add");
    expect(panel.querySelector(".readers-removal-note")?.textContent).toContain("one day");
    expect(panel.querySelector(".reader-did")?.textContent).toBe("did:key:zExchange");
    expect(panel.querySelector(".reader-label-text")?.textContent).toBe("River exchange");
  });

  it("adds a reader with its address and label, then shows it", async () => {
    let readers: Array<{ address: string; label: string; added_at_secs: number }> = [];
    const calls = stubRpc({
      "membership.readers": () => ({ readers }),
      "membership.add-reader": (params) => {
        readers = [{ address: String(params.address), label: String(params.label), added_at_secs: 1 }];
        return readers[0];
      },
    });
    const panel = await buildReadersPanel();
    expect(panel.querySelector(".reader-empty")).not.toBeNull();
    panel.querySelector<HTMLInputElement>(".reader-address")!.value = " did:key:zNew ";
    panel.querySelector<HTMLInputElement>(".reader-label")!.value = "New one";
    panel.querySelector<HTMLButtonElement>(".add-reader")!.click();
    await vi.waitFor(() => expect(panel.querySelector(".reader-did")?.textContent).toBe("did:key:zNew"));
    expect(calls.find((c) => c.method === "membership.add-reader")?.params).toEqual({
      address: "did:key:zNew",
      label: "New one",
    });
  });

  it("removes a reader, and shows the refusal on the add form", async () => {
    let readers = [{ address: "did:key:zOld", label: "", added_at_secs: 1 }];
    const calls = stubRpc({
      "membership.readers": () => ({ readers }),
      "membership.remove-reader": () => {
        readers = [];
        return { removed: true };
      },
      "membership.add-reader": () => new Error("at most 32 readers are allowed"),
    });
    const panel = await buildReadersPanel();
    panel.querySelector<HTMLButtonElement>(".remove-reader")!.click();
    await vi.waitFor(() => expect(panel.querySelector(".reader-empty")).not.toBeNull());
    expect(calls.find((c) => c.method === "membership.remove-reader")?.params).toEqual({
      address: "did:key:zOld",
    });
    panel.querySelector<HTMLInputElement>(".reader-address")!.value = "did:key:zAnother";
    panel.querySelector<HTMLButtonElement>(".add-reader")!.click();
    await vi.waitFor(() =>
      expect(panel.querySelector(".reader-status")?.textContent).toContain("at most 32 readers"),
    );
  });
});
