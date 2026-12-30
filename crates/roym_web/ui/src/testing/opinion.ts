// Opinions about a deal for tests.

import type { ReadEarlierOpinion, ReadOpinionItem } from "../reputation/types";
import { AUTHOR, BUYER, day, evidenceItem } from "./evidence";

export interface OpinionSpec {
  id?: string;
  /// The quote author by default.
  author?: "author" | "buyer";
  rating?: number | null;
  text?: string;
  lang?: string;
  first?: { rating?: number | null; text: string };
  response?: { text: string; forRecord?: string };
  withdrawal?: "settled-otherwise" | "forgiven" | "complaint-withdrawn";
}

/// A deal whose later receipt half was signed on `day(1)`.
const VIEW = evidenceItem().record!.view;

/// A checked opinion that one party wrote about the other.
export function opinionItem(spec: OpinionSpec = {}): ReadOpinionItem {
  const id = spec.id ?? "opinion-1";
  const item: ReadOpinionItem = {
    record_id: id,
    author_did: spec.author === "buyer" ? BUYER : AUTHOR,
    received_at_secs: day(5),
    first_received_at_secs: day(5),
    state: "checked",
    membership: { kind: "no-credential" },
    opinion: {
      rating: spec.rating === undefined ? 1 : spec.rating,
      text: { lang: spec.lang ?? "en", text: spec.text ?? "Came on time." },
      view: VIEW,
    },
  };
  if (spec.first) {
    const first: ReadEarlierOpinion = {
      record_id: `${id}-first`,
      received_at_secs: day(5),
      state: "checked",
      content: {
        rating: spec.first.rating === undefined ? 0 : spec.first.rating,
        text: { lang: "en", text: spec.first.text },
        view: VIEW,
      },
    };
    item.first = first;
  }
  if (spec.response) {
    item.response = {
      record_id: `${id}-answer`,
      received_at_secs: day(6),
      for_record_id: spec.response.forRecord ?? id,
      state: "checked",
      content: { text: { lang: "en", text: spec.response.text } },
    };
  }
  if (spec.withdrawal) {
    item.withdrawal = {
      record_id: `${id}-withdrawal`,
      received_at_secs: day(7),
      for_record_id: id,
      state: "checked",
      content: spec.withdrawal,
    };
  }
  return item;
}

/// The same opinion with nothing checked.
export function uncheckedOpinion(spec: OpinionSpec = {}): ReadOpinionItem {
  const item = opinionItem(spec);
  return {
    ...item,
    state: "not-checked",
    membership: undefined,
    opinion: undefined,
    first: undefined,
    response: undefined,
    withdrawal: undefined,
  };
}
