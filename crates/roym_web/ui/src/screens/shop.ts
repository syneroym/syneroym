// The shop tab: one person's storefront, its sections and all its offerings
// with the filter panel. The screen loads the shop chunk only when a person
// first opens it.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import type { ShopTabState } from "../navigation";
import { recordText, textFields, type TextVersion } from "../records/record_text";
import { resolveStorefront } from "../records/resolve";
import {
  type BrowseAnswer,
  type BrowseQuery,
  type ShownPage,
  type ShownResult,
  mergePages,
  shopBrowse,
  shownResults,
} from "../shop/browse_client";
import { renderFilterPanel } from "../shop/filter_panel";
import type { PayloadImage } from "../shop/payload";
import { photoButton } from "../shop/photo";
import { renderOfferingPage } from "../shop/offering_page";
import { renderResults } from "../shop/results_list";

interface StorefrontText {
  lang: string;
  text: string;
  translations?: Array<{ lang: string; text: string }>;
}

interface StorefrontPayload {
  name: string;
  lang: string;
  about?: StorefrontText | null;
  images?: PayloadImage[];
  collections?: Array<{ name: StorefrontText; intent_ids: string[] }>;
  featured?: string[];
}

interface Section {
  key: string;
  title: StorefrontText | string;
  ids: string[];
  open: boolean;
  answer: BrowseAnswer | null;
  page: ShownPage | null;
  seen: Set<string>;
  host: HTMLElement;
  shop: ShopTabState;
}

const ALL_PAGE_SIZE = 20;

function emptyPage(): ShownPage {
  return { shown: [], hidden: 0, repeated: 0 };
}

function drawLocalText(host: HTMLElement, field: StorefrontText, key: string): void {
  const versions: TextVersion<{ text: string }>[] = [
    { lang: field.lang, fields: { text: field.text }, byAuthor: false },
    ...(field.translations ?? []).map((tr) => ({
      lang: tr.lang,
      fields: { text: tr.text },
      byAuthor: true,
    })),
  ];
  recordText(
    host,
    versions,
    (version) => {
      const line = text("span", version.fields.text, "shop-storefront-text");
      line.setAttribute("lang", langAttr(version.lang));
      return [line];
    },
    textFields<{ text: string }>(["text"]),
    key,
  );
}

function missingLine(ids: string[], seen: Set<string>): HTMLElement | null {
  const missing = ids.filter((id) => !seen.has(id)).length;
  if (missing === 0) return null;
  return text(
    "p",
    missing === 1
      ? t("shop-section-missing-one")
      : t("shop-section-missing", { count: missing }),
    "shop-section-missing",
  );
}

function sectionBody(section: Section, onOpen: (shown: ShownResult) => void): void {
  if (section.answer === null || section.page === null) return;
  section.host.replaceChildren();
  const ordered = [...section.page.shown].sort(
    (left, right) => section.ids.indexOf(left.intentId) - section.ids.indexOf(right.intentId),
  );
  const page = { ...section.page, shown: ordered };
  renderResults(section.host, page, section.answer, {
    foundAt: section.shop.foundAt,
    onOpen,
    onMore: section.answer.next_cursor
      ? () => void loadMoreSection(section, onOpen)
      : undefined,
  });
  if (!section.answer.next_cursor) {
    const missing = missingLine(section.ids, section.seen);
    if (missing) section.host.appendChild(missing);
  }
}

async function loadSection(section: Section, cursor?: string): Promise<void> {
  section.host.replaceChildren(text("p", t("shop-section-loading"), "shop-section-loading"));
  if (cursor === undefined) {
    section.page = null;
    section.seen = new Set();
  }
  try {
    const checked = await shopBrowse(section.shop.shopAddress, {
      thumbnails: true,
      intent_ids: section.ids,
      page: { size: section.ids.length, cursor },
    });
    const page = shownResults(checked.answer, checked.checks, {
      ownerDid: section.shop.ownerDid,
      shopAddress: section.shop.shopAddress,
    });
    for (const shown of page.shown) section.seen.add(shown.intentId);
    section.page = section.page ? mergePages(section.page, page) : page;
    section.answer = checked.answer;
  } catch (err) {
    section.host.replaceChildren(
      text("p", t("shop-section-failed", { detail: errText(err) }), "shop-section-error"),
    );
    section.answer = null;
  }
}

