import {
  buildSetListingParams,
  type ListingForm,
  type OpenTo,
  type ServiceLocationKind,
} from "../listings/editor";
import { availabilityEditor } from "../listings/availability_editor";
import {
  OPEN_TO_KINDS,
  openToLabel,
  serviceLocationEditorLabel,
  SERVICE_LOCATION_KINDS,
} from "../listings/labels";
import { publishRefusalWords } from "../directory/membership";
import { asListedSection } from "../listings/as_listed_section";
import { attributesSection } from "../listings/attributes_section";
import { type AttributeValue } from "../listings/attribute_controls";
import { type VariantFormRow } from "../listings/variants";
import { variantsSection } from "../listings/variants_section";
import { acceptsSection } from "../listings/accepts_section";
import { imagesSection } from "../listings/images_section";
import { activeNote, shopAddressField } from "../listings/shop_fields";
import { buildVerifyBox } from "../listings/verify_box";
import { cachedImage, rememberImage } from "../images/cache";
import { localPart, MAX_THUMB_BYTES, readImage } from "../images/read";
import { checkbox, codeOptions, errText, field, input, refiller, select, text } from "../dom";
import { codeWord, currentLanguage, messageId, t } from "../i18n/i18n";
import { currencyMinorExponent, minorToDecimal, toMinorUnits } from "../money";
import { RECORD_LANGUAGES, textLangSelect } from "../i18n/text_lang";
import { call, RpcError, refusalCode } from "../rpc";
import { categoryPicker } from "../taxonomy/category_picker";
import { unitLabel, UNITS } from "../taxonomy/taxonomy";

interface ListingListRow {
  intent_id: string;
  slug: string;
  title: string;
  status: string;
  record_id: string;
  updated_at_secs: number;
  version_count: number;
  /// The first image's thumbnail, so the row can show the offering's picture.
  thumb_hash?: string;
}

/// Message id for each code shown as a word. A `Map`, so a code from
/// another node can never hit an inherited property; a code not in a table
/// is shown as it came.
const STATUS_LABELS = new Map<string, string>([
  ["active", messageId("listing-status-active")],
  ["draft", messageId("listing-status-draft")],
  ["withdrawn", messageId("listing-status-withdrawn")],
]);
const BOOKING_MODE_LABELS = new Map<string, string>([
  ["enquiry", messageId("listing-mode-enquiry")],
  ["slots", messageId("listing-mode-slots")],
  ["order", messageId("listing-mode-order")],
]);
const PRICING_MODEL_LABELS = new Map<string, string>([
  ["per-hour", messageId("listing-model-per-hour")],
  ["fixed", messageId("listing-model-fixed")],
  ["per-unit", messageId("listing-model-per-unit")],
  ["quote-only", messageId("listing-model-quote-only")],
]);
const CONDITION_LABELS = new Map<string, string>([
  ["new", messageId("listing-condition-new")],
  ["used", messageId("listing-condition-used")],
  ["refurbished", messageId("listing-condition-refurbished")],
]);
const DISCLOSURE_LABELS = new Map<string, string>([
  ["on-agreement", messageId("listing-disclosure-on-agreement")],
  ["public", messageId("listing-disclosure-public")],
]);

/// A refusal the listing form can explain in its own words. Every other
/// failure keeps the generic message and the service's detail.
function listingErrorText(err: unknown): string {
  if (err instanceof RpcError) {
    const code = refusalCode(err);
    if (code === "price-required") return t("listing-error-price-required");
    if (code === "accepts-duplicate-kind") return t("listing-error-accepts-duplicate-kind");
    if (code === "intent-too-large") {
      const data = (err.data ?? {}) as { bytes?: unknown; max?: unknown };
      return t("listing-error-intent-too-large", {
        bytes: String(data.bytes ?? ""),
        max: String(data.max ?? ""),
      });
    }
    if (code === "shop-address-required") return t("listing-shop-address-required");
    if (code === "storage-full") return t("listing-error-storage-full");
    if (code === "image-type") return t("listing-error-image-type");
    if (code === "image-too-large") return t("listing-error-image-too-large");
    if (code === "image-metadata") return t("listing-error-image-metadata");
    if (code === "image-unknown") return t("listing-error-image-unknown");
    if (code === "attribute-value") return t("listing-error-attribute-value");
    if (code === "variant-price") return t("listing-error-variant-price");
  }
  return errText(err);
}

