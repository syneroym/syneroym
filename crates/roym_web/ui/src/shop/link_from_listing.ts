// "Link from my listing": adds a link to another person's offering to one of
// the owner's own offerings. The person chooses the listing and the relation,
// sees both before saving, and the node signs the new version.

import { codeOptions, errText, field, select, text } from "../dom";
import { t } from "../i18n/i18n";
import { buildSetListingParams } from "../listings/editor";
import { listingErrorText } from "../listings/editor_parts";
import { LINK_RELATIONS, RELATION_LABELS, relationLabel } from "../listings/links_section";
import { loadSavedOffering } from "../listings/load";
import { formatLink, intentLink } from "../records/link";
import { call } from "../rpc";

/// The most links one offering may carry. The node refuses one more with
/// `links-too-many`; the panel checks first so a save changes nothing.
const MAX_LINKS = 16;

interface OwnListing {
  intent_id: string;
  title: string;
  status: string;
}

export interface LinkTarget {
  ownerDid: string;
  shopAddress: string;
  intentId: string;
  title: string;
}

/// Draws the panel that adds a link to `target`. A save reloads the chosen
/// offering, adds the link with the target's signed shop address as the hint,
/// and signs the new version.
export async function openLinkFromListing(
  host: HTMLElement,
  target: LinkTarget,
): Promise<void> {
  host.replaceChildren();
  const panel = document.createElement("div");
  panel.className = "shop-link-panel";
  host.appendChild(panel);

  let listings: OwnListing[];
  try {
    const answer = await call<{ intents: OwnListing[] }>("intent.list", { limit: 500 });
    listings = answer.intents.filter(
      (listing) => listing.status === "draft" || listing.status === "active",
    );
  } catch (err) {
    panel.appendChild(text("p", t("shop-link-load-failed", { detail: errText(err) })));
    return;
  }
  if (listings.length === 0) {
    panel.appendChild(text("p", t("shop-link-none"), "shop-link-none"));
    return;
  }

  panel.appendChild(text("h4", t("shop-link-panel-heading"), "shop-link-panel-heading"));
  const chosen = select(
    listings.map((listing): [string, string] => [
      listing.intent_id,
      listing.title || listing.intent_id,
    ]),
  );
  chosen.className = "shop-link-own";
  const relation = select(
    codeOptions(RELATION_LABELS, [...LINK_RELATIONS]),
    "related",
  );
  relation.className = "shop-link-relation";
  const summary = text("p", "", "shop-link-summary");
  const updateSummary = () => {
    summary.textContent = t("shop-link-summary", {
      relation: relationLabel(relation.value),
      title: target.title,
    });
  };
  chosen.onchange = updateSummary;
  relation.onchange = updateSummary;

  const save = text("button", t("shop-link-save"), "button shop-link-save") as HTMLButtonElement;
  const result = text("p", "", "shop-link-result");
  save.onclick = async () => {
    save.disabled = true;
    result.textContent = "";
    try {
      const form = await loadSavedOffering(chosen.value);
      const links = form.links ?? [];
      if (links.length >= MAX_LINKS) {
        result.textContent = t("shop-link-too-many");
        return;
      }
      links.push({
        relation: relation.value,
        link: formatLink(intentLink(target.ownerDid, target.intentId)),
        shop_address: target.shopAddress,
      });
      form.links = links;
      await call("intent.set", buildSetListingParams(form));
      result.textContent = t("shop-link-saved");
      await showRepublishNotice(result, chosen.value);
    } catch (err) {
      result.textContent = t("common-save-failed", { detail: listingErrorText(err) });
    } finally {
      save.disabled = false;
    }
  };

  panel.append(
    field(t("shop-link-own"), chosen),
    field(t("shop-link-relation"), relation),
    summary,
    save,
    result,
  );
  updateSummary();
}

/// A published offering keeps the older version at a directory until the
/// owner publishes the new one.
async function showRepublishNotice(result: HTMLElement, intentId: string): Promise<void> {
  try {
    const answer = await call<{ publications: Array<{ intent_id: string }> }>(
      "directory.publications",
    );
    if (answer.publications.some((publication) => publication.intent_id === intentId)) {
      result.textContent = `${result.textContent} ${t("shop-link-republish")}`;
    }
  } catch {
    // No local directory, or an older node: the save still succeeded.
  }
}

export { MAX_LINKS };
