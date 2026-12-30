// The notice about waiting questions, and the lines under a question card.

import { text } from "../dom";
import { onFeed } from "../events";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { type NameOf, readContactNames } from "./names";
import { bringsCard } from "./open_work";
import { isFormOpen, questionKey, renderQuestionForm, toggleForm } from "./question_form";
import { standingWords } from "./standing";
import type { QuestionCardData, QuestionKey, WaitingQuestion } from "./types";

/// A button that opens the form under it. What is open stays open after a redraw.
function chooser(key: QuestionKey, onChange?: () => void): HTMLElement[] {
  const form = document.createElement("div");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "button contact-choose";
  button.textContent = t("contact-question-choose");
  const draw = () => {
    if (isFormOpen(key)) renderQuestionForm(form, key, onChange);
    else form.replaceChildren();
  };
  button.onclick = () => {
    toggleForm(key);
    draw();
  };
  draw();
  return [button, form];
}

export function renderQuestionCard(
  host: HTMLElement,
  data: QuestionCardData,
  asker: string | undefined,
): void {
  const lines: HTMLElement[] = [];
  void readContactNames().then((nameOf) => {
    if (data.subject_did) {
      const name = nameOf(data.subject_did);
      lines.push(text("p", t("contact-standing-about", { name }), "contact-standing-about"));
    }
    const expired = (data.expires_at_secs ?? 0) <= Date.now() / 1000;
    const open = data.standing === "waiting" || data.standing === "begun";
    if (asker && open && !expired && data.question_id) {
      lines.push(...chooser({ asker_did: asker, question_id: data.question_id }));
    } else if (asker && data.standing) {
      const words = standingWords(open ? "expired" : data.standing);
      lines.push(text("p", words, "contact-standing"));
    }
    host.replaceChildren(...lines);
  });
}

interface Entry {
  box: HTMLElement;
  progress: HTMLElement;
}

interface Notice {
  host: HTMLElement;
  entries: Map<string, Entry>;
  reads: number;
}

function newEntry(notice: Notice, question: WaitingQuestion, nameOf: NameOf): Entry {
  const box = document.createElement("div");
  box.className = "contact-notice-entry";
  const names = { asker: nameOf(question.asker_did), subject: nameOf(question.subject_did) };
  const progress = text("p", "", "contact-notice-progress");
  const key = { asker_did: question.asker_did, question_id: question.question_id };
  box.append(
    text("p", t("contact-question-about", names), "contact-notice-about"),
    progress,
    ...chooser(key, () => void refresh(notice)),
  );
  return { box, progress };
}

/// Draws the list again. An entry that stays is kept as it is, so that a form
/// that the person has begun is not touched.
function draw(notice: Notice, questions: WaitingQuestion[], nameOf: NameOf): void {
  const kept = new Map<string, Entry>();
  for (const question of questions) {
    const id = questionKey(question);
    const entry = notice.entries.get(id) ?? newEntry(notice, question, nameOf);
    const { sent, of } = question;
    entry.progress.textContent =
      of === undefined ? "" : t("contact-question-progress", { sent: String(sent), of: String(of) });
    kept.set(id, entry);
  }
  for (const [id, entry] of notice.entries) {
    if (!kept.has(id)) entry.box.remove();
  }
  notice.entries = kept;
  if (kept.size === 0) {
    notice.host.replaceChildren();
    return;
  }
  if (!notice.host.querySelector("h3")) {
    notice.host.appendChild(text("h3", t("contact-notice-heading")));
  }
  for (const entry of kept.values()) {
    if (!entry.box.parentElement) notice.host.appendChild(entry.box);
  }
}

/// A read that fails leaves the notice as it was.
async function refresh(notice: Notice): Promise<void> {
  const mine = ++notice.reads;
  try {
    const out = await call<{ questions: WaitingQuestion[] }>("transaction.contact-questions", {});
    const nameOf = out.questions.length > 0 ? await readContactNames() : (did: string) => did;
    if (mine === notice.reads) draw(notice, out.questions, nameOf);
  } catch (err) {
    console.error("could not read the waiting questions", err);
  }
}

export function renderQuestionNotice(host: HTMLElement): void {
  const notice: Notice = { host, entries: new Map(), reads: 0 };
  const stop = onFeed((event) => {
    if (!host.isConnected) stop();
    else if (bringsCard(event)) void refresh(notice);
  });
  void refresh(notice);
}
