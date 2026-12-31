import { afterEach, describe, expect, it, vi } from "vitest";
import HINDI from "../i18n/hi.ftl?raw";
import { activate, activateWith } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderSafety } from "./safety";

afterEach(async () => {
  document.body.replaceChildren();
  vi.unstubAllGlobals();
  await activate("en");
});

function report(category: string, kind: string, status: string) {
  return { report_id: "r1", subject_kind: kind, subject_id: "Zq-id", category, status };
}

async function reportRows(rows: unknown[]): Promise<string[]> {
  stubRpc({
    "profile.policy": () => ({ statement: "Zq policy" }),
    "block.list": () => [],
    "report.list": () => rows,
    "contacts.limits": () => ({ window_secs: 60, max_per_window: 3 }),
  });
  const host = document.createElement("div");
  await renderSafety(host);
  await vi.waitFor(() => expect(host.querySelector(".report-row")).not.toBeNull());
  return [...host.querySelectorAll(".report-row span")].map((el) => el.textContent ?? "");
}

describe("the report list", () => {
  it("shows the codes as they are in English", async () => {
    expect(await reportRows([report("fraud", "person", "open")])).toEqual([
      "fraud - person Zq-id [open]",
    ]);
  });

  it("shows each code as a Hindi word", async () => {
    await activateWith("hi", { hi: async () => HINDI });
    const [row] = await reportRows([report("fraud", "person", "open")]);
    expect(row).not.toContain("fraud");
    expect(row).not.toContain("person");
    expect(row).not.toContain("[open]");
    expect(row).toMatch(/[ऀ-ॿ]/);
  });

  it("shows a code it does not know, or an inherited name, as it came", async () => {
    await activateWith("hi", { hi: async () => HINDI });
    const rows = await reportRows([
      report("constructor", "toString", "__proto__"),
      report("new-kind", "intent", "open"),
    ]);
    expect(rows[0]).toContain("constructor - toString Zq-id [__proto__]");
    expect(rows[1]).toContain("new-kind");
  });

  it("offers the codes as the option values", async () => {
    stubRpc({
      "profile.policy": () => ({}),
      "block.list": () => [],
      "report.list": () => [],
      "contacts.limits": () => ({ window_secs: 60, max_per_window: 3 }),
    });
    const host = document.createElement("div");
    await renderSafety(host);
    const values = [...host.querySelectorAll("select option")].map((o) => (o as HTMLOptionElement).value);
    expect(values).toContain("harassment");
    expect(values).toContain("person");
  });
});

describe("the answer to a contact's question", () => {
  it("shows the setting, and writes it when the box changes", async () => {
    let answer = "ask";
    const calls = stubRpc({
      "profile.policy": () => ({}),
      "block.list": () => [],
      "report.list": () => [],
      "contacts.limits": () => ({ window_secs: 60, max_per_window: 3 }),
      "transaction.contact-settings": ({ answer_contacts }) => {
        answer = (answer_contacts as string) ?? answer;
        return { answer_contacts: answer };
      },
    });
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderSafety(host);
    const box = host.querySelector<HTMLInputElement>(".contact-answer-setting input")!;
    expect(box.checked).toBe(true);

    box.click();

    await vi.waitFor(() => expect(box.disabled).toBe(false));
    expect(box.checked).toBe(false);
    const writes = calls.filter((c) => c.method === "transaction.contact-settings");
    expect(writes.map((c) => c.params)).toEqual([{}, { answer_contacts: "off" }]);
    host.remove();
  });

  async function setting(save: () => unknown): Promise<HTMLInputElement> {
    stubRpc({
      "profile.policy": () => ({}),
      "block.list": () => [],
      "report.list": () => [],
      "contacts.limits": () => ({ window_secs: 60, max_per_window: 3 }),
      "transaction.contact-settings": save,
    });
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderSafety(host);
    return host.querySelector<HTMLInputElement>(".contact-answer-setting input")!;
  }

  it("shows the value of the node again after a save that failed", async () => {
    let calls = 0;
    const box = await setting(() =>
      ++calls === 1 ? { answer_contacts: "ask" } : new Error("Zq not saved"),
    );

    box.click();

    const status = box.closest(".contact-answer-setting")!;
    await vi.waitFor(() => expect(status.textContent).toContain("Zq not saved"));
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(false);
  });

  it("keeps the box off limits when the value cannot be read", async () => {
    const box = await setting(() => new Error("Zq not read"));

    const status = box.closest(".contact-answer-setting")!;
    await vi.waitFor(() => expect(status.textContent).toContain("Zq not read"));
    expect(box.disabled).toBe(true);
  });
});
