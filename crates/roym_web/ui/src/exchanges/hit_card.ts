import { runEnvelope, type FriendRef, type MergedHit } from "./search";
import { errText, text } from "../dom";
import { codeWord, messageId, t } from "../i18n/i18n";
import {
  checkedWords,
  labelWords,
  membershipWords,
  type CheckStatusReply,
  type MembershipLabel,
} from "./membership";
import { formatAge } from "../i18n/format";
import { langAttr } from "../i18n/text_lang";
import { recordText, textFields, type TextVersion } from "../records/record_text";
import { recordForwardAction } from "../chat/record_forward";
import { call } from "../rpc";
import { cachedImage, rememberImage } from "../images/cache";
import { MAX_THUMB_BYTES, readImage, shopPart } from "../images/read";
import { categoryLabel, unitLabel } from "../taxonomy/taxonomy";
import { askOwner } from "../screens/ask";
import { renderAsListedTap } from "../screens/as_listed_tap";
import { openTab } from "../navigation";
import { formatMinor } from "../money";
import { modelWords } from "../shop/price";
import { shortAddress } from "../groups/words";

/// The word for a revocation status. A status this table does not know is
/// shown as it came.
const REVOCATION_LABELS = new Map<string, string>([
  ["good", messageId("exchanges-revocation-good")],
  ["unknown", messageId("exchanges-revocation-unknown")],
]);

/// Each exchange's label as the person chose it, so a membership line
/// names the exchange the way the person knows it.
export const sourceLabels = new Map<string, string>();

/// The labels each answering exchange gave for its friend exchanges, kept per
/// answering exchange so one exchange cannot rename another's friend.
const friendLabels = new Map<string, Map<string, string>>();

export function rememberFriends(outcomes: Array<{ source: string; friends?: FriendRef[] }>): void {
  for (const outcome of outcomes) {
    for (const friend of outcome.friends ?? []) {
      if (!friend.label) continue;
      let labels = friendLabels.get(outcome.source);
      if (labels === undefined) {
        labels = new Map<string, string>();
        friendLabels.set(outcome.source, labels);
      }
      labels.set(friend.address, friend.label);
    }
  }
}

/// The person's own label for an exchange, else the label its answering
/// exchange gave together with a short address, else the short address.
export function exchangeName(address: string, via?: string | null): string {
  const own = sourceLabels.get(address);
  if (own) return own;
  const label = via ? friendLabels.get(via)?.get(address) : undefined;
  if (label) return `${label} (${shortAddress(address)})`;
  return shortAddress(address);
}

function issuerDidOf(label: MembershipLabel | null | undefined): string | undefined {
  if (!label) return undefined;
  return label.kind === "verdict" ? label.issuer_did : undefined;
}

/// One line per source: this node's membership label for the listing owner
/// from that exchange's pairs, and a button that asks the trusted authority
/// again. The re-check judges the listing owner's membership alone, so its
/// answer goes on a separate line and never replaces the listing's own label.
export function membershipLine(source: MergedHit["sources"][number], hit: MergedHit): HTMLElement {
  const label = exchangeName(source.source, source.via);
  const line = document.createElement("div");
  line.className = "evidence-membership-row";
  const words = text("div", labelWords(source.membership, label), "evidence-membership");
  words.title = source.via ? `${source.source} ${source.via}` : source.source;
  const fresh = text("div", "", "evidence-membership-fresh");
  const status = text("div", "", "membership-check-status");
  const issuerDid = issuerDidOf(source.membership);
  if (issuerDid) {
    const again = text("button", t("exchanges-check-again"), "button check-membership") as HTMLButtonElement;
    again.onclick = async () => {
      again.disabled = true;
      status.textContent = "";
      try {
        const res = await call<CheckStatusReply>("exchange.check-status", {
          issuer_did: issuerDid,
          member_did: hit.issuer,
        });
        fresh.textContent = t("exchanges-membership-alone", {
          words: membershipWords(res.verdict, label),
        });
        status.textContent = checkOutcomeWords(res);
      } catch (err) {
        status.textContent = t("exchanges-check-failed", { detail: errText(err) });
      }
      again.disabled = false;
    };
    line.append(words, again, fresh, status);
  } else {
    line.append(words);
  }
  return line;
}

