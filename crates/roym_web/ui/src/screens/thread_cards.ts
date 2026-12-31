// The cards of a chat thread. A thread is drawn again only when something
// happens, so a read that fails is tried again here. Without that, the deal
// panels would stay missing until the next event of the chat.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import type { CardRow } from "./messages";

/// How long to wait before each new try. After the last one, the thread waits
/// for the next event.
const RETRY_DELAYS_MS = [1000, 2000, 4000, 8000, 16000];

export interface ThreadCards {
  /// The cards of this read, or of the last read that worked.
  cards: CardRow[];
  /// The line to show when this read failed.
  failure?: HTMLElement;
}

/// Returns the card read of one thread. `redraw` is asked to draw the thread
/// again after a read failed.
export function threadCards(conversation: string, redraw: () => void): () => Promise<ThreadCards> {
  let last: CardRow[] = [];
  let failures = 0;
  let waiting = false;

  const retryLater = () => {
    if (waiting || failures >= RETRY_DELAYS_MS.length) return;
    waiting = true;
    setTimeout(() => {
      waiting = false;
      redraw();
    }, RETRY_DELAYS_MS[failures++]);
  };

  return async () => {
    // The sync files the cards of new messages. The stored cards can be read
    // without it.
    await call("transaction.sync", { conversation }).catch((err: unknown) => {
      console.warn("the chat cards could not be synced", err);
    });
    try {
      const res = await call<{ cards?: CardRow[] }>("transaction.thread", { conversation });
      last = res?.cards ?? [];
      failures = 0;
      return { cards: last };
    } catch (err) {
      console.warn("the chat cards could not be read", err);
      retryLater();
      const line = t("common-load-failed", { detail: errText(err) });
      return { cards: last, failure: text("p", line, "thread-cards-error error-text") };
    }
  };
}
