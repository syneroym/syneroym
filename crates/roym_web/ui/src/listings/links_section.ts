/// The listing editor's "Related listings" part: one row per link to
/// another offering, with a relation code and a choice of the owner's own
/// offerings.

import { codeOptions, select, text } from "../dom";
import { codeWord, messageId, t } from "../i18n/i18n";
import { formatLink, intentLink, parseLink } from "../records/link";

/// The four relation codes a link may carry. The node checks this list when
/// it saves; every verifier checks only the shape.
export const LINK_RELATIONS = ["related", "accessory", "alternative", "part-of"] as const;
export type LinkRelation = (typeof LINK_RELATIONS)[number];

const RELATION_LABELS = new Map<string, string>([
  ["related", messageId("listing-link-relation-related")],
  ["accessory", messageId("listing-link-relation-accessory")],
  ["alternative", messageId("listing-link-relation-alternative")],
  ["part-of", messageId("listing-link-relation-part-of")],
]);

export { RELATION_LABELS };

/// The reader's word for one relation code.
export function relationLabel(relation: string): string {
  return codeWord(RELATION_LABELS, relation);
}

/// One of the owner's listings that a link may name.
export interface ListingOption {
  intent_id: string;
  slug: string;
  title: string;
}

/// One link as `intent.set` takes it.
export interface LinkRow {
  relation: string;
  link: string;
  /// The target owner's shop, when the target is another person's record.
  shop_address?: string;
}

export interface LinksSection {
  element: HTMLElement;
  /// The links the form saves. A row with no target is left out.
  read(): LinkRow[];
  /// Fills the rows from a saved offering.
  set(links: readonly LinkRow[]): void;
}

interface Row {
  element: HTMLElement;
  relation: HTMLSelectElement;
  target?: HTMLSelectElement;
  fixed?: LinkRow;
}

/// `listings` answers the owner's own active offerings; `editingSlug` answers
/// the slug the form edits, which cannot link to itself.
export function linksSection(
  ownerDid: string,
  listings: () => ListingOption[],
  editingSlug?: () => string,
): LinksSection {
  const element = document.createElement("div");
  element.className = "listing-links";
  element.appendChild(text("h4", t("listing-links-heading")));

  const list = document.createElement("div");
  list.className = "listing-link-list";
  const addButton = text(
    "button",
    t("listing-link-add"),
    "button listing-link-add-btn",
  ) as HTMLButtonElement;
  addButton.type = "button";

  const rows: Row[] = [];

  function candidates(): ListingOption[] {
    const slug = editingSlug?.().trim() ?? "";
    if (slug === "") return listings();
    return listings().filter((listing) => listing.slug !== slug);
  }

  function removeRow(row: Row) {
    const at = rows.indexOf(row);
    if (at !== -1) {
      rows.splice(at, 1);
      row.element.remove();
    }
  }

  function buildRow(): Row {
    const rowElement = document.createElement("div");
    rowElement.className = "listing-link-row";

    const relation = select(codeOptions(RELATION_LABELS, [...LINK_RELATIONS]), "related");
    relation.className = "listing-link-relation";

    const target = select(
      candidates().map((listing): [string, string] => [
        listing.intent_id,
        listing.title || listing.intent_id,
      ]),
    );
    target.className = "listing-link-target";
    target.setAttribute("aria-label", t("listing-link-target"));

    const remove = text(
      "button",
      t("listing-link-remove"),
      "button listing-link-remove-btn",
    ) as HTMLButtonElement;
    remove.type = "button";

    const row: Row = { element: rowElement, relation, target };
    remove.onclick = () => removeRow(row);

    rowElement.append(relation, target, remove);
    return row;
  }

  /// A link the editor cannot offer as a choice: a link to another person's
  /// offering, or to one of the owner's own that the list no longer holds.
  function buildFixedRow(link: LinkRow): Row {
    const rowElement = document.createElement("div");
    rowElement.className = "listing-link-row listing-link-fixed";
    const relation = select(codeOptions(RELATION_LABELS, [...LINK_RELATIONS]), link.relation);
    relation.className = "listing-link-relation";
    const parsed = parseLink(link.link);
    const label = "error" in parsed ? link.link : parsed.id;
    const shown = text("span", `${relationLabel(link.relation)} — ${label}`, "listing-link-fixed-text");
    const remove = text(
      "button",
      t("listing-link-remove"),
      "button listing-link-remove-btn",
    ) as HTMLButtonElement;
    remove.type = "button";
    const row: Row = { element: rowElement, relation, fixed: link };
    remove.onclick = () => removeRow(row);
    relation.onchange = () => {
      link.relation = relation.value;
      shown.textContent = `${relationLabel(relation.value)} — ${label}`;
    };
    rowElement.append(relation, shown, remove);
    return row;
  }

  addButton.onclick = () => {
    if (candidates().length === 0) return;
    const row = buildRow();
    rows.push(row);
    list.appendChild(row.element);
  };

  element.append(list, addButton);

  return {
    element,
    read: () =>
      rows
        .map((row): LinkRow | undefined => {
          if (row.fixed) return { ...row.fixed, relation: row.relation.value };
          if (!row.target || row.target.value === "") return undefined;
          return {
            relation: row.relation.value,
            link: formatLink(intentLink(ownerDid, row.target.value)),
          };
        })
        .filter((row): row is LinkRow => row !== undefined),
    set(links: readonly LinkRow[]): void {
      rows.splice(0).forEach((row) => row.element.remove());
      const own = new Set(candidates().map((listing) => listing.intent_id));
      for (const link of links) {
        const parsed = parseLink(link.link);
        const isOwn =
          link.shop_address === undefined && "id" in parsed && own.has(parsed.id);
        if (isOwn && "id" in parsed) {
          const row = buildRow();
          row.relation.value = link.relation;
          row.target!.value = parsed.id;
          rows.push(row);
          list.appendChild(row.element);
        } else {
          const row = buildFixedRow(link);
          rows.push(row);
          list.appendChild(row.element);
        }
      }
    },
  };
}
