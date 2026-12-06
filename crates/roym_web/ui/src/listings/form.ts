// The listing editor: one form per offering, with every block the record
// carries. It also fills itself from a saved offering, so an edit keeps the
// variant ids, links and translations a deal may name.

import {
  buildSetListingParams,
  type ListingForm,
  type ListingTranslation,
  type OpenTo,
  type ServiceLocationKind,
  tokens,
  type DealTextTranslation,
} from "./editor";
import {
  OPEN_TO_KINDS,
  openToLabel,
  serviceLocationEditorLabel,
  SERVICE_LOCATION_KINDS,
  STATUS_LABELS,
} from "./labels";
import { asListedSection } from "./as_listed_section";
import { attributesSection } from "./attributes_section";
import { type VariantFormRow } from "./variants";
import { variantsSection } from "./variants_section";
import { acceptsSection } from "./accepts_section";
import { imagesSection } from "./images_section";
import { linksSection, type ListingOption } from "./links_section";
import { shopAddressField, activeNote } from "./shop_fields";
import { checkbox, codeOptions, errText, field, input, select, text } from "../dom";
import { currentLanguage, messageId, t } from "../i18n/i18n";
import { currencyMinorExponent, minorToDecimal, toMinorUnits } from "../money";
import { RECORD_LANGUAGES, textLangSelect } from "../i18n/text_lang";
import { call } from "../rpc";
import { block, listingErrorText } from "./editor_parts";
import { categoryPicker } from "../taxonomy/category_picker";
import { unitLabel, UNITS } from "../taxonomy/taxonomy";
import { translationExtras, type ServiceLists } from "./translation_rows";

/// Message id for each code shown as a word. A `Map`, so a code from
/// another node can never hit an inherited property; a code not in a table
/// is shown as it came.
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
const BOOKING_MODE_LABELS = new Map<string, string>([
  ["enquiry", messageId("listing-mode-enquiry")],
  ["slots", messageId("listing-mode-slots")],
  ["order", messageId("listing-mode-order")],
]);
export interface ListingEditor {
  root: HTMLElement;
  /// Fills every control from a saved offering's form.
  fill(form: ListingForm): void;
  /// Empties the form for a new offering.
  clear(): void;
}

/// The form's starting values, so "New listing" leaves no saved field behind.
function blankForm(): ListingForm {
  return {
    slug: "",
    title: "",
    summary: "",
    lang: currentLanguage(),
    translations: [],
    categories: [],
    conversation_address: "",
    status: "active",
    mode: "enquiry",
    booking: {
      enabled: false,
      value: { lead_time_secs: "0", cancellation_window_secs: "0", max_per_booking: "1" },
    },
    price: {
      enabled: false,
      value: { currency: "INR", model: "per-hour", amount: "", tax_included: false, fees: "" },
    },
    accepts: { currency: false, methods: [], payee: "", eep: false, goods: false, categories: [] },
    product: {
      enabled: false,
      value: { unit: "piece", pack_size: "1", condition: "new", sku: "" },
    },
    service: {
      enabled: false,
      value: { duration_secs: "3600", includes: "", excludes: "", prerequisites: "" },
    },
    location: {
      enabled: false,
      value: { where: "remote", address_disclosure: "on-agreement", area_label: "" },
    },
    relationship: { enabled: false, value: { open_to: "anyone", member_of: "" } },
    service_record: {
      enabled: false,
      value: { issues_fulfilment_receipt: false, warranty_secs: "0", retention_secs: "0" },
    },
    attributes: [],
    variants: [],
    links: [],
    as_listed: {
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: "20",
      quote_valid_hours: "1",
      payment_timing: "none",
      cancellation_terms: "",
      refund_terms: "",
      dispute_path: "",
      deal_text_translations: [],
    },
  };
}

type BlockControls = ReturnType<typeof block>;