/// A collapsed `<details>` block with an "included" checkbox in the summary.
/// `kind` keeps the CSS class; `label` is the text shown.
function block(kind: string, label: string): { details: HTMLDetailsElement; enabled: HTMLInputElement; body: HTMLElement } {
  const details = document.createElement("details");
  details.className = `listing-block block-${kind}`;
  const summary = document.createElement("summary");
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  enabled.className = "block-enabled";
  enabled.onclick = (e) => e.stopPropagation();
  // Ticking "include this block" reveals its fields; unticking collapses them.
  enabled.onchange = () => {
    details.open = enabled.checked;
  };
  summary.append(enabled, text("span", label));
  details.appendChild(summary);
  const body = document.createElement("div");
  body.className = "block-body";
  details.appendChild(body);
  return { details, enabled, body };
}

export async function renderListings(container: HTMLElement) {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "listings-screen";
  box.appendChild(text("h2", t("listing-screen-title")));

  const listHost = document.createElement("div");
  listHost.className = "listing-list";
  box.appendChild(listHost);

  const editor = buildEditor(() => reload());
  box.appendChild(editor.root);

  box.appendChild(buildVerifyBox());

  const reload = refiller(listHost, async (into) => {
    into.appendChild(text("h3", t("listing-your-heading")));
    let rows: ListingListRow[] = [];
    try {
      const res = await call<{ intents: ListingListRow[] }>("intent.list");
      rows = res.intents;
    } catch (err) {
      into.appendChild(text("p", t("listing-load-failed", { detail: errText(err) })));
      return;
    }
    if (rows.length === 0) {
      into.appendChild(text("p", t("listing-empty")));
    }
    for (const row of rows) {
      into.appendChild(listingRow(row, reload));
    }
  });

  await reload();
  container.appendChild(box);
}

function listingRow(row: ListingListRow, reload: () => Promise<void>): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "listing-row";
  wrap.dataset.status = row.status;

  if (row.thumb_hash) {
    const picture = document.createElement("span");
    picture.className = "listing-first-image";
    wrap.appendChild(picture);
    void fillListingImage(picture, row.thumb_hash);
  }
  wrap.appendChild(text("span", row.title || row.slug, "listing-title"));
  wrap.appendChild(text("span", row.slug, "listing-slug"));
  wrap.appendChild(
    text("span", codeWord(STATUS_LABELS, row.status), `listing-status status-${row.status}`),
  );
  wrap.appendChild(
    text("span", t("listing-version", { count: String(row.version_count) }), "listing-version"),
  );

  const historyBtn = text("button", t("listing-history-button"), "button listing-history-btn") as HTMLButtonElement;
  const historyHost = document.createElement("div");
  historyHost.className = "listing-history";
  const fillHistory = refiller(historyHost, async (into: DocumentFragment, show: boolean) => {
    if (!show) return;
    try {
      const res = await call<{ history: string[] }>("intent.history", {
        intent_id: row.intent_id,
      });
      res.history.forEach((envStr, i) => {
        const env = JSON.parse(envStr) as {
          record_id?: string;
          supersedes?: string | null;
          payload?: { title?: string };
        };
        const n = String(i + 1);
        const id = env.record_id ?? "";
        const line = env.supersedes
          ? t("listing-history-line", { n, id, previous: env.supersedes })
          : t("listing-history-first", { n, id });
        into.appendChild(text("div", line, "history-line"));
      });
    } catch (err) {
      into.appendChild(text("div", t("listing-history-failed", { detail: errText(err) })));
    }
  });
  // The button toggles. Two quick clicks are "open" then "close", and the
  // newest wins, so a load still in flight cannot reopen what was closed.
  let historyShown = false;
  historyBtn.onclick = () => {
    historyShown = !historyShown;
    void fillHistory(historyShown);
  };

  const withdrawBtn = text("button", t("listing-withdraw"), "button withdraw-listing") as HTMLButtonElement;
  withdrawBtn.disabled = row.status === "withdrawn";
  withdrawBtn.onclick = async () => {
    withdrawBtn.disabled = true;
    try {
      await call("intent.withdraw", { intent_id: row.intent_id });
      await reload();
    } catch (err) {
      withdrawBtn.disabled = false;
      wrap.appendChild(
        text("p", t("listing-withdraw-failed", { detail: errText(err) }), "row-error"),
      );
    }
  };

  wrap.append(historyBtn, withdrawBtn, historyHost);
  wrap.appendChild(asListedStatus(row.intent_id));
  wrap.appendChild(publishToDirectory(row.intent_id));
  wrap.appendChild(availabilityEditor(row.intent_id));
  return wrap;
}

