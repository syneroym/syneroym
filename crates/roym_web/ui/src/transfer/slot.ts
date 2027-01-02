//! Small lazy-entry points for the transfer UI. The words and the panel load
//! in their own chunk, as the reputation view does.

import { loadTransferTexts } from "../i18n/i18n";

export interface QuoteTransferInput {
  conversation: string;
  commitmentId: string;
  issuer: string;
  amountMinor: number;
  currency: string;
  version: number;
  expiresAtSecs?: number;
  result?: string;
  warnings?: string[];
  sender?: string;
  hasRefusals?: boolean;
  onRefresh?: () => Promise<void>;
}

export interface AgreementTransferInput {
  agreement: string;
  commitmentId: string;
  state: string;
  reason?: string;
  role?: string;
  otherDid: string;
  canAskAgain: boolean;
  onRefresh?: () => Promise<void>;
}

export interface WalletGiveInput {
  eep_id: string;
  version: number;
  issuer_did: string;
  currency: string;
  face_value_minor: number;
  expires_at_secs: number;
  transferable: boolean;
}

function loadPanel<T>(host: HTMLElement, run: (panel: typeof import("./panel")) => T): void {
  void Promise.all([import("./panel"), loadTransferTexts()])
    .then(([panel]) => {
      if (host.isConnected) run(panel);
    })
    .catch((err: unknown) => {
      host.dataset.transferError = String(err);
    });
}

export function transferQuoteSlot(input: QuoteTransferInput): HTMLElement {
  const host = document.createElement("div");
  host.className = "transfer-slot transfer-quote-slot";
  loadPanel(host, (panel) => panel.renderQuoteTransfer(host, input));
  return host;
}

export function transferAgreementSlot(input: AgreementTransferInput): HTMLElement {
  const host = document.createElement("div");
  host.className = "transfer-slot transfer-agreement-slot";
  loadPanel(host, (panel) => panel.renderAgreementTransfer(host, input));
  return host;
}

export function transferGiveButton(
  anchor: HTMLElement,
  item: WalletGiveInput,
  onRefresh?: () => Promise<void>,
): HTMLElement | null {
  if (!item.transferable) return null;
  const host = document.createElement("span");
  host.className = "transfer-give-slot";
  anchor.appendChild(host);
  loadPanel(host, (panel) => panel.renderWalletGive(host, item, onRefresh));
  return host;
}