/// Every control the form fills from a saved offering and reads on save.
interface EditorControls {
  editBar: HTMLElement;
  editingNote: HTMLElement;
  slug: HTMLInputElement;
  title: HTMLInputElement;
  summary: HTMLInputElement;
  langSelect: HTMLSelectElement;
  address: HTMLInputElement;
  shop: ReturnType<typeof shopAddressField>;
  status: HTMLSelectElement;
  bookingMode: HTMLSelectElement;
  booking: BlockControls;
  bookingLead: HTMLInputElement;
  bookingCancel: HTMLInputElement;
  bookingMax: HTMLInputElement;
  price: BlockControls;
  priceCurrency: HTMLInputElement;
  priceModel: HTMLSelectElement;
  priceAmount: HTMLInputElement;
  priceTax: { box: HTMLInputElement };
  priceFees: HTMLInputElement;
  accepts: ReturnType<typeof acceptsSection>;
  product: BlockControls;
  prodUnit: HTMLSelectElement;
  prodPack: HTMLInputElement;
  prodCondition: HTMLSelectElement;
  prodSku: HTMLInputElement;
  service: BlockControls;
  svcDuration: HTMLInputElement;
  svcIncludes: HTMLInputElement;
  svcExcludes: HTMLInputElement;
  svcPrereq: HTMLInputElement;
  location: BlockControls;
  locWhere: HTMLSelectElement;
  locDisclosure: HTMLSelectElement;
  locArea: HTMLInputElement;
  relationship: BlockControls;
  relOpen: HTMLSelectElement;
  relMember: HTMLInputElement;
  serviceRecord: BlockControls;
  srReceipt: { box: HTMLInputElement };
  srWarranty: HTMLInputElement;
  srRetention: HTMLInputElement;
  images: ReturnType<typeof imagesSection>;
  categories: ReturnType<typeof categoryPicker>;
  attributes: ReturnType<typeof attributesSection>;
  variants: ReturnType<typeof variantsSection>;
  links: ReturnType<typeof linksSection>;
  asListed: ReturnType<typeof asListedSection>;
  addTranslationRow(initial?: ListingTranslation, deal?: DealTextTranslation): void;
  resetTranslationRows(): void;
  readListingTranslations(): ListingTranslation[];
  readDealTranslations(): DealTextTranslation[];
  syncVariantPrice(): void;
}

function setBlock(target: BlockControls, enabled: boolean) {
  target.enabled.checked = enabled;
  target.details.open = enabled;
}

/// Fills every control from one form. `editing` locks the slug and names the
/// saved offering; a new listing leaves both alone.
function fillForm(controls: EditorControls, form: ListingForm, editing: boolean): void {
  controls.editBar.hidden = !editing;
  controls.editingNote.textContent = editing ? t("listing-editing", { title: form.title }) : "";
  controls.slug.readOnly = editing;
  controls.title.value = form.title;
  controls.slug.value = form.slug;
  controls.summary.value = form.summary;
  controls.langSelect.value = form.lang ?? currentLanguage();
  controls.address.value = form.conversation_address;
  controls.shop.input.value = form.shop_address ?? "";
  controls.status.value = form.status;
  controls.bookingMode.value = form.mode;
  controls.bookingMode.onchange?.(new Event("change"));
  setBlock(controls.booking, form.booking.enabled);
  controls.bookingLead.value = form.booking.value.lead_time_secs;
  controls.bookingCancel.value = form.booking.value.cancellation_window_secs;
  controls.bookingMax.value = form.booking.value.max_per_booking;
  setBlock(controls.price, form.price.enabled);
  controls.priceCurrency.value = form.price.value.currency;
  controls.priceModel.value = form.price.value.model;
  controls.priceAmount.value = form.price.value.amount;
  controls.priceTax.box.checked = form.price.value.tax_included;
  controls.priceFees.value = form.price.value.fees;
  controls.accepts.set(form.accepts);
  setBlock(controls.product, form.product.enabled);
  controls.prodUnit.value = form.product.value.unit;
  controls.prodPack.value = form.product.value.pack_size;
  controls.prodCondition.value = form.product.value.condition;
  controls.prodSku.value = form.product.value.sku;
  setBlock(controls.service, form.service.enabled);
  controls.svcDuration.value = form.service.value.duration_secs;
  controls.svcIncludes.value = form.service.value.includes;
  controls.svcExcludes.value = form.service.value.excludes;
  controls.svcPrereq.value = form.service.value.prerequisites;
  setBlock(controls.location, form.location.enabled);
  controls.locWhere.value = form.location.value.where;
  controls.locDisclosure.value = form.location.value.address_disclosure;
  controls.locArea.value = form.location.value.area_label;
  setBlock(controls.relationship, form.relationship.enabled);
  controls.relOpen.value = form.relationship.value.open_to;
  controls.relMember.value = form.relationship.value.member_of;
  setBlock(controls.serviceRecord, form.service_record.enabled);
  controls.srReceipt.box.checked = form.service_record.value.issues_fulfilment_receipt;
  controls.srWarranty.value = form.service_record.value.warranty_secs;
  controls.srRetention.value = form.service_record.value.retention_secs;
  controls.images.set(form.images ?? []);

  controls.resetTranslationRows();
  const langs = (form.translations ?? []).map((translation) => translation.lang);
  controls.variants.setLanguages(langs);
  for (const translation of form.translations ?? []) {
    const deal = form.as_listed.deal_text_translations?.find(
      (row) => row.lang === translation.lang,
    );
    controls.addTranslationRow(translation, deal);
  }

  controls.categories.set(form.categories);
  controls.attributes.setValues(form.attributes ?? []);
  controls.variants.set(form.variants ?? []);
  controls.links.set(form.links ?? []);
  controls.asListed.set(form.as_listed);
  controls.syncVariantPrice();
}

