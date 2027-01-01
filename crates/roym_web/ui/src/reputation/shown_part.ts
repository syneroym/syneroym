// What a person shows about themself: numbers about their deals, and the deals
// that they chose. It is read from this node, which keeps what arrived in chat.

import { standingLines, type StandingCardData } from "../cards/templates/standing_card";
import { bringsCard } from "../contacts/open_work";
import { errText, text } from "../dom";
import { onFeed } from "../events";
import { formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { button } from "./form_parts";
import { distinctCounterparties, type ReadState } from "./reader_labels";
import { commitmentEl } from "./record_card";
import { dealLines, formedOn, giverOf, kindWords, viewCommitments } from "./record_words";
import type { PresentationView } from "./types";

interface ShownDeal {
  record_id: string;
  view: PresentationView;
}

interface ShownRecords {
  deals: ShownDeal[];
  standing_card?: StandingCardData & { signed_at_secs: number };
}

export interface ShownRead {
  state: ReadState;
  views: PresentationView[];
}

const line = (kind: string, words: string) =>
  text("p", words, `view-shown-line view-shown-${kind}`);

function standingEls(card: ShownRecords["standing_card"]): HTMLElement[] {
  if (!card) return [];
  const date = formatUtcDate(card.signed_at_secs);
  return [
    line("stated", t("view-shown-stated")),
    line("on", t("view-shown-on", { date })),
    ...standingLines(card).map((words) => line("number", words)),
    line("total-note", t("view-total-note")),
  ];
}

function dealEl(subject: string, deal: ShownDeal): HTMLElement {
  const { view } = deal;
  const card = document.createElement("div");
  card.className = "evidence-record view-shown-deal";
  card.dataset.recordId = deal.record_id;
  const formed = formedOn(view);
  const date = formed === undefined ? t("date-invalid") : formatUtcDate(formed);
  const commitments = viewCommitments(view, (c, at) => {
    const who = giverOf(view, c) === subject ? "subject" : "other";
    return t("view-shown-commitment", { n: String(at + 1), kind: kindWords(c), who });
  });
  card.append(
    line("made", t("view-shown-deal-made", { date })),
    ...dealLines(view).map((words) => line(words.kind, words.text)),
    ...commitments.map((words) => commitmentEl(words)),
  );
  return card;
}

function shownEls(subject: string, shown: ShownRecords): HTMLElement[] {
  const out = standingEls(shown.standing_card);
  if (shown.deals.length === 0) {
    return out.length > 0 ? out : [line("nothing", t("view-shown-nothing"))];
  }
  const views = shown.deals.map((deal) => deal.view);
  const count = String(distinctCounterparties(subject, views));
  out.push(
    line("chosen", t("view-shown-chosen")),
    ...shown.deals.map((deal) => dealEl(subject, deal)),
    line("others", t("view-shown-others", { count })),
  );
  return out;
}

/// Draws what `subject` shows in `host`, and reads it again when a card
/// arrives, until the part leaves the page.
export function renderShownPart(
  host: HTMLElement,
  subject: string,
  onRead: (read: ShownRead) => void,
): void {
  let reads = 0;
  const refresh = async () => {
    const mine = ++reads;
    try {
      const params = { subject_did: subject };
      const shown = await call<ShownRecords>("transaction.shown-records", params);
      if (mine !== reads) return;
      host.replaceChildren(...shownEls(subject, shown));
      onRead({ state: "read", views: shown.deals.map((deal) => deal.view) });
    } catch (err) {
      if (mine !== reads) return;
      const retry = button(t("messages-retry-button"), "view-shown-retry", () => void refresh());
      host.replaceChildren(text("p", errText(err), "error-text"), retry);
      onRead({ state: "failed", views: [] });
    }
  };
  const stop = onFeed((event) => {
    if (!host.isConnected) stop();
    else if (bringsCard(event)) void refresh();
  });
  void refresh();
}
