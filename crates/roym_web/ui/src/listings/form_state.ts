// The listing form's state: its starting values, the fill from a saved
// offering, and the form a save reads.

import { currentLanguage, t } from "../i18n/i18n";
import type {
  DealTextTranslation,
  ListingForm,
  ListingTranslation,
  OpenTo,
  ServiceLocationKind,
} from "./editor";
import { block } from "./editor_parts";
import type { acceptsSection } from "./accepts_section";
import type { asListedSection } from "./as_listed_section";
import type { attributesSection } from "./attributes_section";
import type { imagesSection } from "./images_section";
import type { linksSection } from "./links_section";
import type { shopAddressField } from "./shop_fields";
import type { variantsSection } from "./variants_section";
import type { categoryPicker } from "../taxonomy/category_picker";

export function blankForm(): ListingForm {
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
    notify: false,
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
export interface EditorControls {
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
  notify: { box: HTMLInputElement };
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
export function fillForm(controls: EditorControls, form: ListingForm, editing: boolean): void {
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
  controls.notify.box.checked = form.notify ?? false;
  controls.asListed.set(form.as_listed);
  controls.syncVariantPrice();
}

/// The form the save signs.
export function readForm(controls: EditorControls): ListingForm {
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
    notify: controls.notify.box.checked,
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