/// The form the save signs.
function readForm(controls: EditorControls): ListingForm {
  const asListedFields = controls.asListed.read();
  asListedFields.deal_text_translations = controls.readDealTranslations();
  // An instant offering must be open to anyone. The as-listed section
  // cannot reach the relationship controls, so the save turns the block on
  // with `anyone` when the owner picked instant.
  if (asListedFields.acceptance === "instant" && !controls.relationship.enabled.checked) {
    controls.relationship.enabled.checked = true;
    controls.relationship.details.open = true;
    controls.relOpen.value = "anyone";
  }
  return {
    slug: controls.slug.value,
    title: controls.title.value,
    summary: controls.summary.value,
    lang: controls.langSelect.value,
    translations: controls.readListingTranslations(),
    categories: controls.categories.codes(),
    conversation_address: controls.address.value,
    shop_address: controls.shop.input.value,
    images: controls.images.references(),
    status: controls.status.value as ListingForm["status"],
    mode: controls.bookingMode.value as ListingForm["mode"],
    booking: {
      enabled: controls.booking.enabled.checked,
      value: {
        lead_time_secs: controls.bookingLead.value,
        cancellation_window_secs: controls.bookingCancel.value,
        max_per_booking: controls.bookingMax.value,
      },
    },
    price: {
      enabled: controls.price.enabled.checked,
      value: {
        currency: controls.priceCurrency.value,
        model: controls.priceModel.value as "fixed" | "per-hour" | "per-unit" | "quote-only",
        amount: controls.priceAmount.value,
        tax_included: controls.priceTax.box.checked,
        fees: controls.priceFees.value,
      },
    },
    accepts: controls.accepts.read(),
    product: {
      enabled: controls.product.enabled.checked,
      value: {
        unit: controls.prodUnit.value,
        pack_size: controls.prodPack.value,
        condition: controls.prodCondition.value as "new" | "used" | "refurbished",
        sku: controls.prodSku.value,
      },
    },
    service: {
      enabled: controls.service.enabled.checked,
      value: {
        duration_secs: controls.svcDuration.value,
        includes: controls.svcIncludes.value,
        excludes: controls.svcExcludes.value,
        prerequisites: controls.svcPrereq.value,
      },
    },
    location: {
      enabled: controls.location.enabled.checked,
      value: {
        where: controls.locWhere.value as ServiceLocationKind,
        address_disclosure: controls.locDisclosure.value as "on-agreement" | "public",
        area_label: controls.locArea.value,
      },
    },
    relationship: {
      enabled: controls.relationship.enabled.checked,
      value: {
        open_to: controls.relOpen.value as OpenTo,
        member_of: controls.relMember.value,
      },
    },
    attributes: controls.attributes.read(),
    variants: controls.variants.read(),
    links: controls.links.read(),
    service_record: {
      enabled: controls.serviceRecord.enabled.checked,
      value: {
        issues_fulfilment_receipt: controls.srReceipt.box.checked,
        warranty_secs: controls.srWarranty.value,
        retention_secs: controls.srRetention.value,
      },
    },
    as_listed: asListedFields,
  };
}

