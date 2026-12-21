import { describe, expect, it } from "vitest";
import type { MergedHit } from "./search";
import { rank, type PersonalSignals } from "./personal_rank";

function hit(id: string, overrides: Partial<MergedHit> = {}): MergedHit {
  return {
    intent_id: id,
    record_id: `rec_${id}`,
    issuer: `did:key:z${id}`,
    title: id,
    summary: "",
    lang: "en",
    translations: [],
    categories: ["clothing"],
    conversation_address: "did:key:zConv",
    status: "active",
    verified: true,
    revocation_status: "good",
    age_secs: 1,
    sources: [],
    versions_differ: false,
    ...overrides,
  };
}

const NO_SIGNALS: PersonalSignals = { contacts: [], pastCounterparties: [] };

describe("personal ranking", () => {
  it("gives points for favourite and ordinary contacts", () => {
    const hits = [hit("a"), hit("b"), hit("c")];
    const signals: PersonalSignals = {
      contacts: [
        { person_did: "did:key:za", favourite: true },
        { person_did: "did:key:zb" },
      ],
      pastCounterparties: [],
    };
    expect(rank(hits, signals, "en").map((entry) => entry.intent_id)).toEqual(["a", "b", "c"]);
  });

  it("gives points for a past counterparty, language and distance", () => {
    const hits = [
      hit("plain", { lang: "hi" }),
      hit("past", { lang: "hi" }),
      hit("lang", { lang: "hi", translations: [{ lang: "en", title: "x" }] }),
      hit("near", { lang: "hi", distance_m: 4_000 }),
      hit("mid", { lang: "hi", distance_m: 20_000 }),
    ];
    const signals: PersonalSignals = { contacts: [], pastCounterparties: ["did:key:zpast"] };
    expect(rank(hits, signals, "en").map((entry) => entry.intent_id)).toEqual([
      "past",
      "near",
      "lang",
      "mid",
      "plain",
    ]);
  });

  it("keeps merge order on ties and with no signals", () => {
    const hits = [hit("b"), hit("a"), hit("c")];
    expect(rank(hits, NO_SIGNALS, "en").map((entry) => entry.intent_id)).toEqual(["b", "a", "c"]);
    const tied = [
      hit("b", { distance_m: 4_000 }),
      hit("a", { distance_m: 4_000 }),
    ];
    expect(rank(tied, NO_SIGNALS, "en").map((entry) => entry.intent_id)).toEqual(["b", "a"]);
  });

  it("reorders only the given page", () => {
    const hits = [hit("a"), hit("b")];
    const ranked = rank(hits, { contacts: [{ person_did: "did:key:zb", favourite: true }], pastCounterparties: [] }, "en");
    expect(ranked.map((entry) => entry.intent_id)).toEqual(["b", "a"]);
    expect(ranked).toHaveLength(hits.length);
    expect(ranked.map((entry) => entry.intent_id).sort()).toEqual(
      hits.map((entry) => entry.intent_id).sort(),
    );
  });
});
