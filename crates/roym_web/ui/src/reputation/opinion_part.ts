// The opinions of a deal in its panel: what this person and the other party
// wrote, where that stands, and the buttons that write, change, take back and
// answer. It only draws what the panel read.

import { text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";
import { button, toggleForm } from "./form_parts";
import { opinionCard, ownWords } from "./opinion_card";
import {
  opinionAnswerForm,
  opinionDeleteForm,
  opinionForm,
  type OpinionFormInput,
  updateOpinionForm,
} from "./opinion_form";
import { isSealed, type OpinionFacts, opinionLines } from "./opinion_words";
import { withdrawForm } from "./outcome_form";
import type { OutcomeInput } from "./outcome_slot";
import { isOpen } from "./outcome_words";
import type {
  OpinionStanding,
  OpinionWords,
  OutcomeKind,
  OutcomeStatus,
  OutcomeStatusOutput,
  OutcomeWriteOutput,
  ReadOpinionStateOutput,
} from "./types";

/// The forms whose words depend on who has read the opinion.
export type ReadFirstForm = "opinion-write-form" | "opinion-withdraw-form";

export interface OpinionContext {
  deal: OutcomeInput;
  status: OutcomeStatusOutput;
  /// What the home exchange said, when a read of it has worked.
  read?: ReadOpinionStateOutput;
  /// Why the last read failed. `read` is then from an earlier one.
  readError?: string;
  /// What this node's watch of the deal saw last.
  watch?: OpinionStanding;
  /// A read is on its way, so nothing can be sent from what is shown.
  busy: boolean;
  /// The form to open in this drawing, now that the exchange was read for it.
  open?: ReadFirstForm;
  /// Reads the exchange again, and then opens the form.
  onReadFirst: (form: ReadFirstForm) => void;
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
  const withdrawn = withdrawal?.state === "accepted" || mine?.withdrawal !== undefined;
  const takingBack = isOpen(withdrawal);
  const accepted = Boolean(row?.published_record_id);
  return {
    row,
    held: accepted || row?.state === "kept" || mine !== undefined,
    sending: isOpen(row),
    withdrawn,
    takingBack,
    removed: mine?.removed_at_secs !== undefined,
    gone: accepted && !mine && !withdrawn && !takingBack && showsOwn(ctx),
  };
}

/// Whether the exchange's answer would hold this person's opinion if it had
/// one. While sealed it holds none. An old "unknown" can be from before the
/// opinion was sent.
function showsOwn(ctx: OpinionContext): boolean {
  if (ctx.read?.state === "unknown") return ctx.readError === undefined;
  return !isSealed(ctx.read);
}

/// What is known about the time to write. While the exchange does not answer,
/// the watch can know that the other party wrote.
function writing(ctx: OpinionContext): OpinionStanding | undefined {
  const watched = ctx.readError !== undefined && ctx.watch?.other_wrote;
  return watched && !ctx.read?.other_wrote ? ctx.watch : ctx.read;
}

/// Until when a first opinion is taken. When the other party wrote, the exchange
/// counts the time from that.
function writeEnd(ctx: OpinionContext): number | undefined {
  const known = writing(ctx);
  if (known?.other_wrote) return known.window_ends_at_secs;
  return ctx.status.opinion.first_write_until_secs;
}

export function canWriteFirst(ctx: OpinionContext): boolean {
  const mine = own(ctx);
  if (mine.held || mine.sending || mine.withdrawn) return false;
  if (!ctx.status.home_exchange) return true;
  if (ctx.status.opinion.refused !== undefined || !isSealed(writing(ctx))) return false;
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
    gone: mine.gone,
    removed: mine.removed,
    unanswered: ctx.readError !== undefined,
    writing: writing(ctx),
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

function formInput(ctx: OpinionContext, previous?: OpinionWords): OpinionFormInput {
  return {
    deal: ctx.deal,
    name: shortAddress(ctx.status.other_did),
    otherDid: ctx.status.other_did,
    homeExchange: ctx.status.home_exchange,
    previous,
    revealed: !isSealed(ctx.read),
    onSent: ctx.onSent,
  };
}

/// What taking the opinion back does, which depends on whether it was read.
function takeBackAbout(ctx: OpinionContext): string {
  if (!isSealed(ctx.read)) return t("opinion-take-back-read");
  return t("opinion-take-back-sealed", { name: shortAddress(ctx.status.other_did) });
}

/// What a form of this person's own opinion does.
type OwnAct = "first" | "change" | "take-back";

/// Whether this person can do that now. The panel offers a button only then, and
/// an open form sends only then.
function takes(ctx: OpinionContext, act: OwnAct): boolean {
  if (act === "first") return canWriteFirst(ctx);
  const mine = own(ctx);
  const home = ctx.status.home_exchange;
  const known = !home || (ctx.read !== undefined && ctx.read.state !== "unknown");
  if (!known || !mine.held || mine.withdrawn || mine.removed || mine.gone) return false;
  if (mine.sending || mine.takingBack) return false;
  if (act === "take-back") return true;
  return ctx.status.opinion.words !== undefined && ctx.read?.state !== "published";
}

/// Why an open form can send nothing.
function whyOff(ctx: OpinionContext, home: string): string {
  const mine = own(ctx);
  const removedAt = ctx.read?.mine?.removed_at_secs;
  if (removedAt !== undefined) return t("opinion-removed", { date: formatUtcDate(removedAt) });
  if (mine.gone) return t("opinion-gone");
  if (mine.withdrawn) return t("opinion-form-off-withdrawn");
  if (mine.held && ctx.read?.state === "published") return t("outcome-send-opinion-published");
  const window = opinionLines(ctx.read, facts(ctx, home)).find((l) => l.kind === "window");
  return window?.text ?? t("opinion-form-off");
}

/// Brings the open forms of this person's opinion to what a new read said. A
/// form that can send nothing any more says why, and keeps what was typed.
export function updateForms(forms: Element[], ctx: OpinionContext): void {
  const home = ctx.status.home_exchange;
  if (!home) return;
  for (const form of forms as HTMLElement[]) {
    const takingBack = form.classList.contains("opinion-withdraw-form");
    if (!takingBack && !form.classList.contains("opinion-write-form")) continue;
    const change = form.dataset.change !== undefined;
    const act: OwnAct = takingBack ? "take-back" : change ? "change" : "first";
    const off = takes(ctx, act) ? undefined : whyOff(ctx, home);
    if (takingBack) {
      const about = form.querySelector(".outcome-form-about");
      if (about) about.textContent = off ?? takeBackAbout(ctx);
    } else {
      const previous = change ? ctx.status.opinion.words : undefined;
      updateOpinionForm(form, formInput(ctx, previous), off);
    }
    const send = form.querySelector<HTMLButtonElement>(".outcome-send");
    if (send) send.hidden = off !== undefined;
  }
}

/// A button for a form whose words depend on who has read the opinion. What
/// was read before can be days old, so the exchange is read again first.
function readFirstButton(
  ctx: OpinionContext,
  slot: HTMLElement,
  name: string,
  label: string,
  kind: ReadFirstForm,
  make: () => HTMLElement,
): HTMLButtonElement {
  if (!ctx.status.home_exchange) return formButton(ctx, slot, name, label, kind, make);
  if (ctx.open === kind) toggleForm(slot, kind, make);
  const el = button(label, name, () => {
    const open = slot.querySelector(".outcome-form");
    open?.remove();
    if (!open?.classList.contains(kind)) ctx.onReadFirst(kind);
  });
  el.disabled = ctx.busy;
  return el;
}

/// The buttons for this person's own opinion. A change or a take back needs a
/// read of the exchange, because what they do depends on who has read it.
function ownButtons(ctx: OpinionContext, slot: HTMLElement): HTMLElement[] {
  const mine = own(ctx);
  const home = ctx.status.home_exchange;
  if (takes(ctx, "first")) {
    const make = () => opinionForm(formInput(ctx));
    const label = t("opinion-write");
    return [formButton(ctx, slot, "opinion-write", label, "opinion-write-form", make)];
  }
  if (!takes(ctx, "take-back")) return [];
  const out: HTMLElement[] = [];
  if (takes(ctx, "change")) {
    const make = () => opinionForm(formInput(ctx, ctx.status.opinion.words));
    const label = t("opinion-change");
    out.push(readFirstButton(ctx, slot, "opinion-change", label, "opinion-write-form", make));
  }
  if (home) {
    const make = () =>
      withdrawForm(ctx.deal.agreement, ctx.onSent, "opinion", takeBackAbout(ctx));
    const label = t("opinion-take-back");
    out.push(readFirstButton(ctx, slot, "opinion-take-back", label, "opinion-withdraw-form", make));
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
