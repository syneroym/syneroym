// The "Agree as listed" panel.
//
// A person sees every term before they tap: the price, who is paid, the
// cancellation, refund and dispute texts, the payment timing, how long the
// owner's quote stays valid, and how long their own consent holds. With
// variants, the person chooses one first, and the chosen label is part of
// what they agree to. The panel never sends a tap when a term is missing; it
// says why instead.

import { text } from "../dom";
import { manifestFor } from "../extensions/registry";
import { currentLanguage, t } from "../i18n/i18n";
import { sameLanguage } from "../i18n/text_lang";
import { formatMinor } from "../money";
import { homeNoticeSlot } from "../reputation/home_notice_slot";
import { viewSlot } from "../reputation/view_slot";
import { call, RpcError, refusalCode } from "../rpc";
import { targetFor, translateTexts } from "../translation/translation";
import {
  type ListingDealTerms,
  type ListingPayload,
  type ListingVariant,
  type ShownLine,
  shownLine,
  shownTitle,
  tapTerms,
} from "./tap_terms";

interface VerifyAnswer {
  verified: boolean;
  payload?: ListingPayload;
  reason?: string;
  issuer?: string;
}

interface DealTexts {
  cancellation: string;
  refund: string;
  dispute: string;
}

/// Where the panel gets its signed offering and whom it talks to.
export interface AsListedSource {
  loadEnvelope: () => Promise<string | null>;
  conversationAddress: string;
  foundAt?: string;
}

/// The three deal texts in the language the reader will see, or the original
/// when no author translation exists.
function authoredTexts(terms: ListingDealTerms, lang: string): DealTexts | null {
  const fields = [terms.cancellation_terms, terms.refund_terms, terms.dispute_path];
  const shown = fields.map((field) => shownLine(field, lang));
  if (shown.some((line) => line === null || !line.authored)) return null;
  return {
    cancellation: shown[0]!.text,
    refund: shown[1]!.text,
    dispute: shown[2]!.text,
  };
}

function originals(terms: ListingDealTerms): DealTexts {
  return {
    cancellation: terms.cancellation_terms.text,
    refund: terms.refund_terms.text,
    dispute: terms.dispute_path.text,
  };
}

/// One radio group per panel, so two panels on one screen never share a
/// group.
let nextVariantGroup = 0;

/// One radio for each variant, with its label in the reader's language when
/// the author translated it, else the original.
function variantChoices(
  host: HTMLElement,
  variants: ListingVariant[],
  readerLang: string,
  currency: string,
  onChoose: (variant: ListingVariant) => void,
): HTMLInputElement[] {
  host.appendChild(text("p", t("as-listed-variant-heading"), "as-listed-variant-heading"));
  const groupName = `as-listed-variant-${nextVariantGroup++}`;
  const boxes: HTMLInputElement[] = [];
  variants.forEach((variant) => {
    const row = document.createElement("label");
    row.className = "as-listed-variant";
    const input = document.createElement("input");
    input.type = "radio";
    input.name = groupName;
    input.value = variant.variant_id;
    input.onchange = () => onChoose(variant);
    const label = shownLine(variant.label, readerLang);
    const line = text(
      "span",
      `${label?.text ?? variant.variant_id} — ${formatMinor(variant.amount_minor, currency)}`,
      "as-listed-variant-label",
    );
    if (label) line.setAttribute("lang", label.lang);
    row.append(input, line);
    host.appendChild(row);
    boxes.push(input);
  });
  return boxes;
}

