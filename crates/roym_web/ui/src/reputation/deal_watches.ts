// Which ended deals the other party has written about, as this node's watch of
// the home exchange saw it. A thread reads it once, so that a closed deal can
// say it without asking an exchange.

import { call } from "../rpc";
import type { DealWatch } from "./types";

/// One read takes at most this many deals.
const MAX_DEALS = 100;

const wrote = new Set<string>();

export async function readDealWatches(agreements: string[]): Promise<void> {
  if (agreements.length === 0) return;
  try {
    const { watches } = await call<{ watches: DealWatch[] }>("exchange.deal-watches", {
      agreements: agreements.slice(0, MAX_DEALS),
    });
    for (const watch of watches) {
      if (watch.standing?.other_wrote) wrote.add(watch.agreement);
      else wrote.delete(watch.agreement);
    }
  } catch {
    // The line is a courtesy. The open part of a deal reads the state itself.
  }
}

export function otherWrote(agreement: string): boolean {
  return wrote.has(agreement);
}