/// Journey step S7: the listing owner chooses a directory and publishes this
/// listing to it. Publishing is always the listing owner's own action -- a
/// directory never pulls. A refusal (over the limit, or a draft) is shown
/// with its reason.

interface AsListedStatus {
  instant_cap: number;
  open_instant: string[];
  waiting: Array<{ enquiry_record_id: string; reason: string }>;
}

/// The offering's as-listed state: the limit line while a tap waits for a
/// place, and one action that cancels the unconfirmed instant agreements.
function asListedStatus(listingId: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "as-listed-status";
  void (async () => {
    let status: AsListedStatus;
    try {
      status = await call("deal.as-listed-status", { intent_id: listingId });
    } catch {
      // The transaction service is not reachable, or this build does not
      // know the method. Nothing to show.
      return;
    }
    if (status.waiting.some((w) => w.reason === "cap-reached")) {
      wrap.appendChild(
        text(
          "p",
          t("as-listed-cap-reached", { cap: String(status.instant_cap) }),
          "as-listed-limit-line",
        ),
      );
    }
    if (status.open_instant.length === 0) return;

    const cancelBtn = text("button", t("as-listed-cancel-open"), "button as-listed-cancel-open") as HTMLButtonElement;
    const result = text("p", "", "as-listed-cancel-result");
    cancelBtn.onclick = () => {
      const dialog = document.createElement("div");
      dialog.className = "as-listed-cancel-dialog";
      dialog.appendChild(text("p", t("as-listed-cancel-note"), "as-listed-cancel-note"));
      const list = document.createElement("ul");
      list.className = "as-listed-cancel-list";
      for (const agreement of status.open_instant) {
        list.appendChild(
          text("li", t("as-listed-cancel-item", { id: agreement }), "as-listed-cancel-item"),
        );
      }
      dialog.appendChild(list);
      const confirmBtn = text("button", t("as-listed-cancel-confirm"), "button as-listed-cancel-confirm") as HTMLButtonElement;
      const keepBtn = text("button", t("common-cancel"), "button as-listed-cancel-keep") as HTMLButtonElement;
      confirmBtn.onclick = async () => {
        confirmBtn.disabled = true;
        let cancelled = 0;
        for (const agreement of status.open_instant) {
          try {
            await call("agreement.cancel", { agreement, reason: "other" });
            cancelled += 1;
          } catch {
            // One that already moved is refused; the count says what worked.
          }
        }
        result.textContent = t("as-listed-cancelled", { count: String(cancelled) });
        dialog.remove();
      };
      keepBtn.onclick = () => dialog.remove();
      dialog.append(confirmBtn, keepBtn);
      wrap.append(dialog);
    };
    wrap.append(cancelBtn, result);
  })();
  return wrap;
}

