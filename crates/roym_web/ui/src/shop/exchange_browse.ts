// The browse view of the Exchanges tab: one source's results, its filter
// panel and the two actions on a result. The main script loads this chunk the
// first time the person picks a source.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { type ShopTabState, openTab } from "../navigation";
import {
  type BrowseAnswer,
  type BrowseQuery,
  type ShownPage,
  type ShownResult,
  mergePages,
  sourceBrowse,
  shownResults,
} from "./browse_client";
import { renderFilterPanel } from "./filter_panel";
import { renderResults } from "./results_list";

const PAGE_SIZE = 20;

export interface ExchangeBrowseOptions {
  source: string;
  kind?: "offer" | "want";
  panel: HTMLElement;
  results: HTMLElement;
  onBusy: (busy: boolean) => void;
  /// A line the caller adds under one card (the membership verdict).
  extra?: (shown: ShownResult, card: HTMLElement, answer: BrowseAnswer) => void;
}

export interface ExchangeBrowseView {
  /// Runs a first page with the filters already chosen and `text`.
  setText(text: string | undefined): Promise<void>;
}

function emptyPage(): ShownPage {
  return { shown: [], hidden: 0, repeated: 0 };
}

function openResult(shown: ShownResult, shopOnly: boolean, foundAt: string): void {
  const shopAddress = shown.check.shop_address;
  const ownerDid = shown.check.issuer;
  if (!shopAddress || !ownerDid) return;
  const state: ShopTabState = { ownerDid, shopAddress, foundAt };
  if (!shopOnly) {
    state.intentId = shown.intentId;
    state.envelope = shown.result.envelope;
    state.canAgreeAsListed = shown.check.can_agree_as_listed;
  }
  void openTab("shop", state);
}

export function createExchangeBrowse(options: ExchangeBrowseOptions): ExchangeBrowseView {
  const { source, kind, panel, results, onBusy, extra } = options;
  let query: BrowseQuery = { kind, thumbnails: true, page: { size: PAGE_SIZE } };
  let page: ShownPage = emptyPage();

  const run = async (next: BrowseQuery, append = false): Promise<void> => {
    const clean: BrowseQuery = {
      ...next,
      thumbnails: true,
      page: { ...(next.page ?? {}), size: PAGE_SIZE },
    };
    onBusy(true);
    try {
      const checked = await sourceBrowse(source, clean);
      const shown = shownResults(checked.answer, checked.checks);
      query = clean;
      page = append ? mergePages(page, shown) : shown;
      const nextCursor = checked.answer.next_cursor;
      renderFilterPanel(panel, {
        answer: checked.answer,
        query,
        onQuery: (chosen) => void run(chosen),
        search: false,
      });
      renderResults(results, page, checked.answer, {
        foundAt: source,
        onOpen: (entry) => openResult(entry, false, source),
        onOpenShop: (entry) => openResult(entry, true, source),
        onMore: nextCursor
          ? () =>
              void run(
                { ...query, page: { size: PAGE_SIZE, cursor: nextCursor } },
                true,
              )
          : undefined,
        extra: (entry, card) => extra?.(entry, card, checked.answer),
      });
    } catch (err) {
      results.replaceChildren(
        text(
          "p",
          t("exchanges-browse-failed", { detail: errText(err) }),
          "exchanges-browse-error",
        ),
      );
    } finally {
      onBusy(false);
    }
  };

  return {
    setText(text) {
      page = emptyPage();
      query = { ...query, text, page: { size: PAGE_SIZE } };
      return run(query);
    },
  };
}
