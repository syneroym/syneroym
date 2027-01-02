//! The wallet screen: the EEPs this node holds and the ones it issued.

import { errText, labelled, text } from "../dom";
import { timeElement } from "../i18n/format";
import { codeWord, messageId, t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { call } from "../rpc";
import { transferGiveButton } from "../transfer/slot";
import { renderDemandSections } from "./wallet/demands";
import { renderLimits, renderStatedTotal } from "./wallet/limits";
import { type IssuerChoice, holdingsPanel, splitPanel } from "./wallet/requests";

export interface EepListItem {
  eep_id: string;
  role: string;
  version: number;
  state: string;
  status: string;
  issuer_did: string;
  holder_did: string;
  currency: string;
  face_value_minor: number;
  expires_at_secs: number;
  transferable: boolean;
  record_id: string;
  cause?: string;
  revocation: string;
  issuer_mailbox?: string;
  /// The issuer's obligation address, where a holdings request goes.
  issuer_address?: string;
  /// Two issuer-signed versions share this EEP id and version.
  fork?: boolean;
}

export interface EepList {
  issued?: EepListItem[];
  held?: EepListItem[];
}

interface EepVersionView {
  version: number;
  status: string;
  revocation: string;
  revocation_reason?: string;
}

interface EepGet {
  eep_id: string;
  state: string;
  latest: EepVersionView;
}

const STATE_WORDS = new Map<string, string>([
  ["live", messageId("eep-state-live")],
  ["claimed", messageId("eep-state-claimed")],
  ["passing", messageId("eep-state-passing")],
  ["expired", messageId("eep-state-expired")],
  ["closed", messageId("eep-state-closed")],
]);

function renderDetail(item: EepListItem): HTMLElement {
  const detail = document.createElement("div");
  detail.className = "wallet-eep-detail";
  // `eep.get` reads the revocation anchors, so the wallet reads them only
  // for the one EEP a person opens, never for the whole list.
  call<EepGet>("eep.get", { eep_id: item.eep_id })
    .then((view) => {
      detail.appendChild(text("p", codeWord(STATE_WORDS, view.state), "wallet-eep-state"));
      if (view.latest.revocation === "revoked") {
        detail.appendChild(
          text(
            "p",
            t("eep-revocation-revoked", { reason: view.latest.revocation_reason ?? "" }),
            "wallet-eep-revocation",
          ),
        );
      } else if (view.latest.revocation !== "good") {
        detail.appendChild(
          text("p", t("eep-revocation-not-checked"), "wallet-eep-revocation"),
        );
      }
    })
    .catch((err) => {
      detail.appendChild(text("p", errText(err), "wallet-error"));
    });
  return detail;
}

function renderItem(item: EepListItem): HTMLElement {
  const row = document.createElement("div");
  row.className = `wallet-eep wallet-eep-${item.eep_id}`;

  row.appendChild(text("p", t("eep-sentence-v1"), "wallet-eep-sentence"));
  row.appendChild(
    text(
      "p",
      t("eep-face-value", {
        amount: formatMinor(item.face_value_minor, item.currency),
      }),
      "wallet-eep-value",
    ),
  );

  const expiry = document.createElement("p");
  expiry.className = "wallet-eep-expiry";
  labelled(expiry, t("eep-expiry-label"), timeElement(item.expires_at_secs));
  row.appendChild(expiry);

  row.appendChild(text("p", codeWord(STATE_WORDS, item.state), "wallet-eep-state"));

  if (item.cause === "reinstated") {
    row.appendChild(
      text(
        "p",
        item.role === "holder"
          ? t("wallet-eep-cause-given-back-to-you")
          : t("wallet-eep-cause-given-back"),
        "wallet-eep-cause",
      ),
    );
  } else if (item.cause === "transferred") {
    row.appendChild(text("p", t("transfer-wallet-passed"), "wallet-eep-cause"));
  } else if (item.cause === "returned") {
    row.appendChild(text("p", t("wallet-eep-cause-returned"), "wallet-eep-cause"));
  } else if (item.cause === "split") {
    row.appendChild(text("p", t("eep-cause-split"), "wallet-eep-cause"));
  } else if (item.cause === "split-part") {
    row.appendChild(text("p", t("eep-cause-split-part"), "wallet-eep-cause"));
  }

  if (item.fork) {
    row.appendChild(text("p", t("wallet-eep-fork"), "wallet-eep-fork"));
  }

  if (!item.transferable) {
    row.appendChild(text("p", t("eep-not-transferable"), "wallet-eep-not-transferable"));
  }

  if (item.revocation !== "good") {
    row.appendChild(text("p", t("eep-revocation-not-checked"), "wallet-eep-revocation"));
  }

  if (item.issuer_mailbox === "none") {
    row.appendChild(text("p", t("eep-no-mailbox-warning"), "wallet-eep-no-mailbox"));
  }

  if (item.role === "holder") {
    row.appendChild(text("p", t("demand-hint-open-offering"), "wallet-eep-redeem-hint"));
    if (item.state === "live") splitPanel(item, row);
    if (item.state === "live") {
      transferGiveButton(row, item);
    }
  }

  const open = text("button", t("eep-wallet-open"), "button wallet-eep-open") as HTMLButtonElement;
  let detail: HTMLElement | undefined;
  open.onclick = () => {
    if (detail === undefined) {
      detail = renderDetail(item);
      row.appendChild(detail);
      return;
    }
    detail.style.display = detail.style.display === "none" ? "block" : "none";
  };
  row.appendChild(open);

  return row;
}

function renderList(
  container: HTMLElement,
  title: string,
  items: EepListItem[],
  className: string,
): void {  container.appendChild(text("h3", title));
  const list = document.createElement("div");
  list.className = className;
  if (items.length === 0) {
    list.appendChild(text("p", t("eep-wallet-empty"), "wallet-empty"));
  }
  for (const item of items) list.appendChild(renderItem(item));
  container.appendChild(list);
}

/// One choice per issuer this node holds a live promise from. An issuer
/// whose address this node never kept cannot be asked; the held version
/// carries it, so a holder with any version left can ask.
function heldIssuers(held: EepListItem[]): IssuerChoice[] {
  const out = new Map<string, IssuerChoice>();
  for (const item of held) {
    if (!item.issuer_address) continue;
    if (!out.has(item.issuer_did)) {
      out.set(item.issuer_did, {
        issuer_did: item.issuer_did,
        issuer_address: item.issuer_address,
      });
    }
  }
  return [...out.values()];
}

export async function renderWallet(container: HTMLElement): Promise<void> {
  container.replaceChildren();
  const screen = document.createElement("div");
  screen.className = "wallet-screen";
  screen.appendChild(text("h2", t("eep-wallet-title")));
  container.appendChild(screen);

  let data: EepList;
  try {
    data = await call<EepList>("eep.list");
  } catch (err) {
    screen.appendChild(text("p", errText(err), "wallet-error"));
    return;
  }

  const held = data.held ?? [];
  renderList(screen, t("eep-wallet-held"), held, "wallet-held");
  const stated = document.createElement("div");
  screen.appendChild(stated);
  await renderStatedTotal(stated);
  renderList(screen, t("eep-wallet-issued"), data.issued ?? [], "wallet-issued");

  const limits = document.createElement("div");
  screen.appendChild(limits);
  await renderLimits(limits, held);

  const issuers = heldIssuers(held);
  if (issuers.length > 0) {
    const ask = document.createElement("div");
    ask.className = "wallet-holdings";
    holdingsPanel(issuers, ask);
    screen.appendChild(ask);
  }

  const demands = document.createElement("div");
  demands.className = "wallet-demands";
  screen.appendChild(demands);
  await renderDemandSections(demands);
}
