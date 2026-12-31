// The open part of a deal panel: where this node's records stand, what the other
// party published, the opinions and the forms that write. What it reads is kept
// outside the page, so a redraw of the thread draws it again with no new call.

import { errText, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { formatUtcDate } from "../i18n/format";
import { codeWord, messageId, t } from "../i18n/i18n";
import { call } from "../rpc";
import { watchedStanding } from "./deal_watches";
import { type ListState, newList, openList, renderList } from "./evidence_list";
import { findRecord, type Search, type SearchInput } from "./find_record";
import { button, toggleForm } from "./form_parts";
import {
  canWriteFirst,
  type OpinionContext,
  opinionPart,
  type ReadFirstForm,
  updateForms,
} from "./opinion_part";
import { publishForm, withdrawForm } from "./outcome_form";
import { isOpened, type OutcomeInput } from "./outcome_slot";
import {
  earlierVersionWords,
  isOpen,
  opinionReadErrorWords,
  readErrorWords,
  stateWords,
  writeWords,
} from "./outcome_words";
import { recordCard } from "./record_card";
import { kindWords } from "./record_words";
import { answerForm } from "./response_form";
import type {
  OutcomeKind,
  OutcomeStatus,
  OutcomeStatusOutput,
  OutcomeWriteOutput,
  ReadOpinionStateOutput,
} from "./types";

/// A search as the part shows it. `reading` and `error` belong to looking
/// further from a search that has found nothing yet.
type Read =
  | (Search & { reading?: boolean; error?: string })
  | { state: "failed"; message: string };

interface Loaded {
  status: OutcomeStatusOutput;
  /// This node's own record, when it has sent one.
  mine?: Read;
  /// Absent for a deal with no home exchange, which nothing is searched for.
  theirs?: Read;
  /// Where the opinions stand at the exchange, and why the last read failed.
  opinions?: ReadOpinionStateOutput;
  opinionError?: string;
}

interface DealState {
  input: OutcomeInput;
  /// Where the part is drawn now.
  host: HTMLElement;
  loaded?: Loaded;
  error?: string;
  loading?: Promise<void>;
  /// The records that the last write left out.
  leftOut: string[];
  list?: ListState;
}

const deals = new Map<string, DealState>();

const ROW_TITLES = new Map<string, string>([
  ["evidence", messageId("outcome-row-evidence")],
  ["response", messageId("outcome-row-response")],
  ["withdrawal", messageId("outcome-row-withdrawal")],
  ["opinion", messageId("outcome-row-opinion")],
  ["opinion-response", messageId("outcome-row-opinion-response")],
  ["opinion-withdrawal", messageId("outcome-row-opinion-withdrawal")],
  ["final-proof", messageId("outcome-row-final-proof")],
]);

async function search(input: SearchInput): Promise<Read> {
  try {
    return await findRecord(input);
  } catch (err) {
    return { state: "failed", message: readErrorWords(err) };
  }
}

/// What the two searches for this deal ask: this node's record about the other
/// party, and theirs about this person.
function searchInputs(input: OutcomeInput, status: OutcomeStatusOutput, home: string) {
  const evidence = status.records.find((row) => row.kind === "evidence");
  const mine: SearchInput | undefined = evidence && {
    exchange: home,
    subject: status.other_did,
    publisher: input.myDid,
    agreement: input.agreement,
    ownIds: [evidence.record_id, evidence.published_record_id ?? ""].filter(Boolean),
  };
  const theirs: SearchInput = {
    exchange: home,
    subject: input.myDid,
    publisher: status.other_did,
    agreement: input.agreement,
  };
  return { mine, theirs };
}

async function load(input: OutcomeInput): Promise<Loaded> {
  // A send is accepted by the node's own drive, so it runs before the read. A
  // drive that fails leaves the states as they are.
  await call("transaction.drive", {}).catch(() => undefined);
  const status = await call<OutcomeStatusOutput>("transaction.outcome", {
    agreement: input.agreement,
  });
  const home = status.home_exchange;
  if (!home) return { status };
  const asked = searchInputs(input, status, home);
  const mine = asked.mine && (await search(asked.mine));
  const theirs = await search(asked.theirs);
  return { status, mine, theirs, ...(await readOpinions(input.agreement, home)) };
}

async function readOpinions(
  agreement: string,
  home: string,
): Promise<Pick<Loaded, "opinions" | "opinionError">> {
  try {
    const opinions = await call<ReadOpinionStateOutput>("exchange.read-opinion-state", {
      agreement,
      home_exchange: home,
    });
    return { opinions };
  } catch (err) {
    return { opinionError: opinionReadErrorWords(err) };
  }
}

/// Asks only where the opinions stand, and then opens the form that needs to
/// know it. A read that fails opens no form.
async function readFirst(state: DealState, form: ReadFirstForm): Promise<void> {
  const loaded = state.loaded;
  const home = loaded?.status.home_exchange;
  if (state.loading || !loaded || !home) return;
  let open: ReadFirstForm | undefined;
  state.loading = readOpinions(state.input.agreement, home)
    .then((read) => {
      loaded.opinionError = read.opinionError;
      if (read.opinionError) return;
      loaded.opinions = read.opinions;
      open = form;
    })
    .finally(() => {
      state.loading = undefined;
      draw(state, state.host, open);
    });
  draw(state);
  await state.loading;
}

function reload(state: DealState): Promise<void> {
  state.loading ??= load(state.input)
    .then(
      (loaded) => {
        // A failed read keeps what an earlier one said about the opinions.
        if (loaded.opinionError) loaded.opinions = state.loaded?.opinions;
        state.loaded = loaded;
        state.error = undefined;
      },
      (err: unknown) => {
        state.error = errText(err);
      },
    )
    .finally(() => {
      state.loading = undefined;
      draw(state);
    });
  draw(state);
  return state.loading;
}

/// Reads again after a write or on request. A read that was already on its way
/// may hold the state from before, so a new one follows it.
async function refresh(state: DealState): Promise<void> {
  while (state.loading) await state.loading;
  if (state.list) {
    const { exchange, subject, open } = state.list;
    state.list = { ...newList(exchange, subject), open };
  }
  await reload(state);
}

function row(loaded: Loaded, kind: OutcomeKind): OutcomeStatus | undefined {
  return loaded.status.records.find((r) => r.kind === kind);
}

function removedOwnAt(loaded: Loaded): number | undefined {
  return loaded.mine?.state === "removed" ? loaded.mine.atSecs : undefined;
}

function statusRow(loaded: Loaded, status: OutcomeStatus): HTMLElement {
  const box = document.createElement("div");
  box.className = `outcome-row outcome-row-${status.kind}`;
  box.appendChild(text("p", codeWord(ROW_TITLES, status.kind), "outcome-row-title"));
  box.append(...stateWords(status).map((line) => text("p", line, "outcome-state")));
  const removed = status.kind === "evidence" ? removedOwnAt(loaded) : undefined;
  if (removed !== undefined) {
    const line = t("record-removed", { what: "record", date: formatUtcDate(removed) });
    box.appendChild(text("p", line, "outcome-removed"));
  } else if (!status.kind.endsWith("withdrawal")) {
    const earlier = earlierVersionWords(status);
    if (earlier) box.appendChild(text("p", earlier, "outcome-earlier"));
  }
  return box;
}

function leftOutNote(ids: string[]): HTMLElement[] {
  if (ids.length === 0) return [];
  const box = document.createElement("div");
  box.className = "outcome-left-out";
  box.appendChild(text("p", t("outcome-left-out", { count: ids.length })));
  const details = document.createElement("details");
  details.appendChild(text("summary", t("outcome-left-out-ids")));
  const list = document.createElement("ul");
  list.append(...ids.map((id) => text("li", id)));
  details.appendChild(list);
  box.appendChild(details);
  return [box];
}

/// The name a commitment has in this deal's panel: its number, and what this
/// node knows it to be.
function nameOf(input: OutcomeInput, id: string): string {
  const at = input.commitments.findIndex((c) => c.id === id);
  const c = input.commitments[at];
  if (!c) return id;
  const words = c.description || kindWords({ kind: c.kind ?? "", resource_kind: c.resource_kind ?? "" });
  return `${at + 1}. ${words}`;
}

function onSent(state: DealState) {
  return (answer: OutcomeWriteOutput) => {
    state.leftOut = answer.left_out;
    void refresh(state);
  };
}

function opinionContext(
  state: DealState,
  loaded: Loaded,
  open?: ReadFirstForm,
): OpinionContext {
  return {
    deal: state.input,
    status: loaded.status,
    read: loaded.opinions,
    readError: loaded.opinionError,
    watch: watchedStanding(state.input.agreement),
    busy: state.loading !== undefined,
    open,
    onReadFirst: (form) => void readFirst(state, form),
    onSent: onSent(state),
    onDeleted: () => void refresh(state),
    now: Math.floor(Date.now() / 1000),
  };
}

function publishButton(
  state: DealState,
  loaded: Loaded,
  home: string,
  slot: HTMLElement,
): HTMLButtonElement {
  const evidence = row(loaded, "evidence");
  const { status, mine } = loaded;
  const label = evidence ? t("outcome-publish-again") : t("outcome-publish");
  const el = button(label, "outcome-publish", () => {
    toggleForm(slot, "outcome-publish-form", () =>
      publishForm({
        agreement: state.input.agreement,
        homeExchange: home,
        otherDid: status.other_did,
        commitments: state.input.commitments,
        mayList: status.may_list,
        nameOf: (id) => nameOf(state.input, id),
        previous: mine?.state === "found" ? mine.item.record : undefined,
        publishedId: evidence?.published_record_id,
        opinionFirst: canWriteFirst(opinionContext(state, loaded)),
        onSent: onSent(state),
      }),
    );
  });
  el.disabled =
    isOpen(evidence) ||
    isOpen(row(loaded, "withdrawal")) ||
    row(loaded, "withdrawal")?.state === "accepted" ||
    removedOwnAt(loaded) !== undefined ||
    status.refused !== undefined;
  return el;
}

/// Shown only while some version of the record is public.
function withdrawButton(state: DealState, loaded: Loaded, slot: HTMLElement): HTMLElement[] {
  const withdrawal = row(loaded, "withdrawal");
  const published = row(loaded, "evidence")?.published_record_id;
  if (withdrawal?.state === "accepted" || (!published && loaded.mine?.state !== "found")) return [];
  const el = button(t("outcome-withdraw"), "outcome-withdraw", () => {
    toggleForm(slot, "outcome-withdraw-form", () =>
      withdrawForm(state.input.agreement, onSent(state)),
    );
  });
  el.disabled =
    isOpen(row(loaded, "evidence")) || isOpen(withdrawal) || removedOwnAt(loaded) !== undefined;
  return [el];
}

function answerButton(state: DealState, loaded: Loaded, slot: HTMLElement): HTMLButtonElement {
  const response = row(loaded, "response");
  const label = response ? t("outcome-answer-again") : t("outcome-answer");
  const el = button(label, "outcome-answer", () => {
    toggleForm(slot, "outcome-response-form", () =>
      answerForm(state.input, loaded.status.other_did, onSent(state)),
    );
  });
  el.disabled = isOpen(response) || removedOwnAt(loaded) !== undefined;
  return el;
}

/// The buttons that write and read again, and the place where their forms open.
function actions(state: DealState, loaded: Loaded, home: string): HTMLElement[] {
  const bar = document.createElement("div");
  bar.className = "outcome-actions";
  const slot = document.createElement("div");
  slot.className = "outcome-form-slot";
  const check = button(t("outcome-check-again"), "outcome-check", () => void refresh(state));
  const publish = publishButton(state, loaded, home, slot);
  bar.append(publish, ...withdrawButton(state, loaded, slot), check);
  if (state.loading) for (const el of bar.querySelectorAll("button")) el.disabled = true;
  const notes: HTMLElement[] = [];
  if (loaded.status.records.some(isOpen)) {
    notes.push(text("p", writeWords("outcome-in-progress"), "outcome-waiting-note"));
  }
  if (loaded.status.refused !== undefined) {
    notes.push(text("p", writeWords(loaded.status.refused), "outcome-refused"));
  }
  return [bar, ...notes, slot];
}

function describeIn(input: OutcomeInput) {
  return (id: string) => input.commitments.find((c) => c.id === id)?.description;
}

/// Continues a search that stopped at its page limit. A read that fails keeps
/// the place it started from: the pages before it need not be read again.
async function readFurther(state: DealState, loaded: Loaded, side: "mine" | "theirs") {
  const earlier = loaded[side];
  const home = loaded.status.home_exchange;
  const asked = home ? searchInputs(state.input, loaded.status, home)[side] : undefined;
  if (!asked || earlier?.state !== "not-found") return;
  loaded[side] = { ...earlier, reading: true, error: undefined };
  draw(state);
  const next = await search({ ...asked, cursor: earlier.cursor, removedAt: earlier.removedAt });
  loaded[side] = next.state === "failed" ? { ...earlier, error: next.message } : next;
  draw(state);
}

/// The button that reads further, and why the last try failed.
function lookFurther(state: DealState, loaded: Loaded, side: "mine" | "theirs"): HTMLElement[] {
  const read = loaded[side];
  if (read?.state !== "not-found") return [];
  const further = button(t("outcome-look-further"), "outcome-look-further", () => {
    void readFurther(state, loaded, side);
  });
  further.disabled = read.reading === true;
  if (!read.error) return [further];
  return [further, text("p", read.error, "error-text outcome-read-failed")];
}

/// The lines for a search that found no record. `none` is the line for a search
/// that read everything.
function missingLines(
  state: DealState,
  loaded: Loaded,
  side: "mine" | "theirs",
  none: string | undefined,
): HTMLElement[] {
  const read = loaded[side];
  if (read?.state === "failed") return [text("p", read.message, "error-text outcome-read-failed")];
  if (read?.state !== "not-found") return [];
  const removed: HTMLElement[] = [];
  if (side === "theirs" && read.removedAt !== undefined) {
    const line = t("outcome-removed-of-person", { date: formatUtcDate(read.removedAt) });
    removed.push(text("p", line, "outcome-removed"));
  }
  // A removed record cannot be tied to a deal, so the record of this deal can
  // still be on a page that was not read.
  if (read.cursor) {
    const line = text("p", t("outcome-not-found-newest"), "outcome-not-found");
    return [...removed, line, ...lookFurther(state, loaded, side)];
  }
  if (removed.length > 0 || none === undefined) return removed;
  return [text("p", none, "outcome-not-found")];
}

function mySection(state: DealState, loaded: Loaded, home: string): HTMLElement[] {
  const found = loaded.mine?.state === "found" ? loaded.mine.item : undefined;
  const source = exchangeName(home);
  if (found) {
    return [
      text("h5", t("outcome-your-record")),
      recordCard(found, { source, describe: describeIn(state.input) }),
    ];
  }
  const published = row(loaded, "evidence")?.state === "accepted";
  const none = published ? t("outcome-none-of-yours") : undefined;
  return missingLines(state, loaded, "mine", none);
}

function theirSection(state: DealState, loaded: Loaded, home: string): HTMLElement[] {
  const slot = document.createElement("div");
  slot.className = "outcome-answer-slot";
  const head = text("h5", t("outcome-their-record"));
  const found = loaded.theirs?.state === "found" ? loaded.theirs.item : undefined;
  if (!found) {
    // The place stays, so an answer that the person is typing is not lost when
    // a later search fails or finds no record.
    return [head, ...missingLines(state, loaded, "theirs", t("outcome-none-of-theirs")), slot];
  }
  const source = exchangeName(home);
  const card = recordCard(found, { source, describe: describeIn(state.input) });
  const answer = answerButton(state, loaded, slot);
  if (state.loading) answer.disabled = true;
  return [head, card, answer, slot];
}

function listSection(state: DealState, loaded: Loaded, home: string): HTMLElement[] {
  const host = document.createElement("div");
  host.className = "evidence-list";
  const open = button(t("evidence-list-open"), "evidence-list-open", () => {
    state.list ??= newList(home, loaded.status.other_did);
    if (state.list.open) {
      state.list.open = false;
      renderList(host, state.list);
    } else {
      renderList(host, state.list);
      openList(state.list);
    }
  });
  if (state.list?.open) {
    renderList(host, state.list);
    openList(state.list);
  }
  return [open, host];
}

function contents(state: DealState, open?: ReadFirstForm): HTMLElement[] {
  // A deal with no exchange has nothing to publish.
  const out: HTMLElement[] = state.input.homeExchange
    ? [text("h4", t("outcome-heading"))]
    : [];
  if (state.loading) out.push(text("p", t("outcome-reading"), "outcome-reading"));
  if (state.error) out.push(text("p", state.error, "error-text outcome-error"));
  const loaded = state.loaded;
  if (!loaded) {
    if (state.error) {
      out.push(button(t("outcome-check-again"), "outcome-check", () => void refresh(state)));
    }
    return out;
  }
  // A read that failed after an earlier one leaves what was read, and with it
  // any form that the person is typing in.
  out.push(...loaded.status.records.map((status) => statusRow(loaded, status)));
  const opinions = opinionPart(opinionContext(state, loaded, open));
  const home = loaded.status.home_exchange;
  if (!home) return [...out, opinions];
  out.push(...leftOutNote(state.leftOut), ...actions(state, loaded, home));
  out.push(...mySection(state, loaded, home), ...theirSection(state, loaded, home));
  out.push(opinions, ...listSection(state, loaded, home));
  return out;
}

/// The place where a form of this kind opens.
function slotOf(form: Element): string {
  if (form.classList.contains("outcome-response-form")) return ".outcome-answer-slot";
  if (form.classList.contains("opinion-answer-form")) return ".opinion-answer-slot";
  if ([...form.classList].some((name) => name.startsWith("opinion-"))) {
    return ".opinion-form-slot";
  }
  return ".outcome-form-slot";
}

/// An open form holds what the person typed, so it moves to the new drawing.
function keepForms(content: HTMLElement[], forms: Element[]): void {
  const drawn = document.createElement("div");
  drawn.append(...content);
  for (const form of forms) drawn.querySelector(slotOf(form))?.appendChild(form);
}

/// `from` is where the part was drawn last, which holds the open forms. `open`
/// is a form that this drawing opens.
function draw(state: DealState, from: HTMLElement = state.host, open?: ReadFirstForm): void {
  // What was read is kept, and is drawn when the part is opened again.
  if (!isOpened(state.input.agreement)) return;
  const forms = [...from.querySelectorAll(".outcome-form")];
  const content = contents(state, open);
  if (state.loaded) updateForms(forms, opinionContext(state, state.loaded));
  keepForms(content, forms);
  state.host.replaceChildren(...content);
}

export function renderOutcome(host: HTMLElement, input: OutcomeInput): void {
  let state = deals.get(input.agreement);
  if (!state) {
    state = { input, host, leftOut: [] };
    deals.set(input.agreement, state);
  }
  state.input = input;
  const drawnAt = state.host;
  state.host = host;
  if (!state.loaded && !state.loading && !state.error) void reload(state);
  else draw(state, drawnAt);
}