async function loadMoreSection(section: Section, onOpen: (shown: ShownResult) => void): Promise<void> {
  const cursor = section.answer?.next_cursor ?? undefined;
  await loadSection(section, cursor);
  sectionBody(section, onOpen);
}

function sectionRow(
  section: Section,
  onOpen: (shown: ShownResult) => void,
): HTMLElement {
  const row = document.createElement("div");
  row.className = "shop-section";
  const button = text("button", "", "button shop-section-toggle") as HTMLButtonElement;
  const drawTitle = () => {
    button.replaceChildren();
    if (typeof section.title === "string") {
      button.appendChild(text("span", section.title, "shop-section-title"));
    } else {
      drawLocalText(button, section.title, `storefront:section:${section.key}`);
    }
    button.appendChild(text("span", section.open ? "▾" : "▸", "shop-section-caret"));
  };
  drawTitle();
  button.onclick = async () => {
    section.open = !section.open;
    drawTitle();
    if (section.open && section.answer === null) {
      await loadSection(section);
      if (section.answer !== null) sectionBody(section, onOpen);
    } else if (section.open) {
      sectionBody(section, onOpen);
    } else {
      section.host.replaceChildren();
    }
  };
  row.append(button, section.host);
  return row;
}

function buildSections(storefront: StorefrontPayload | null, shop: ShopTabState): Section[] {
  const sections: Section[] = [];
  if (storefront) {
    if ((storefront.featured ?? []).length > 0) {
      sections.push({
        key: "featured",
        title: t("shop-featured"),
        ids: storefront.featured ?? [],
        open: true,
        answer: null,
        page: null,
        seen: new Set(),
        host: document.createElement("div"),
        shop,
      });
    }
    for (const [index, collection] of (storefront.collections ?? []).entries()) {
      if (collection.intent_ids.length === 0) continue;
      sections.push({
        key: `collection:${index}`,
        title: collection.name,
        ids: collection.intent_ids,
        open: false,
        answer: null,
        page: null,
        seen: new Set(),
        host: document.createElement("div"),
        shop,
      });
    }
  }
  return sections;
}