function publishToDirectory(listingId: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "publish-to-directory";
  wrap.appendChild(text("h4", t("listing-publish-heading")));

  const didInput = input(t("listing-placeholder-directory-did"));
  didInput.className = "publish-directory-did";
  const btn = text("button", t("listing-publish-button"), "button publish-listing") as HTMLButtonElement;
  const status = text("p", "", "publish-status");

  btn.onclick = async () => {
    status.textContent = "";
    const source = didInput.value.trim();
    if (!source) return;
    btn.disabled = true;
    try {
      await call("directory.publish-to-source", { source, intent_id: listingId });
      status.textContent = t("listing-published");
    } catch (err) {
      status.textContent = t("listing-not-published", {
        reason: publishRefusalWords(err, errText(err)),
      });
    }
    btn.disabled = false;
  };

  wrap.append(didInput, btn, status);
  return wrap;
}

function buildEditor(onSaved: () => Promise<void>): { root: HTMLElement } {
  const root = document.createElement("div");
  root.className = "listing-editor";
  root.appendChild(text("h3", t("listing-editor-heading")));

  const slug = input(t("listing-placeholder-slug"));
  slug.className = "listing-slug-input";
  const title = input(t("listing-placeholder-title"));
  title.className = "listing-title-input";
  const langSelect = textLangSelect("listing-text-lang", currentLanguage());
  const summary = input(t("listing-placeholder-summary"));
  summary.className = "listing-summary-input";

  const translationsWrap = document.createElement("div");
  translationsWrap.className = "listing-translations";
  translationsWrap.appendChild(text("h4", t("listing-translations-heading")));

  const translationsList = document.createElement("div");
  translationsList.className = "listing-translations-list";

  const addTranslationBtn = text(
    "button",
    t("listing-translation-add"),
    "button listing-translation-add-btn",
  ) as HTMLButtonElement;
  addTranslationBtn.type = "button";

  interface TranslationRow {
    langSelect: HTMLSelectElement;
    titleInput: HTMLInputElement;
    summaryInput: HTMLInputElement;
    rowEl: HTMLElement;
  }
  const translationRows: TranslationRow[] = [];

  function updateAddButton() {
    addTranslationBtn.disabled = translationRows.length >= 4;
  }

  function addTranslationRow() {
    if (translationRows.length >= 4) return;
    const rowEl = document.createElement("div");
    rowEl.className = "listing-translation-row";

    const usedLangs = new Set([
      langSelect.value,
      ...translationRows.map((r) => r.langSelect.value),
    ]);
    const defaultTag = RECORD_LANGUAGES.find((tag) => !usedLangs.has(tag)) || "en";

    const rowLang = textLangSelect("listing-translation-lang", defaultTag);
    const rowTitle = input(t("listing-label-translation-title"));
    rowTitle.className = "listing-translation-title";
    const rowSummary = input(t("listing-label-translation-summary"));
    rowSummary.className = "listing-translation-summary";
    const rmBtn = text(
      "button",
      t("listing-translation-remove"),
      "button listing-translation-remove-btn",
    ) as HTMLButtonElement;
    rmBtn.type = "button";

    const rowObj: TranslationRow = {
      langSelect: rowLang,
      titleInput: rowTitle,
      summaryInput: rowSummary,
      rowEl,
    };
    translationRows.push(rowObj);

    rmBtn.onclick = () => {
      const idx = translationRows.indexOf(rowObj);
      if (idx !== -1) {
        translationRows.splice(idx, 1);
        rowEl.remove();
        updateAddButton();
      }
    };

    rowEl.append(
      field(t("listing-text-language"), rowLang),
      field(t("listing-label-translation-title"), rowTitle),
      field(t("listing-label-translation-summary"), rowSummary),
      rmBtn,
    );
    translationsList.appendChild(rowEl);
    updateAddButton();
  }

  addTranslationBtn.onclick = () => {
    addTranslationRow();
  };

  translationsWrap.append(translationsList, addTranslationBtn);

  const attributes = attributesSection();
  const variants = variantsSection(() => syncVariantPrice());
  const categories = categoryPicker({
    className: "listing-categories-input",
    max: 8,
    onChange: (codes) => {
      attributes.setCategories(codes);
      variants.setCategories(codes);
    },
  });
  const address = input(t("listing-placeholder-address"));
  address.className = "listing-address-input";
  const shop = shopAddressField();
  const images = imagesSection(() => langSelect.value);
  const status = select(codeOptions(STATUS_LABELS, ["active", "draft", "withdrawn"]), "active");
  status.classList.add("listing-status-select");
  const bookingMode = select(codeOptions(BOOKING_MODE_LABELS, ["enquiry", "slots", "order"]), "enquiry");
  bookingMode.classList.add("listing-mode-select");

  root.append(
    field(t("listing-label-title"), title),
    field(t("listing-label-slug"), slug),
    field(t("listing-text-language"), langSelect),
    field(t("listing-label-summary"), summary),
    translationsWrap,
    field(t("listing-label-categories"), categories.root),
    attributes.element,
    variants.element,
    field(t("listing-label-address"), address),
    shop.element,
    field(t("listing-label-status"), status),
    activeNote(),
    field(t("listing-label-mode"), bookingMode),
    images.element,
  );

  // --- booking ---
  const booking = block("booking", t("listing-block-booking"));
  const bookingLead = input(t("listing-placeholder-lead-time"), "0");
  const bookingCancel = input(t("listing-placeholder-cancellation-window"), "0");
  const bookingMax = input(t("listing-placeholder-max-per-booking"), "1");
  booking.body.append(
    field(t("listing-label-lead-time"), bookingLead),
    field(t("listing-label-cancellation-window"), bookingCancel),
    field(t("listing-label-max-per-booking"), bookingMax),
  );
  // Slots need booking terms, so picking them switches the block on and
  // keeps it on until another mode is picked.
  bookingMode.onchange = () => {
    const slots = bookingMode.value === "slots";
    if (slots) {
      booking.enabled.checked = true;
      booking.details.open = true;
    }
    booking.enabled.disabled = slots;
  };

  // --- price ---
  const price = block("price", t("listing-block-price"));
  const priceCurrency = input(t("listing-placeholder-currency"), "INR");
  priceCurrency.className = "price-currency-input";
  const priceModel = select(codeOptions(PRICING_MODEL_LABELS, ["per-hour", "fixed", "per-unit", "quote-only"]), "per-hour");
  priceModel.className = "price-model";
  const priceAmount = input(t("listing-placeholder-amount"));
  priceAmount.className = "price-amount-input";
  const priceFees = input(t("listing-placeholder-fees"));
  priceFees.className = "price-fees-input";
  const priceTax = checkbox(t("listing-label-tax-included"), false);
  priceTax.box.className = "price-tax-included";
  const priceFromLowest = text(
    "p",
    t("listing-price-from-lowest"),
    "listing-price-from-lowest",
  );
  priceFromLowest.hidden = true;
  price.body.append(
    field(t("listing-label-currency"), priceCurrency),
    field(t("listing-label-model"), priceModel),
    field(t("listing-label-amount"), priceAmount),
    priceFromLowest,
    field(t("listing-price-fees"), priceFees),
    priceTax.wrap,
  );

  /// While a kind exists, the price is the lowest kind's amount: the owner
  /// does not type it, and the amount input shows what the node will sign.
  function syncVariantPrice() {
    let rows: VariantFormRow[];
    try {
      rows = variants.read();
    } catch {
      // A number the owner is still typing keeps the price as it was.
      return;
    }
    if (rows.length === 0) {
      priceAmount.readOnly = false;
      priceFromLowest.hidden = true;
      return;
    }
    price.enabled.checked = true;
    price.details.open = true;
    priceAmount.readOnly = true;
    priceFromLowest.hidden = false;
    const currency = priceCurrency.value.trim().toUpperCase();
    const exponent = currencyMinorExponent(currency);
    if (exponent === undefined) return;
    let lowest: number | undefined;
    for (const row of rows) {
      const raw = row.amount.trim();
      if (!raw) continue;
      try {
        const minor = toMinorUnits(raw, exponent);
        if (minor !== undefined) {
          lowest = lowest === undefined ? minor : Math.min(lowest, minor);
        }
      } catch {
        // A half-typed amount shows no price until it is valid.
      }
    }
    if (lowest !== undefined) priceAmount.value = minorToDecimal(lowest, exponent);
  }
  priceCurrency.addEventListener("change", syncVariantPrice);

  // --- accepts ---
  const accepts = acceptsSection();

  // --- product ---
  const product = block("product", t("listing-block-product"));
  const prodUnit = select(
    UNITS.map((u): [string, string] => [u, unitLabel(u)]),
    "piece",
  );
  const prodPack = input(t("listing-placeholder-pack-size"), "1");
  const prodCondition = select(codeOptions(CONDITION_LABELS, ["new", "used", "refurbished"]), "new");
  const prodSku = input(t("listing-placeholder-sku"));
  product.body.append(
    field(t("listing-label-unit"), prodUnit),
    field(t("listing-label-pack-size"), prodPack),
    field(t("listing-label-condition"), prodCondition),
    field(t("listing-label-sku"), prodSku),
  );

  // --- service ---
  const service = block("service", t("listing-block-service"));
  const svcDuration = input(t("listing-placeholder-duration"), "3600");
  const svcIncludes = input(t("listing-placeholder-includes"));
  const svcExcludes = input(t("listing-placeholder-excludes"));
  const svcPrereq = input(t("listing-placeholder-prerequisites"));
  service.body.append(
    field(t("listing-label-duration"), svcDuration),
    field(t("listing-label-includes"), svcIncludes),
    field(t("listing-label-excludes"), svcExcludes),
    field(t("listing-label-prerequisites"), svcPrereq),
  );

  // --- location ---
  const location = block("location", t("listing-block-location"));
  const locWhere = select(
    SERVICE_LOCATION_KINDS.map((kind): [string, string] => [kind, serviceLocationEditorLabel(kind)]),
    "remote",
  );
  const locDisclosure = select(codeOptions(DISCLOSURE_LABELS, ["on-agreement", "public"]), "on-agreement");
  const locArea = input(t("listing-placeholder-area"));
  location.body.append(
    field(t("listing-label-where"), locWhere),
    field(t("listing-label-disclosure"), locDisclosure),
    field(t("listing-label-service-area"), locArea),
  );

  // --- relationship ---
  const relationship = block("relationship", t("listing-block-relationship"));
  const relOpen = select(
    OPEN_TO_KINDS.map((kind): [string, string] => [kind, openToLabel(kind)]),
    "anyone",
  );
  const relMember = input(t("listing-placeholder-group-did"));
  relationship.body.append(field(t("listing-label-open-to"), relOpen), field(t("listing-label-group-did"), relMember));

  // --- agree as listed ---
  const asListed = asListedSection();

  // --- service_record ---
  const serviceRecord = block("service_record", t("listing-block-service-record"));
  const srReceipt = checkbox(t("listing-label-fulfilment-receipt"), false);
  const srWarranty = input(t("listing-placeholder-warranty"), "0");
  const srRetention = input(t("listing-placeholder-retention"), "0");
  serviceRecord.body.append(
    srReceipt.wrap,
    field(t("listing-label-warranty"), srWarranty),
    field(t("listing-label-retention"), srRetention),
  );

  root.append(
    booking.details,
    price.details,
    accepts.element,
    product.details,
    service.details,
    location.details,
    relationship.details,
    asListed.element,
    serviceRecord.details,
  );

  const saveBtn = text("button", t("listing-save-button"), "button save-listing") as HTMLButtonElement;
  const result = text("p", "", "listing-save-result");
  root.append(saveBtn, result);

  saveBtn.onclick = async () => {
    result.textContent = "";
    const asListedFields = asListed.read();
    // An instant offering must be open to anyone. The as-listed section
    // cannot reach the relationship controls, so the save turns the block on
    // with `anyone` when the owner picked instant.
    if (asListedFields.acceptance === "instant" && !relationship.enabled.checked) {
      relationship.enabled.checked = true;
      relationship.details.open = true;
      relOpen.value = "anyone";
    }
    let attributeValues: AttributeValue[];
    let variantRows: VariantFormRow[];
    try {
      attributeValues = attributes.read();
      variantRows = variants.read();
    } catch (err) {
      result.textContent = errText(err);
      return;
    }
    const form: ListingForm = {
      slug: slug.value,
      title: title.value,
      summary: summary.value,
      lang: langSelect.value,
      translations: translationRows.map((r) => ({
        lang: r.langSelect.value,
        title: r.titleInput.value,
        summary: r.summaryInput.value,
      })),
      categories: categories.codes(),
      conversation_address: address.value,
      shop_address: shop.input.value,
      images: images.references(),
      status: status.value as ListingForm["status"],
      mode: bookingMode.value as ListingForm["mode"],
      booking: {
        enabled: booking.enabled.checked,
        value: {
          lead_time_secs: bookingLead.value,
          cancellation_window_secs: bookingCancel.value,
          max_per_booking: bookingMax.value,
        },
      },
      price: {
        enabled: price.enabled.checked,
        value: {
          currency: priceCurrency.value,
          model: priceModel.value as "fixed" | "per-hour" | "per-unit" | "quote-only",
          amount: priceAmount.value,
          tax_included: priceTax.box.checked,
          fees: priceFees.value,
        },
      },
      accepts: accepts.read(),
      product: {
        enabled: product.enabled.checked,
        value: {
          unit: prodUnit.value,
          pack_size: prodPack.value,
          condition: prodCondition.value as "new" | "used" | "refurbished",
          sku: prodSku.value,
        },
      },
      service: {
        enabled: service.enabled.checked,
        value: {
          duration_secs: svcDuration.value,
          includes: svcIncludes.value,
          excludes: svcExcludes.value,
          prerequisites: svcPrereq.value,
        },
      },
      location: {
        enabled: location.enabled.checked,
        value: {
          where: locWhere.value as ServiceLocationKind,
          address_disclosure: locDisclosure.value as "on-agreement" | "public",
          area_label: locArea.value,
        },
      },
      relationship: {
        enabled: relationship.enabled.checked,
        value: {
          open_to: relOpen.value as OpenTo,
          member_of: relMember.value,
        },
      },
      attributes: attributeValues,
      variants: variantRows,
      service_record: {
        enabled: serviceRecord.enabled.checked,
        value: {
          issues_fulfilment_receipt: srReceipt.box.checked,
          warranty_secs: srWarranty.value,
          retention_secs: srRetention.value,
        },
      },
      as_listed: asListedFields,
    };

    let params: Record<string, unknown>;
    try {
      params = buildSetListingParams(form);
    } catch (err) {
      result.textContent = errText(err);
      return;
    }
    saveBtn.disabled = true;
    try {
      const res = await call<{ intent_id: string; record_id: string; version_count: number }>(
        "intent.set",
        params,
      );
      result.textContent = t("listing-saved", {
        id: res.intent_id,
        version: String(res.version_count),
        record: res.record_id,
      });
      await onSaved();
    } catch (err) {
      result.textContent = t("common-save-failed", { detail: listingErrorText(err) });
    }
    saveBtn.disabled = false;
  };

  return { root };
}

export function verifyParams(pasted: string): { envelope: string } {
  return { envelope: pasted.trim() };
}

/// The first image of one listing row, read through this node and checked
/// against its signed hash. A missing picture says so instead of showing
/// nothing.
async function fillListingImage(host: HTMLElement, hash: string) {
  const cached = cachedImage(hash);
  const url =
    cached ??
    (await readImage(localPart(hash), {
      hash,
      expectedBytes: MAX_THUMB_BYTES,
      mediaType: "image/jpeg",
      exactBytes: false,
    }));
  if (!url) {
    host.appendChild(text("span", t("listing-image-missing"), "listing-image-missing"));
    return;
  }
  if (!cached) rememberImage(hash, url);
  const img = document.createElement("img");
  img.className = "listing-first-image-img";
  img.src = url;
  img.alt = "";
  host.appendChild(img);
}
