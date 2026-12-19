// Resolving the want envelope a bid revision needs from the node's sources.

import { findListings, runEnvelope } from "../exchanges/search";

export async function findWantEnvelope(intentId: string): Promise<string | null> {
  const found = await findListings({
    kind: "want",
    intent_ids: [intentId],
    page: { size: 1 },
  });
  const hit = found.hits.find((entry) => entry.intent_id === intentId && entry.kind === "want");
  if (!hit) return null;
  return runEnvelope(found.runId, hit.record_id);
}
