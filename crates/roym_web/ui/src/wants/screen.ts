// The Wants tab: the person's own wants, their publications and the actions
// on each want.

import { errText, refiller, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { renderWantBids } from "./bids";
import { buildWantEditor } from "./editor";
import { buildWantPublish } from "./publish";
import { buildFindOfferings } from "./find_offerings";

interface WantRow {
  intent_id: string;
  title: string;
  status: string;
  slug: string;
  updated_at_secs: number;
  version_count: number;
}

interface PublishedToView {
  address: string;
  record_id: string;
  published_at_secs: number;
  withdrawn: boolean;
  withdrawal?: { record_id: string; tries: number; stopped: boolean };
}

function wantState(row: WantRow, closesAt?: number): string {
  if (row.status === "withdrawn") return t("want-state-closed");
  if (closesAt !== undefined && closesAt <= Math.floor(Date.now() / 1000)) {
    return t("want-state-past-close");
  }
  return t("want-state-open");
}

async function fetchWantClose(intentId: string): Promise<number | undefined> {
  try {
    const got = await call<{ envelope?: string }>("intent.get", { intent_id: intentId });
    if (!got.envelope) return undefined;
    const parsed = JSON.parse(got.envelope) as {
      payload?: { want?: { closes_at_secs?: number } };
    };
    return parsed.payload?.want?.closes_at_secs;
  } catch {
    return undefined;
  }
}

async function fetchPublished(intentId: string): Promise<PublishedToView[]> {
  try {
    const res = await call<{ rows: PublishedToView[] }>("exchange.published-to", {
      intent_id: intentId,
    });
    return res.rows ?? [];
  } catch {
    return [];
  }
}

export async function renderWants(container: HTMLElement, did = ""): Promise<void> {
  void did;
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "wants-screen";
  box.appendChild(text("h2", t("wants-title")));
  box.appendChild(text("p", t("wants-intro"), "wants-intro"));

  const bidsHost = document.createElement("div");
  bidsHost.className = "want-bids-host";
  box.appendChild(bidsHost);

  const editor = buildWantEditor(refresh);
  editor.element.hidden = true;
  const newBtn = text("button", t("wants-new"), "button want-new-button") as HTMLButtonElement;
  newBtn.onclick = () => {
    editor.element.hidden = !editor.element.hidden;
  };
  box.append(newBtn, editor.element);

  const closeOut = text("p", "", "want-close-out");
  box.appendChild(closeOut);
  const firstMatchesHost = document.createElement("div");
  firstMatchesHost.className = "want-first-matches-host";
  box.appendChild(firstMatchesHost);
  const listHost = document.createElement("div");
  listHost.className = "want-list";
  box.appendChild(listHost);

  async function openBids(intentId: string): Promise<void> {
    await renderWantBids(bidsHost, intentId, refresh);
  }

  const reload = refiller(listHost, async (into) => {
    let rows: WantRow[] = [];
    try {
      const res = await call<{ intents: WantRow[] }>("intent.list", { kind: "want" });
      rows = res.intents ?? [];
    } catch (err) {
      into.appendChild(text("p", t("wants-load-failed", { detail: errText(err) })));
      return;
    }
    if (rows.length === 0) {
      into.appendChild(text("p", t("wants-empty"), "wants-empty"));
      return;
    }
    for (const row of rows) {
      into.appendChild(await wantCard(row));
    }
  });

  async function wantCard(row: WantRow): Promise<HTMLElement> {
    const card = document.createElement("div");
    card.className = "want-row";
    card.dataset.intentId = row.intent_id;
    card.dataset.status = row.status;
    card.appendChild(text("span", row.title || row.slug, "want-title"));
    card.appendChild(text("span", row.slug, "want-slug"));
    const closes = await fetchWantClose(row.intent_id);
    card.appendChild(text("span", wantState(row, closes), "want-state"));

    const published = await fetchPublished(row.intent_id);
    if (published.length > 0) {
      card.appendChild(text("h4", t("want-published-heading"), "want-published-heading"));
      const list = document.createElement("div");
      list.className = "want-published-list";
      for (const pub of published) {
        const line = document.createElement("div");
        line.className = "want-published-row";
        line.dataset.address = pub.address;
        line.appendChild(text("span", pub.address, "want-published-address"));
        if (pub.withdrawn) {
          line.appendChild(
            text("span", t("want-published-withdrawn"), "want-published-withdrawn"),
          );
        } else if (pub.withdrawal?.stopped) {
          line.appendChild(
            text("span", t("want-published-stopped"), "want-published-stopped"),
          );
        }
        list.appendChild(line);
      }
      card.appendChild(list);
    }

    const publishHost = document.createElement("div");
    const publishBtn = text(
      "button",
      t("want-publish-button"),
      "button want-publish-button",
    ) as HTMLButtonElement;
    publishBtn.onclick = () => {
      if (publishHost.childElementCount > 0) {
        publishHost.replaceChildren();
        return;
      }
      publishHost.appendChild(buildWantPublish(row.intent_id, reload, firstMatchesHost));
    };
    card.appendChild(publishBtn);
    card.appendChild(publishHost);

    card.appendChild(buildFindOfferings(row.intent_id));

    const bidsBtn = text("button", t("want-bids-button"), "button want-bids-button") as HTMLButtonElement;
    bidsBtn.onclick = () => {
      void openBids(row.intent_id);
    };
    card.appendChild(bidsBtn);

    const closeBtn = text("button", t("want-close-button"), "button want-close-button") as HTMLButtonElement;
    closeBtn.disabled = row.status === "withdrawn";
    closeBtn.onclick = async () => {
      if (!window.confirm(t("want-close-confirm"))) return;
      closeBtn.disabled = true;
      try {
        const res = await call<{
          withdrawn_record_id: string;
          declined: string[];
          pending_declines: number;
          already_closed: boolean;
        }>("transaction.close-want", { intent_id: row.intent_id });
        closeOut.textContent =
          res.pending_declines > 0
            ? t("want-close-pending", { count: String(res.pending_declines) })
            : t("want-close-done");
        await refresh();
      } catch (err) {
        closeOut.textContent = t("want-close-failed", { detail: errText(err) });
        closeBtn.disabled = false;
      }
    };
    card.append(closeBtn);
    return card;
  }

  async function refresh(): Promise<void> {
    await reload();
  }

  await reload();
  container.appendChild(box);
}
