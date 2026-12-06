import { publishRefusalWords } from "../directory/membership";
import { storefrontEditor } from "../listings/storefront_editor";
import { buildEditor, type ListingEditor } from "../listings/form";
import { loadSavedOffering } from "../listings/load";
import { availabilityEditor } from "../listings/availability_editor";
import { buildVerifyBox } from "../listings/verify_box";
import { cachedImage, rememberImage } from "../images/cache";
import { localPart, MAX_THUMB_BYTES, readImage } from "../images/read";
import { errText, input, refiller, text } from "../dom";
import { codeWord, messageId, t } from "../i18n/i18n";
import { call } from "../rpc";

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

export async function renderListings(container: HTMLElement, did = "") {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "listings-screen";
  box.appendChild(text("h2", t("listing-screen-title")));

  const shop = storefrontEditor(() => refreshAll());
  box.appendChild(shop.element);

  const listHost = document.createElement("div");
  listHost.className = "listing-list";
  box.appendChild(listHost);

  const editor = buildEditor(() => refreshAll(), did, shop.activeListings);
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
      into.appendChild(listingRow(row, refreshAll, editor));
    }
  });

  /// Redraws the list and the panel's active listings after a change, so the
  /// tick lists and the related-listings select see a new or withdrawn listing.
  async function refreshAll(): Promise<void> {
    await Promise.all([reload(), shop.refreshListings()]);
  }

  await Promise.all([reload(), shop.load()]);
  container.appendChild(box);
}

function listingRow(
  row: ListingListRow,
  reload: () => Promise<void>,
  editor: ListingEditor,
): HTMLElement {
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

  const editBtn = text("button", t("listing-edit"), "button edit-listing") as HTMLButtonElement;
  editBtn.onclick = async () => {
    editBtn.disabled = true;
    try {
      editor.fill(await loadSavedOffering(row.intent_id));
      editor.root.scrollIntoView?.({ behavior: "smooth", block: "start" });
    } catch (err) {
      wrap.appendChild(
        text("p", t("listing-edit-failed", { detail: errText(err) }), "row-error"),
      );
    }
    editBtn.disabled = false;
  };
  wrap.append(historyBtn, withdrawBtn, editBtn, historyHost);
  wrap.appendChild(asListedStatus(row.intent_id));
  wrap.appendChild(publishToDirectory(row.intent_id));
  wrap.appendChild(availabilityEditor(row.intent_id));
  return wrap;
}

/// The listing owner chooses a directory and publishes this listing to it.
/// Publishing is always the listing owner's own action -- a directory never
/// pulls. A refusal (over the limit, or a draft) is shown with its reason.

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
