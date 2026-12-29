// The opinions of a deal in its panel: what this person and the other party
// wrote, where that stands, and the buttons that write, change, take back and
// answer. It only draws what the panel read.

import { text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { button, toggleForm } from "./form_parts";
import { opinionCard, ownWords } from "./opinion_card";
import { opinionAnswerForm, opinionDeleteForm, opinionForm } from "./opinion_form";
import { isSealed, type OpinionFacts, opinionLines } from "./opinion_words";
import { withdrawForm } from "./outcome_form";
import type { OutcomeInput } from "./outcome_slot";
import { isOpen } from "./outcome_words";
import type {
  OpinionWords,
  OutcomeKind,
  OutcomeStatus,
  OutcomeStatusOutput,
  OutcomeWriteOutput,
  ReadOpinionStateOutput,
} from "./types";

export interface OpinionContext {
  deal: OutcomeInput;
  status: OutcomeStatusOutput;
  /// What the home exchange said, when a read of it has worked.
  read?: ReadOpinionStateOutput;
  readError?: string;
  /// A read is on its way, so nothing can be sent from what is shown.
  busy: boolean;
  onSent: (answer: OutcomeWriteOutput) => void;
  onDeleted: () => void;
  now: number;
}

function rowOf(status: OutcomeStatusOutput, kind: OutcomeKind): OutcomeStatus | undefined {
  return status.records.find((row) => row.kind === kind);
}

/// Where this person's own opinion stands.
function own(ctx: OpinionContext) {
  const row = rowOf(ctx.status, "opinion");
  const withdrawal = rowOf(ctx.status, "opinion-withdrawal");
  const mine = ctx.read?.mine;
  return {
    row,
    held: Boolean(row?.published_record_id) || row?.state === "kept" || mine !== undefined,
    sending: isOpen(row),
    withdrawn: withdrawal?.state === "accepted" || mine?.withdrawal !== undefined,
    takingBack: isOpen(withdrawal),
    removed: mine?.removed_at_secs !== undefined,
  };
}

/// Until when a first opinion is taken. When the other party wrote, the exchange
/// counts the time from that.
function writeEnd(ctx: OpinionContext): number | undefined {
  if (ctx.read?.other_wrote) return ctx.read.window_ends_at_secs;
  return ctx.status.opinion.first_write_until_secs;
}

export function canWriteFirst(ctx: OpinionContext): boolean {
  const mine = own(ctx);
  if (mine.held || mine.sending || mine.withdrawn) return false;
  if (!ctx.status.home_exchange) return true;
  if (ctx.status.opinion.refused !== undefined || !isSealed(ctx.read)) return false;
  const end = writeEnd(ctx);
  return end === undefined || ctx.now < end;
}

function facts(ctx: OpinionContext, home: string): OpinionFacts {
  const mine = own(ctx);
  return {
    name: shortAddress(ctx.status.other_did),
    exchange: exchangeName(home),
    held: mine.held,
    sending: mine.sending,
    withdrawn: mine.withdrawn,
    told: rowOf(ctx.status, "final-proof")?.state === "accepted",
    firstWriteUntil: ctx.status.opinion.first_write_until_secs,
    refused: ctx.status.opinion.refused,
    now: ctx.now,
  };
}

function statusLines(ctx: OpinionContext): HTMLElement[] {
  const home = ctx.status.home_exchange;
  if (!home) return [text("p", t("opinion-no-exchange"), "opinion-line opinion-line-no-home")];
  const failed = ctx.readError
    ? [text("p", ctx.readError, "error-text opinion-read-failed")]
    : [];
  const lines = opinionLines(ctx.read, facts(ctx, home));
  return [
    ...failed,
    ...lines.map((l) => text("p", l.text, `opinion-line opinion-line-${l.kind}`)),
  ];
}

function ownCard(ctx: OpinionContext): HTMLElement[] {
  const mine = ctx.read?.mine;
  if (mine && ctx.status.home_exchange) {
    const source = exchangeName(ctx.status.home_exchange);
    return [opinionCard(mine, { title: t("opinion-yours"), source })];
  }
  const row = rowOf(ctx.status, "opinion");
  const words = ctx.status.opinion.words;
  return row && words ? [ownWords(words, row.record_id)] : [];
}

/// A button that opens a form in `slot`.
function formButton(
  ctx: OpinionContext,
  slot: HTMLElement,
  name: string,
  label: string,
  kind: string,
  make: () => HTMLElement,
): HTMLButtonElement {
  const el = button(label, name, () => toggleForm(slot, kind, make));
  el.disabled = ctx.busy;
  return el;
}

/// The other party's opinion, with the button that answers it.
function theirCard(ctx: OpinionContext, slot: HTMLElement): HTMLElement[] {
  const theirs = ctx.read?.theirs;
  const home = ctx.status.home_exchange;
  if (!theirs || !home) return [];
  const card = opinionCard(theirs, { title: t("opinion-theirs"), source: exchangeName(home) });
  if (isSealed(ctx.read) || theirs.state !== "checked" || theirs.removed_at_secs !== undefined) {
    return [card];
  }
  const response = rowOf(ctx.status, "opinion-response");
  const answer = formButton(
    ctx,
    slot,
    "opinion-answer",
    response ? t("opinion-answer-again") : t("opinion-answer"),
    "opinion-answer-form",
    () => opinionAnswerForm(ctx.deal, ctx.status.other_did, ctx.onSent),
  );
  if (isOpen(response)) answer.disabled = true;
  return [card, answer];
}

function writeForm(ctx: OpinionContext, previous?: OpinionWords): HTMLElement {
  return opinionForm({
    deal: ctx.deal,
    name: shortAddress(ctx.status.other_did),
    otherDid: ctx.status.other_did,
    homeExchange: ctx.status.home_exchange,
    previous,
    revealed: !isSealed(ctx.read),
    onSent: ctx.onSent,
  });
}

/// What taking the opinion back does, which depends on whether it was read.
function takeBackAbout(ctx: OpinionContext): string {
  return isSealed(ctx.read) ? t("opinion-take-back-sealed") : t("opinion-take-back-read");
}

/// The buttons for this person's own opinion. A change or a take back needs a
/// read of the exchange, because what they do depends on who has read it.
function ownButtons(ctx: OpinionContext, slot: HTMLElement): HTMLElement[] {
  const mine = own(ctx);
  const home = ctx.status.home_exchange;
  if (canWriteFirst(ctx)) {
    const make = () => writeForm(ctx);
    const label = t("opinion-write");
    return [formButton(ctx, slot, "opinion-write", label, "opinion-write-form", make)];
  }
  const known = !home || ctx.read !== undefined;
  if (!known || !mine.held || mine.withdrawn || mine.removed) return [];
  if (mine.sending || mine.takingBack) return [];
  const out: HTMLElement[] = [];
  const words = ctx.status.opinion.words;
  if (words && ctx.read?.state !== "published") {
    const make = () => writeForm(ctx, words);
    const label = t("opinion-change");
    out.push(formButton(ctx, slot, "opinion-change", label, "opinion-write-form", make));
  }
  if (home) {
    const make = () =>
      withdrawForm(ctx.deal.agreement, ctx.onSent, "opinion", takeBackAbout(ctx));
    const label = t("opinion-take-back");
    out.push(formButton(ctx, slot, "opinion-take-back", label, "opinion-withdraw-form", make));
  } else if (mine.row?.state === "kept") {
    const make = () => opinionDeleteForm(ctx.deal.agreement, ctx.onDeleted);
    const label = t("opinion-delete");
    out.push(formButton(ctx, slot, "opinion-delete", label, "opinion-delete-form", make));
  }
  return out;
}

function slot(className: string): HTMLElement {
  const el = document.createElement("div");
  el.className = className;
  return el;
}

export function opinionPart(ctx: OpinionContext): HTMLElement {
  const box = slot("opinion-part");
  const formSlot = slot("opinion-form-slot");
  const answerSlot = slot("opinion-answer-slot");
  const bar = slot("opinion-actions");
  bar.append(...ownButtons(ctx, formSlot));
  // The slots are drawn in every state, so a form the person is typing in has a
  // place after each redraw.
  box.append(
    text("h5", t("opinion-heading")),
    ...statusLines(ctx),
    ...ownCard(ctx),
    ...theirCard(ctx, answerSlot),
    answerSlot,
    bar,
    formSlot,
  );
  return box;
}