/// The two signed lines the chosen kind adds to the scope. Each is in the
/// reader's language only when the author translated it; otherwise it is the
/// original, and a note says the original binds.
function scopeLines(
  host: HTMLElement,
  payload: ListingPayload,
  variant: ListingVariant,
  readerLang: string,
): void {
  host.replaceChildren();
  const title = shownTitle(payload, readerLang);
  const label = shownLine(variant.label, readerLang) ?? {
    text: variant.variant_id,
    authored: false,
    lang: payload.lang,
  };
  const lines: Array<[string, ShownLine]> = [
    [t("as-listed-scope-offering", { title: title.text }), title],
    [t("as-listed-scope-variant", { label: label.text }), label],
  ];
  let noteNeeded = false;
  for (const [copy, line] of lines) {
    const p = text("p", copy, "as-listed-scope-line");
    p.setAttribute("lang", line.lang);
    host.appendChild(p);
    if (!line.authored && !sameLanguage(line.lang, readerLang)) noteNeeded = true;
  }
  if (noteNeeded) {
    host.appendChild(text("p", t("as-listed-scope-original-note"), "as-listed-scope-note"));
  }
}

/// Renders the panel under a verified offering. `openThread` shows the
/// conversation after the tap is sent.
export function renderAsListedTap(
  host: HTMLElement,
  source: AsListedSource,
  openThread: (conversationId: string) => Promise<void>,
): void {
  const panel = document.createElement("div");
  panel.className = "as-listed-tap";
  panel.appendChild(text("p", t("as-listed-loading"), "as-listed-loading"));
  host.appendChild(panel);

  void (async () => {
    let envelope: string | null;
    try {
      envelope = await source.loadEnvelope();
    } catch {
      panel.textContent = t("exchanges-engage-failed", { detail: "" });
      return;
    }
    if (!envelope) {
      panel.textContent = t("exchanges-engage-gone");
      return;
    }
    let verdict: VerifyAnswer;
    try {
      verdict = await call("intent.verify", { envelope });
    } catch {
      panel.textContent = t("as-listed-bad-offering");
      return;
    }
    const payload = verdict.payload;
    if (!verdict.verified || !payload) {
      panel.textContent = t("as-listed-bad-offering");
      return;
    }
    const extension = payload.extension ?? undefined;
    if (extension && manifestFor(extension)?.hooks?.includes("reserve")) {
      panel.textContent = t("as-listed-slot-offering");
      return;
    }
    const ready = tapTerms(payload);
    if (ready === null) {
      panel.textContent = t("as-listed-tap-not-complete");
      return;
    }

    const readerLang = currentLanguage();
    const originalLang = payload.lang;
    let shownLang = originalLang;
    let viaMt = false;
    let shown = authoredTexts(ready.terms, readerLang);
    if (shown !== null) {
      shownLang = readerLang;
    } else if (sameLanguage(originalLang, readerLang)) {
      shown = originals(ready.terms);
    } else {
      const target = targetFor([
        originalLang,
        ...(payload.translations ?? []).map((tr) => tr.lang),
      ]);
      const original = originals(ready.terms);
      const texts = [original.cancellation, original.refund, original.dispute];
      if (target !== null) {
        try {
          const out = await translateTexts(texts, originalLang, target);
          shown = { cancellation: out.texts[0], refund: out.texts[1], dispute: out.texts[2] };
          shownLang = target;
          viaMt = true;
        } catch {
          shown = null;
        }
      }
      shown ??= original;
    }
    const holdSecs = payload.acceptance === "instant" ? 3_600 : 48 * 3_600;
    const validHours = String(Math.round(ready.terms.quote_valid_secs / 3600));
    const tapHours = String(Math.round(holdSecs / 3600));
    const variants = payload.variants ?? [];
    let chosen: ListingVariant | null = null;
    let mtConfirmed = false;

    const priceLine = text(
      "p",
      t("as-listed-price", {
        amount: formatMinor(ready.price.amount_minor, ready.price.currency),
      }),
      "as-listed-price",
    );
    const sendBtn = text(
      "button",
      t("as-listed-send-button"),
      "button as-listed-send",
    ) as HTMLButtonElement;
    const err = text("p", "", "as-listed-send-error");
    const updateSend = () => {
      sendBtn.disabled =
        (viaMt && !mtConfirmed) || (variants.length > 0 && chosen === null);
    };
    updateSend();

    panel.textContent = "";
    if (viaMt) {
      const mtBox = document.createElement("div");
      mtBox.className = "as-listed-mt-box";
      mtBox.appendChild(text("p", t("as-listed-mt-warning"), "as-listed-mt-warning"));
      const confirm = text(
        "button",
        t("messages-accept-mt-confirm"),
        "button as-listed-mt-confirm",
      ) as HTMLButtonElement;
      confirm.onclick = () => {
        mtConfirmed = true;
        updateSend();
        mtBox.remove();
      };
      mtBox.appendChild(confirm);
      panel.appendChild(mtBox);
    }
    panel.appendChild(priceLine);
    panel.appendChild(
      text("p", t("as-listed-will-be-paid-to", { payee: ready.payee }), "as-listed-payee"),
    );
    panel.appendChild(
      text(
        "p",
        t("as-listed-cancellation", { text: shown.cancellation }),
        "as-listed-cancellation",
      ),
    );
    panel.appendChild(
      text("p", t("as-listed-refund", { text: shown.refund }), "as-listed-refund"),
    );
    panel.appendChild(
      text("p", t("as-listed-dispute", { text: shown.dispute }), "as-listed-dispute"),
    );
    if (ready.terms.payment_timing) {
      const timing =
        ready.terms.payment_timing === "before-work"
          ? t("listing-payment-timing-before")
          : t("listing-payment-timing-after");
      panel.appendChild(
        text("p", t("as-listed-payment-timing", { timing }), "as-listed-timing"),
      );
    }
    panel.appendChild(
      text("p", t("as-listed-quote-valid", { hours: validHours }), "as-listed-quote-valid"),
    );
    panel.appendChild(
      text("p", t("as-listed-tap-holds", { hours: tapHours }), "as-listed-tap-holds"),
    );

    const scope = document.createElement("div");
    scope.className = "as-listed-scope";
    if (variants.length > 0) {
      variantChoices(panel, variants, readerLang, ready.price.currency, (variant) => {
        chosen = variant;
        priceLine.textContent = t("as-listed-price", {
          amount: formatMinor(variant.amount_minor, ready.price.currency),
        });
        updateSend();
        scopeLines(scope, payload, variant, readerLang);
      });
      panel.appendChild(scope);
    }

    sendBtn.onclick = async () => {
      if (variants.length > 0 && chosen === null) return;
      sendBtn.disabled = true;
      err.textContent = "";
      const asListed: Record<string, unknown> = {
        envelope,
        valid_for_secs: holdSecs,
        viewed_lang: shownLang,
        viewed_via_mt: viaMt,
      };
      if (chosen !== null) asListed["variant"] = chosen.variant_id;
      try {
        const conv = await call<{ conversation_id: string }>("conversation.open", {
          address: source.conversationAddress,
        });
        await call("enquiry.set", {
          conversation: conv.conversation_id,
          as_listed: asListed,
          ...(source.foundAt ? { found_at: source.foundAt } : {}),
          data_use_notice: t("request-data-use-notice"),
        });
        err.textContent = t("as-listed-sent-waiting");
        await openThread(conv.conversation_id);
      } catch (e) {
        sendBtn.disabled = false;
        const reason =
          e instanceof RpcError && typeof e.data === "object" && e.data !== null
            ? String((e.data as { reason?: unknown }).reason ?? "")
            : "";
        const code = e instanceof RpcError ? refusalCode(e) : undefined;
        err.textContent =
          reason === "no-currency-accepted" || code === "no-currency-accepted"
            ? t("as-listed-tap-not-complete")
            : t("as-listed-send-failed", { detail: String(e) });
      }
    };
    // The tap is the person's consent, so the notice stands before it. The
    // deal will name the exchange where the offering was found, or none.
    panel.append(
      homeNoticeSlot({
        homeExchange: source.foundAt,
        foundAt: source.foundAt,
        otherDid: verdict.issuer ?? "",
      }),
      viewSlot({
        subject: verdict.issuer ?? "",
        place: `as-listed:${payload.intent_id}`,
        foundAt: source.foundAt,
      }),
      sendBtn,
      err,
    );
  })();
}
