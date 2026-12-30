// Where the opinions of the ended deals stood when this node's watch last asked
// their home exchange. A thread reads it once, so that a closed deal can say
// that the other party wrote without asking an exchange.

import { call } from "../rpc";
import type { DealWatch, OpinionStanding } from "./types";

/// One read takes at most this many deals.
const MAX_DEALS = 100;

const standings = new Map<string, OpinionStanding>();

export async function readDealWatches(agreements: string[]): Promise<void> {
  if (agreements.length === 0) return;
  try {
    const { watches } = await call<{ watches: DealWatch[] }>("exchange.deal-watches", {
      agreements: agreements.slice(0, MAX_DEALS),
    });
    for (const watch of watches) {
      if (watch.standing) standings.set(watch.agreement, watch.standing);
      else standings.delete(watch.agreement);
    }
  } catch {
    // The line is a courtesy. The open part of a deal reads the state itself.
  }
}

export function watchedStanding(agreement: string): OpinionStanding | undefined {
  return standings.get(agreement);
}