function checkOutcomeWords(res: CheckStatusReply): string {
  if (res.refreshed) return t("exchanges-checked-now");
  return t("exchanges-unreachable", { checked: checkedWords(res.as_of_secs ?? 0) });
}

/// "₹1,200 per piece", "Price: ₹1,200", or the model's word for a price with
/// no fixed amount.
function hitPriceLine(hit: MergedHit): HTMLElement | null {
  const price = hit.price;
  if (!price) return null;
  if (price.model === "fixed" && price.amount_minor !== undefined) {
    const amount = formatMinor(price.amount_minor, price.currency);
    return text(
      "div",
      hit.unit
        ? t("exchanges-hit-price-unit", { amount, unit: unitLabel(hit.unit) })
        : t("exchanges-hit-price", { amount }),
      "hit-price",
    );
  }
  return text(
    "div",
    t("exchanges-hit-price-model", { model: modelWords(price.model) }),
    "hit-price",
  );
}

/// "Open shop" and "Open" for a verified hit whose signed offering names a
/// shop. Both act only on the person's tap.
function shopButtons(hit: MergedHit): HTMLElement[] {
  if (!hit.verified || !hit.shop_address) return [];
  const openShop = text(
    "button",
    t("exchanges-open-shop-button"),
    "button hit-open-shop",
  ) as HTMLButtonElement;
  openShop.onclick = () => {
    void openTab("shop", {
      ownerDid: hit.issuer,
      shopAddress: hit.shop_address!,
    });
  };
  const open = text("button", t("exchanges-open-button"), "button hit-open") as HTMLButtonElement;
  open.onclick = () => {
    void openTab("shop", {
      ownerDid: hit.issuer,
      shopAddress: hit.shop_address!,
      intentId: hit.intent_id,
    });
  };
  return [openShop, open];
}

