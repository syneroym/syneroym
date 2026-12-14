//! The wallet screen: the EEPs this node holds and the ones it issued.

import { errText, labelled, text } from "../dom";
import { timeElement } from "../i18n/format";
import { codeWord, messageId, t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { call } from "../rpc";
import { renderDemandSections } from "./wallet/demands";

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
  } else if (item.cause === "returned") {
    row.appendChild(text("p", t("wallet-eep-cause-returned"), "wallet-eep-cause"));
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
): void {
  container.appendChild(text("h3", title));
  const list = document.createElement("div");
  list.className = className;
  if (items.length === 0) {
    list.appendChild(text("p", t("eep-wallet-empty"), "wallet-empty"));
  }
  for (const item of items) list.appendChild(renderItem(item));
  container.appendChild(list);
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

  renderList(screen, t("eep-wallet-held"), data.held ?? [], "wallet-held");
  renderList(screen, t("eep-wallet-issued"), data.issued ?? [], "wallet-issued");

  const demands = document.createElement("div");
  demands.className = "wallet-demands";
  screen.appendChild(demands);
  await renderDemandSections(demands);
}