async function drawShop(host: HTMLElement, initial: ShopTabState, query: BrowseQuery): Promise<void> {
  host.replaceChildren();
  host.className = "shop-screen";
  const [storefront, shop] = await Promise.all([
    resolveStorefront(initial.ownerDid, initial.shopAddress),
    shopBrowse(initial.shopAddress, query).catch((err: unknown) =>
      err instanceof Error ? err : new Error(String(err)),
    ),
  ]);

  const header = document.createElement("div");
  header.className = "shop-header";
  if ("failed" in storefront) {
    header.appendChild(text("h2", initial.ownerDid, "shop-name"));
    header.appendChild(
      text(
        "p",
        storefront.failed === "not-found"
          ? t("shop-no-storefront")
          : t("shop-offering-unreachable"),
        "shop-no-storefront",
      ),
    );
  } else {
    const payload = storefront.verdict.payload as StorefrontPayload | undefined;
    header.appendChild(text("h2", payload?.name ?? initial.ownerDid, "shop-name"));
    if (payload?.about) {
      const about = document.createElement("div");
      about.className = "shop-about";
      drawLocalText(about, payload.about, `storefront:about:${initial.ownerDid}`);
      header.appendChild(about);
    }
    const firstImage = payload?.images?.[0];
    if (firstImage) {
      header.appendChild(
        photoButton(initial.shopAddress, firstImage.hash, firstImage.alt, {
          bytes: firstImage.bytes,
          mediaType: firstImage.media_type,
        }),
      );
    }
  }
  host.appendChild(header);

  let allShown = emptyPage();
  let allAnswer: BrowseAnswer | null = shop instanceof Error ? null : shop.answer;

  const openOffering = (shown: ShownResult) => {
    void renderOfferingPage(
      host,
      {
        ownerDid: initial.ownerDid,
        shopAddress: initial.shopAddress,
        intentId: shown.intentId,
        envelope: shown.result.envelope,
        canAgreeAsListed: shown.check.can_agree_as_listed,
        foundAt: initial.foundAt,
      },
      () => void drawShop(host, initial, query),
    );
  };

  const offerings = document.createElement("div");
  offerings.className = "shop-offerings";
  const panel = document.createElement("div");
  const results = document.createElement("div");
  offerings.append(panel, results);

  const drawOfferings = () => {
    if (allAnswer === null) {
      panel.replaceChildren();
      results.replaceChildren(
        text(
          "p",
          shop instanceof Error
            ? t("shop-load-failed", { detail: errText(shop) })
            : t("shop-no-offerings"),
          "shop-load-error",
        ),
      );
      return;
    }
    renderFilterPanel(panel, {
      answer: allAnswer,
      query,
      onQuery: (next) => void runQuery(next),
    });
    renderResults(results, allShown, allAnswer, {
      foundAt: initial.foundAt,
      onOpen: openOffering,
      onMore: allAnswer.next_cursor ? () => void moreOfferings() : undefined,
    });
  };

  const runQuery = async (next: BrowseQuery, append = false) => {
    const clean: BrowseQuery = {
      ...next,
      thumbnails: true,
      page: { ...(next.page ?? {}), size: ALL_PAGE_SIZE },
    };
    try {
      const checked = await shopBrowse(initial.shopAddress, clean);
      const page = shownResults(checked.answer, checked.checks, {
        ownerDid: initial.ownerDid,
        shopAddress: initial.shopAddress,
      });
      query = clean;
      allShown = append ? mergePages(allShown, page) : page;
      allAnswer = checked.answer;
    } catch (err) {
      allShown = emptyPage();
      allAnswer = null;
      results.replaceChildren(
        text("p", t("shop-load-failed", { detail: errText(err) }), "shop-load-error"),
      );
      return;
    }
    drawOfferings();
  };

  const moreOfferings = async () => {
    if (allAnswer?.next_cursor) {
      await runQuery({ ...query, page: { size: ALL_PAGE_SIZE, cursor: allAnswer.next_cursor } }, true);
    }
  };

  const sections = buildSections(
    "failed" in storefront ? null : (storefront.verdict.payload as StorefrontPayload | undefined) ?? null,
    initial,
  );
  for (const section of sections) {
    host.appendChild(sectionRow(section, openOffering));
    if (section.open) {
      await loadSection(section);
      if (section.answer !== null) sectionBody(section, openOffering);
    }
  }

  host.appendChild(text("h3", t("shop-all-offerings"), "shop-all-heading"));
  host.appendChild(offerings);
  if (shop instanceof Error) {
    allShown = emptyPage();
    allAnswer = null;
  } else {
    const page = shownResults(shop.answer, shop.checks, {
      ownerDid: initial.ownerDid,
      shopAddress: initial.shopAddress,
    });
    allShown = page;
  }
  drawOfferings();
}

export async function renderShop(host: HTMLElement, initial?: ShopTabState): Promise<void> {
  if (!initial) {
    host.replaceChildren(text("p", t("shop-no-owner"), "shop-no-owner"));
    return;
  }
  if (initial.intentId) {
    const state = {
      ownerDid: initial.ownerDid,
      shopAddress: initial.shopAddress,
      intentId: initial.intentId,
      envelope: initial.envelope,
      canAgreeAsListed: initial.canAgreeAsListed,
      foundAt: initial.foundAt,
    };
    await renderOfferingPage(host, state, () =>
      drawShop(
        host,
        { ownerDid: initial.ownerDid, shopAddress: initial.shopAddress, foundAt: initial.foundAt },
        { thumbnails: true, page: { size: ALL_PAGE_SIZE } },
      ),
    );
    return;
  }
  await drawShop(host, initial, { thumbnails: true, page: { size: ALL_PAGE_SIZE } });
}
