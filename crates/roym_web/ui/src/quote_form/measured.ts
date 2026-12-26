// Which offering a quote is about, as far as the quote form knows it.

type QuotedCard = { card_type?: string; data?: Record<string, unknown> };

/// The offering the card names for the quote: the demanded one, or the one the
/// card's own terms carry.
export function quotedIntentId(data: Record<string, unknown> | undefined): string | undefined {
  return (
    (data?.demand_intent_id as string | undefined) ??
    (data?.terms as { intent_id?: string } | undefined)?.intent_id
  );
}

/// The terms to measure. For a quote that answers an enquiry, the node adds the
/// enquiry's offering id when it signs, and that hidden field counts in the size
/// limit.
export function termsToMeasure(
  terms: Record<string, unknown>,
  card: QuotedCard,
): Record<string, unknown> {
  const intentId =
    quotedIntentId(card.data) ??
    (card.card_type === "enquiry" ? (card.data?.intent_id as string | undefined) : undefined);
  return intentId ? { ...terms, intent_id: intentId } : terms;
}