export function renderHitCard(hit: MergedHit, runId: string): HTMLElement {
  const card = document.createElement("div");
  card.className = "search-hit";
  card.dataset.verified = String(hit.verified);
  card.dataset.listingId = hit.intent_id;

  interface HitTextFields {
    title: string;
    summary: string;
  }
  const versions: TextVersion<HitTextFields>[] = [
    {
      lang: hit.lang,
      fields: {
        title: hit.title,
        summary: hit.summary,
      },
      byAuthor: false,
    },
    ...(hit.translations || []).map((tr) => ({
      lang: tr.lang,
      fields: {
        title: tr.title,
        summary: tr.summary ?? "",
      },
      byAuthor: true,
    })),
  ];
  recordText(card, versions, (v) => {
    let titleEl: HTMLElement;
    if (v.fields.title) {
      titleEl = text("div", v.fields.title, "hit-title");
      titleEl.setAttribute("lang", langAttr(v.lang));
    } else {
      titleEl = text("div", t("exchanges-untitled"), "hit-title");
    }

    const summaryEl = text("div", v.fields.summary, "hit-summary");
    summaryEl.setAttribute("lang", langAttr(v.lang));

    return [titleEl, summaryEl];
  }, textFields<HitTextFields>(["title", "summary"]), `hit:${hit.intent_id}`);
  if (hit.categories.length) {
    const labels = hit.categories.map((c) => categoryLabel(c)).join(", ");
    card.appendChild(
      text("div", t("exchanges-hit-categories", { categories: labels }), "hit-categories"),
    );
  }
  if (hit.area_match?.kind === "remote") card.appendChild(text("div", t("exchanges-hit-remote"), "hit-remote"));
  const price = hitPriceLine(hit);
  if (price) card.appendChild(price);
  card.appendChild(text("div", t("exchanges-hit-offered-by", { issuer: hit.issuer }), "hit-issuer"));
  card.appendChild(text("div", t("exchanges-signed-age", { age: formatAge(hit.age_secs) }), "hit-age"));

  const evidence = document.createElement("div");
  evidence.className = "hit-evidence";
  // Never the word "verified" without a qualifier, and every missing
  // piece of evidence is spelled "unknown" / "not checked", never left
  // absent for the reader to assume the best.
  evidence.appendChild(
    text(
      "div",
      hit.verified
        ? t("exchanges-signature-ok")
        : t("exchanges-signature-bad"),
      "evidence-signature",
    ),
  );
  evidence.appendChild(
    text(
      "div",
      t("exchanges-revocation", {
        status: codeWord(REVOCATION_LABELS, hit.revocation_status),
      }),
      "evidence-revocation",
    ),
  );
  for (const source of hit.sources) evidence.appendChild(membershipLine(source, hit));
  card.appendChild(evidence);
  for (const source of hit.sources) {
    if (!source.via) continue;
    const words = t("exchanges-found-through", {
      friend: exchangeName(source.source, source.via),
      asked: exchangeName(source.via),
    });
    const line = text("div", words, "hit-through-friend");
    line.title = `${source.source} ${source.via}`;
    card.appendChild(line);
  }

  const from = hit.sources.map((s) => s.source).join(", ");
  card.appendChild(text("div", t("exchanges-seen-at", { from }), "hit-sources"));
  if (hit.versions_differ) {
    card.appendChild(
      text("div", t("exchanges-versions-differ"), "hit-versions-differ"),
    );
  }

  // A hit's photo is another person's picture on a node that its signer
  // chose, so no call is made until the reader asks for it.
  if (hit.verified && hit.shop_address && hit.thumb_hash) {
    card.appendChild(photoAction(hit.shop_address, hit.thumb_hash, hit.title));
  }

  if (hit.verified) {
    const engage = text("button", t("exchanges-engage-button"), "button hit-engage") as HTMLButtonElement;
    const engageOut = text("div", "", "hit-engage-out");
    engage.onclick = async () => {
      engageOut.textContent = "";
      engage.disabled = true;
      try {
        const envelope = await runEnvelope(runId, hit.record_id);
        if (!envelope) {
          engageOut.textContent = t("exchanges-engage-gone");
          return;
        }
        await askOwner({
          conversationAddress: hit.conversation_address,
          listingId: hit.intent_id,
          categories: hit.categories,
          title: hit.title,
          foundAt: hit.sources[0]?.source,
        });
      } catch (err) {
        engageOut.textContent = t("exchanges-engage-failed", { detail: errText(err) });
      } finally {
        engage.disabled = false;
      }
    };
    card.append(engage, engageOut);
    card.append(...shopButtons(hit));
    card.appendChild(
      recordForwardAction({
        type: "intent",
        loadEnvelope: () => runEnvelope(runId, hit.record_id),
      }),
    );
    if (hit.can_agree_as_listed) {
      const agree = text("button", t("exchanges-agree-as-listed-button"), "button hit-agree-as-listed") as HTMLButtonElement;
      const tapHost = document.createElement("div");
      tapHost.className = "hit-as-listed";
      agree.onclick = () => {
        agree.disabled = true;
        renderAsListedTap(
          tapHost,
          {
            loadEnvelope: () => runEnvelope(runId, hit.record_id),
            conversationAddress: hit.conversation_address,
            foundAt: hit.sources[0]?.source,
          },
          async (conversationId) => {
            await openTab("messages", { conversationId });
          },
        );
      };
      card.append(agree, tapHost);
    }
  }

  return card;
}

/// The "Show photo" button and the picture it loads: the first image of a
/// hit, read from the node its signed `shop_address` names and shown only
/// when the joined bytes match the signed thumbnail hash.
function photoAction(shopAddress: string, thumbHash: string, title: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "hit-photo";
  const button = text("button", t("exchanges-hit-show-photo"), "button hit-show-photo") as HTMLButtonElement;
  const out = document.createElement("div");
  out.className = "hit-photo-out";
  button.onclick = async () => {
    const cached = cachedImage(thumbHash);
    if (cached) {
      showPhoto(out, cached, title);
      return;
    }
    button.disabled = true;
    try {
      const url = await readImage(shopPart(shopAddress, thumbHash), {
        hash: thumbHash,
        expectedBytes: MAX_THUMB_BYTES,
        mediaType: "image/jpeg",
        exactBytes: false,
      });
      if (!url) {
        out.replaceChildren(text("p", t("exchanges-hit-photo-unavailable"), "hit-photo-unavailable"));
        return;
      }
      rememberImage(thumbHash, url);
      showPhoto(out, url, title);
    } finally {
      button.disabled = false;
    }
  };
  wrap.append(button, out);
  return wrap;
}

function showPhoto(host: HTMLElement, url: string, title: string) {
  const img = document.createElement("img");
  img.className = "hit-photo-img";
  img.src = url;
  img.alt = title;
  host.replaceChildren(img);
}
