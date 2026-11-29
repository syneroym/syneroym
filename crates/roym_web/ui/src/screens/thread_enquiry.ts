import type { CardRow } from "./messages";

export function newestVersionMap(
  allCards: CardRow[],
  cardType: string,
  idField: string,
): Map<string, string> {
  const map = new Map<string, string>();
  for (const c of allCards) {
    if (c.card_type === cardType && c.verified && c.record_id) {
      const id = (c.data as Record<string, unknown> | undefined)?.[idField];
      if (typeof id === "string" && id) {
        const currNewestRecord = map.get(id);
        if (!currNewestRecord) {
          map.set(id, c.record_id);
        } else {
          const existing = allCards.find((x) => x.record_id === currNewestRecord);
          const cVer = c.version_count ?? 0;
          const exVer = existing?.version_count ?? 0;
          if (
            cVer > exVer ||
            (cVer === exVer && c.sender_timestamp_ms > (existing?.sender_timestamp_ms ?? 0))
          ) {
            map.set(id, c.record_id);
          }
        }
      }
    }
  }
  return map;
}

export function computeNewestRequestMap(allCards: CardRow[]): Map<string, string> {
  return newestVersionMap(allCards, "enquiry", "enquiry_id");
}

export function computeNewestQuoteMap(allCards: CardRow[]): Map<string, string> {
  return newestVersionMap(allCards, "quote", "quote_id");
}

export function isQuoteSuperseded(
  cardRow: CardRow,
  allCards: CardRow[],
  newestRequestMap: Map<string, string>,
): boolean {
  const reqRecordId = cardRow.data?.enquiry_record_id;
  if (cardRow.card_type === "quote" && cardRow.verified && reqRecordId) {
    const matchingReq = allCards.find(
      (c) =>
        c.card_type === "enquiry" &&
        (c.record_id === reqRecordId ||
          c.data?.enquiry_id === cardRow.data?.enquiry_id),
    );
    const reqId = matchingReq?.data?.enquiry_id;
    if (matchingReq && reqId) {
      const newestRecordId = newestRequestMap.get(reqId);
      if (newestRecordId && newestRecordId !== reqRecordId) {
        return true;
      }
    }
  }
  return false;
}

export function cardAgreementId(card: CardRow): string | undefined {
  const d = card.data as Record<string, unknown> | undefined;
  if (!d) return undefined;
  if (typeof d.agreement === "string" && d.agreement) return d.agreement;
  if (card.card_type === "agreement-receipt" && typeof d.quote_record_id === "string" && d.quote_record_id) {
    return d.quote_record_id;
  }
  return undefined;
}

function isBetterAgreementCard(candidate: CardRow, current: CardRow): boolean {
  const candidateRepeat = Boolean(candidate.repeat);
  const currentRepeat = Boolean(current.repeat);
  if (candidateRepeat !== currentRepeat) {
    return !candidateRepeat;
  }
  if (candidate.sender_timestamp_ms !== current.sender_timestamp_ms) {
    return candidate.sender_timestamp_ms > current.sender_timestamp_ms;
  }
  return candidate.message_id > current.message_id;
}

/**
 * Picks the message ID that hosts each agreement's panel in the thread.
 *
 * Compares `(sender_timestamp_ms, message_id)` directly (matching
 * `transaction.thread` sort order) rather than relying on input array order.
 * When `loadedMessageIds` is supplied, only cards present in the loaded
 * `conversation.history` page are considered. Non-repeat cards are preferred
 * over repeat cards; when every loaded card for an agreement is a repeat, the
 * newest repeat card hosts the panel so the panel is still drawn.
 */
export function computeNewestAgreementCardMap(
  allCards: CardRow[],
  loadedMessageIds?: ReadonlySet<string>,
): Map<string, string> {
  const bestByAgreement = new Map<string, CardRow>();
  for (const c of allCards) {
    if (!c.verified || !c.message_id) continue;
    if (loadedMessageIds && !loadedMessageIds.has(c.message_id)) continue;
    const agrId = cardAgreementId(c);
    if (!agrId) continue;
    const current = bestByAgreement.get(agrId);
    if (!current || isBetterAgreementCard(c, current)) {
      bestByAgreement.set(agrId, c);
    }
  }
  const map = new Map<string, string>();
  for (const [agrId, card] of bestByAgreement) {
    map.set(agrId, card.message_id);
  }
  return map;
}

/**
 * Whether a card message is a duplicate repeat that should be skipped when
 * rendering the thread. A repeat card that was selected to host its
 * agreement's panel (because no non-repeat card for that agreement is in the
 * loaded page) is kept so the panel can be drawn.
 */
export function isSkippedRepeatCard(
  cardRow: CardRow | undefined,
  newestAgreementCardMap?: Map<string, string>,
): boolean {
  if (!cardRow?.repeat) return false;
  const agrId = cardAgreementId(cardRow);
  if (agrId && newestAgreementCardMap?.get(agrId) === cardRow.message_id) {
    return false;
  }
  return true;
}