export function buildEditor(
  onSaved: () => Promise<void>,
  ownerDid: string,
  listings: () => ListingOption[],
): ListingEditor {
  const root = document.createElement("div");
  root.className = "listing-editor";
  root.appendChild(text("h3", t("listing-editor-heading")));

  const editBar = document.createElement("div");
  editBar.className = "listing-edit-bar";
  const editingNote = text("span", "", "listing-editing-note");
  const newListingBtn = text("button", t("listing-new"), "button listing-new-listing") as HTMLButtonElement;
  newListingBtn.type = "button";
  editBar.append(editingNote, newListingBtn);
  editBar.hidden = true;
  root.appendChild(editBar);

  const slug = input(t("listing-placeholder-slug"));
  slug.className = "listing-slug-input";
  const title = input(t("listing-placeholder-title"));
  title.className = "listing-title-input";
  const langSelect = textLangSelect("listing-text-lang", currentLanguage());
  const summary = input(t("listing-placeholder-summary"));
  summary.className = "listing-summary-input";

  // --- service list values, read by the translation rows ---
  const service = block("service", t("listing-block-service"));
  const svcDuration = input(t("listing-placeholder-duration"), "3600");
  svcDuration.className = "listing-service-duration";
  const svcIncludes = input(t("listing-placeholder-includes"));
  svcIncludes.className = "listing-service-includes";
  const svcExcludes = input(t("listing-placeholder-excludes"));
  svcExcludes.className = "listing-service-excludes";
  const svcPrereq = input(t("listing-placeholder-prerequisites"));
  svcPrereq.className = "listing-service-prerequisites";
  service.body.append(
    field(t("listing-label-duration"), svcDuration),
    field(t("listing-label-includes"), svcIncludes),
    field(t("listing-label-excludes"), svcExcludes),
    field(t("listing-label-prerequisites"), svcPrereq),
  );

  function serviceLists(): ServiceLists {
    if (!service.enabled.checked) {
      return { includes: [], excludes: [], prerequisites: [] };
    }
    return {
      includes: tokens(svcIncludes.value),
      excludes: tokens(svcExcludes.value),
      prerequisites: tokens(svcPrereq.value),
    };
  }

  for (const control of [svcIncludes, svcExcludes, svcPrereq]) {
    control.addEventListener("input", () => {
      for (const row of translationRows) row.extras.refreshLists();
    });
  }
  service.enabled.addEventListener("change", () => {
    for (const row of translationRows) row.extras.refreshLists();
  });

  // --- translations ---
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
    extras: ReturnType<typeof translationExtras>;
    rowEl: HTMLElement;
  }
  const translationRows: TranslationRow[] = [];

  function updateAddButton() {
    addTranslationBtn.disabled = translationRows.length >= 4;
  }

  function translationLangs(): string[] {
    return translationRows.map((row) => row.langSelect.value);
  }

  function refreshVariantLanguages() {
    variants.setLanguages(translationLangs());
  }

  function resetTranslationRows() {
    translationRows.splice(0).forEach((row) => row.rowEl.remove());
    updateAddButton();
  }

  function readListingTranslations(): ListingTranslation[] {
    return translationRows.map((row): ListingTranslation => {
      const lists = row.extras.read().lists;
      return {
        lang: row.langSelect.value,
        title: row.titleInput.value,
        summary: row.summaryInput.value,
        ...lists,
      };
    });
  }

  function readDealTranslations(): DealTextTranslation[] {
    return translationRows.map((row) => row.extras.read().deal);
  }

  function addTranslationRow(
    initial?: ListingTranslation,
    deal?: DealTextTranslation,
  ) {
    if (translationRows.length >= 4) return;
    const rowEl = document.createElement("div");
    rowEl.className = "listing-translation-row";

    const usedLangs = new Set([
      langSelect.value,
      ...translationRows.map((r) => r.langSelect.value),
    ]);
    const defaultTag =
      initial?.lang ?? RECORD_LANGUAGES.find((tag) => !usedLangs.has(tag)) ?? "en";

    const rowLang = textLangSelect("listing-translation-lang", defaultTag);
    const rowTitle = input(t("listing-label-translation-title"));
    rowTitle.className = "listing-translation-title";
    const rowSummary = input(t("listing-label-translation-summary"));
    rowSummary.className = "listing-translation-summary";
    const extras = translationExtras(() => rowLang.value, serviceLists);
    const rmBtn = text(
      "button",
      t("listing-translation-remove"),
      "button listing-translation-remove-btn",
    ) as HTMLButtonElement;
    rmBtn.type = "button";

    if (initial) {
      rowTitle.value = initial.title;
      rowSummary.value = initial.summary;
      extras.set(
        deal ?? {
          lang: initial.lang,
          cancellation_terms: "",
          refund_terms: "",
          dispute_path: "",
        },
        initial,
      );
    }

    const rowObj: TranslationRow = {
      langSelect: rowLang,
      titleInput: rowTitle,
      summaryInput: rowSummary,
      extras,
      rowEl,
    };
    translationRows.push(rowObj);

    rmBtn.onclick = () => {
      const idx = translationRows.indexOf(rowObj);
      if (idx !== -1) {
        translationRows.splice(idx, 1);
        rowEl.remove();
        updateAddButton();
        refreshVariantLanguages();
      }
    };

    rowLang.onchange = refreshVariantLanguages;

    rowEl.append(
      field(t("listing-text-language"), rowLang),
      field(t("listing-label-translation-title"), rowTitle),
      field(t("listing-label-translation-summary"), rowSummary),
      extras.element,
      rmBtn,
    );
    translationsList.appendChild(rowEl);
    updateAddButton();
    refreshVariantLanguages();
  }

  addTranslationBtn.onclick = () => {
    addTranslationRow();
  };

  translationsWrap.append(translationsList, addTranslationBtn);

  const attributes = attributesSection();
  const variants = variantsSection(() => syncVariantPrice());
  const links = linksSection(ownerDid, listings, () => slug.value.trim());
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
    links.element,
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
  const priceModel = select(
    codeOptions(PRICING_MODEL_LABELS, ["per-hour", "fixed", "per-unit", "quote-only"]),
    "per-hour",
  );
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

  const controls: EditorControls = {
    editBar,
    editingNote,
    slug,
    title,
    summary,
    langSelect,
    address,
    shop,
    status,
    bookingMode,
    booking,
    bookingLead,
    bookingCancel,
    bookingMax,
    price,
    priceCurrency,
    priceModel,
    priceAmount,
    priceTax,
    priceFees,
    accepts,
    product,
    prodUnit,
    prodPack,
    prodCondition,
    prodSku,
    service,
    svcDuration,
    svcIncludes,
    svcExcludes,
    svcPrereq,
    location,
    locWhere,
    locDisclosure,
    locArea,
    relationship,
    relOpen,
    relMember,
    serviceRecord,
    srReceipt,
    srWarranty,
    srRetention,
    images,
    categories,
    attributes,
    variants,
    links,
    asListed,
    addTranslationRow,
    resetTranslationRows,
    readListingTranslations,
    readDealTranslations,
    syncVariantPrice,
  };

  saveBtn.onclick = async () => {
    result.textContent = "";
    let form: ListingForm;
    try {
      form = readForm(controls);
    } catch (err) {
      result.textContent = errText(err);
      return;
    }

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

  function fill(form: ListingForm): void {
    fillForm(controls, form, true);
  }

  function clear(): void {
    fillForm(controls, blankForm(), false);
    result.textContent = "";
  }

  newListingBtn.onclick = () => {
    clear();
    root.scrollIntoView?.({ behavior: "smooth", block: "start" });
  };

  return { root, fill, clear };
}
