// Builds the query `exchange.find` sends from the Exchanges search controls.

export type FindSort = "for-you" | "relevance" | "newest";

export interface FindQueryInput {
  kind: "offer" | "want";
  text?: string;
  categories?: readonly string[];
  sort: FindSort;
}

export function wireSort(sort: FindSort): "relevance" | "newest" {
  return sort === "newest" ? "newest" : "relevance";
}

export function buildFindQuery(input: FindQueryInput): Record<string, unknown> {
  const query: Record<string, unknown> = {
    kind: input.kind,
    sort: wireSort(input.sort),
  };
  const text = input.text?.trim();
  if (text) query.text = text;
  const categories = input.categories ?? [];
  if (categories.length > 0) query.category = categories[0];
  return query;
}
