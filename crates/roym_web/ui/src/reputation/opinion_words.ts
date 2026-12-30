// The words of an opinion: its rating, when it was written, and where the
// opinions of a deal stand. These only build lines. They draw nothing and call
// nothing.

import { formatUtcDate } from "../i18n/format";
import { lookupText, messageId, t } from "../i18n/i18n";
import { writeWords } from "./outcome_words";
import type { Line } from "./record_words";
import type { OpinionStanding, ReadOpinionStateOutput, WritingLabel } from "./types";

/// Below this much time left to write, the deal warns.
const WINDOW_SOON_SECS = 2 * 86_400;

/// The ratings an opinion can have, where a higher one is better.
export const RATINGS = [0, 1, 2];

export const RATING_WORDS = new Map<number, string>([
  [0, messageId("opinion-rating-bad")],
  [1, messageId("opinion-rating-fair")],
  [2, messageId("opinion-rating-good")],
]);

export function ratingWords(rating: number | null | undefined): string {
  if (rating === null || rating === undefined) return t("opinion-rating-none");
  return lookupText(RATING_WORDS, rating) ?? String(rating);
}

export function writingLabelWords(label: WritingLabel): string {
  if (label.kind === "before-work-ended") return t("opinion-before-end");
  return t("opinion-after-end", { days: label.days });
}

/// What the deal panel knows about its own side, beside the exchange's answer.
export interface OpinionFacts {
  /// The other party and the exchange of the deal, as the person knows them.
  name: string;
  exchange: string;
  /// The exchange holds an opinion of this person about the deal.
  held: boolean;
  /// An opinion of this person is on its way.
  sending: boolean;
  withdrawn: boolean;
  /// The exchange held this person's opinion, and its answer has it no more.
  gone: boolean;
  /// The owner of the exchange removed it after both parties could read it.
  removed: boolean;
  /// The last read of the exchange failed, so what is shown can be old.
  unanswered: boolean;
  /// What is known about the time to write.
  writing?: OpinionStanding;
  /// The exchange accepted this node's report that the work ended.
  told: boolean;
  firstWriteUntil?: number;
  refused?: string;
  now: number;
}

/// Whether the exchange shows no opinion of the deal to anybody yet.
export function isSealed(read: OpinionStanding | undefined): boolean {
  return read?.state !== "revealed" && read?.state !== "published";
}

const line = (kind: string, text: string): Line => ({ kind, text });

function publicationLine(read: ReadOpinionStateOutput): Line[] {
  if (read.publish_at_secs === undefined) return [];
  const date = formatUtcDate(read.publish_at_secs);
  const words = read.publish_may_move_earlier
    ? t("opinion-publish-latest", { date })
    : t("opinion-publish-on", { date });
  return [line("publication", words)];
}

/// What happened to the other party's opinion, when there is none to show.
function missingLines(read: ReadOpinionStateOutput, name: string): Line[] {
  if (read.other_withdrew_sealed) return [line("other", t("opinion-other-withdrew"))];
  if (read.other_removed_sealed) return [line("other", t("opinion-other-removed"))];
  if (!read.theirs) return [line("other", t("opinion-other-wrote-none", { name }))];
  return [];
}

/// From the reveal on.
function sharedLines(read: ReadOpinionStateOutput, facts: OpinionFacts): Line[] {
  const name = facts.name;
  if (read.state === "published") {
    return [line("published", t("opinion-published-now")), ...missingLines(read, name)];
  }
  const lines = [line("revealed", t("opinion-revealed", { name })), ...publicationLine(read)];
  if (facts.held && !facts.withdrawn && !facts.gone && !facts.removed) {
    lines.push(line("resolution", t("opinion-resolution-can")));
  }
  return [...lines, ...missingLines(read, name)];
}

function sealedLines(facts: OpinionFacts): Line[] {
  if (facts.withdrawn) return [line("sealed", t("opinion-taken-back-sealed"))];
  return [line("sealed", t("opinion-sealed-mine", { name: facts.name }))];
}

/// The other party wrote, so the exchange counts this person's time to write.
function otherWroteLines(endsAt: number, facts: OpinionFacts): Line[] {
  const args = { name: facts.name, exchange: facts.exchange, date: formatUtcDate(endsAt) };
  if (facts.now >= endsAt) return [line("window", t("opinion-other-wrote-ended", args))];
  const words = facts.told
    ? t("opinion-other-wrote-told", args)
    : t("opinion-other-wrote", args);
  const lines = [line("window", words)];
  if (endsAt - facts.now < WINDOW_SOON_SECS) {
    lines.push(line("warning", t("opinion-window-soon")));
  }
  return lines;
}

/// For a person who has not written: until when they can, or why they cannot.
function firstWriteLines(facts: OpinionFacts): Line[] {
  const { writing } = facts;
  if (!isSealed(writing)) return [line("window", t("opinion-first-ended"))];
  if (writing?.other_wrote && writing.window_ends_at_secs !== undefined) {
    return otherWroteLines(writing.window_ends_at_secs, facts);
  }
  if (facts.refused !== undefined) return [line("window", writeWords(facts.refused))];
  const until = facts.firstWriteUntil;
  if (until === undefined) return [];
  const date = formatUtcDate(until);
  if (facts.now < until) return [line("window", t("opinion-first-until", { date }))];
  // The time is longer when the other party wrote, which only the exchange knows.
  const words = facts.unanswered
    ? t("opinion-first-maybe-ended", { date, name: facts.name })
    : t("opinion-first-ended-on", { date });
  return [line("window", words)];
}

/// The lines of a deal that names an exchange.
export function opinionLines(
  read: ReadOpinionStateOutput | undefined,
  facts: OpinionFacts,
): Line[] {
  const lines: Line[] = [];
  if (read && !isSealed(read)) lines.push(...sharedLines(read, facts));
  else if (read?.state === "sealed" && facts.held) lines.push(...sealedLines(facts));
  if (facts.gone) lines.push(line("gone", t("opinion-gone")));
  if (!facts.held && !facts.sending) lines.push(...firstWriteLines(facts));
  return lines;
}
