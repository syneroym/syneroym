//! Wallet sections for issuer stated totals and per-issuer holding limits.

import { errText, text } from "../../dom";
import { t } from "../../i18n/i18n";
import { currencyMinorExponent, formatMinor, minorToDecimal, toMinorUnits } from "../../money";
import { call } from "../../rpc";
import type { EepListItem } from "../wallet";

export interface OutstandingTotal {
  currency: string;
  count: number;
  total_minor: number;
}

export interface OutstandingOutput {
  totals: OutstandingTotal[];
}

export interface LimitItem {
  issuer_did: string;
  currency: string;
  max_minor: number;
  held_minor: number;
}

export interface LimitListOutput {
  limits: LimitItem[];
}

export async function renderStatedTotal(container: HTMLElement): Promise<void> {
  let out: OutstandingOutput;
  try {
    out = await call<OutstandingOutput>("obligation.outstanding");
  } catch {
    return;
  }
  const totals = out.totals ?? [];
  if (totals.length === 0) return;

  const box = document.createElement("div");
  box.className = "wallet-stated-totals";
  for (const item of totals) {
    box.appendChild(
      text(
        "p",
        t("wallet-eep-stated-total", {
          count: String(item.count),
          amount: formatMinor(item.total_minor, item.currency),
        }),
        "wallet-stated-total-line",
      ),
    );
  }
  container.replaceChildren(box);
}

function attachLimitEditor(
  row: HTMLElement,
  issuerDid: string,
  currency: string,
  initialMinor: number | undefined,
  onSaved: () => Promise<void>,
): void {
  if (row.querySelector(".wallet-limit-editor")) return;
  const editor = document.createElement("div");
  editor.className = "wallet-limit-editor";
  const exp = currencyMinorExponent(currency) ?? 2;
  const input = document.createElement("input");
  input.className = "wallet-limit-input";
  input.value = initialMinor !== undefined ? minorToDecimal(initialMinor, exp) : "";
  const saveBtn = text("button", t("wallet-limit-save"), "button wallet-limit-save") as HTMLButtonElement;
  const errEl = text("p", "", "wallet-limit-error");

  saveBtn.onclick = async () => {
    errEl.textContent = "";
    let minor: number | undefined;
    try {
      minor = toMinorUnits(input.value, exp);
    } catch (err) {
      errEl.textContent = errText(err);
      return;
    }
    if (minor === undefined || minor <= 0) {
      errEl.textContent = t("wallet-limit-invalid");
      return;
    }
    saveBtn.disabled = true;
    try {
      await call("limit.set", { issuer_did: issuerDid, currency, max_minor: minor });
      await onSaved();
    } catch (err) {
      saveBtn.disabled = false;
      errEl.textContent = errText(err);
    }
  };

  editor.append(input, saveBtn, errEl);
  row.appendChild(editor);
}

function uniqueUnconfigured(held: EepListItem[], limits: LimitItem[]): Array<{ issuer_did: string; currency: string }> {
  const seen = new Set(limits.map((l) => `${l.issuer_did}\0${l.currency}`));
  const out: Array<{ issuer_did: string; currency: string }> = [];
  for (const item of held) {
    const key = `${item.issuer_did}\0${item.currency}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ issuer_did: item.issuer_did, currency: item.currency });
  }
  return out;
}

export async function renderLimits(container: HTMLElement, held: EepListItem[]): Promise<void> {
  let out: LimitListOutput;
  try {
    out = await call<LimitListOutput>("limit.list");
  } catch {
    return;
  }
  const limits = out.limits ?? [];
  const unconfigured = uniqueUnconfigured(held, limits);
  container.replaceChildren();
  if (limits.length === 0 && unconfigured.length === 0) return;

  const refresh = () => renderLimits(container, held);
  const box = document.createElement("div");
  box.className = "wallet-limits";
  box.appendChild(text("h3", t("wallet-limits-title")));

  for (const item of limits) {
    const row = document.createElement("div");
    row.className = "wallet-limit-row";
    row.appendChild(
      text(
        "span",
        t("wallet-limit-row", {
          issuer: item.issuer_did,
          held: formatMinor(item.held_minor, item.currency),
          limit: formatMinor(item.max_minor, item.currency),
        }),
        "wallet-limit-text",
      ),
    );
    const changeBtn = text("button", t("wallet-limit-change"), "button wallet-limit-change") as HTMLButtonElement;
    changeBtn.onclick = () => attachLimitEditor(row, item.issuer_did, item.currency, item.max_minor, refresh);
    const removeBtn = text("button", t("wallet-limit-remove"), "button wallet-limit-remove") as HTMLButtonElement;
    removeBtn.onclick = async () => {
      removeBtn.disabled = true;
      try {
        await call("limit.set", { issuer_did: item.issuer_did, currency: item.currency, max_minor: null });
        await refresh();
      } catch (err) {
        removeBtn.disabled = false;
        row.appendChild(text("p", errText(err), "wallet-limit-error"));
      }
    };
    row.append(changeBtn, removeBtn);
    box.appendChild(row);
  }

  for (const pair of unconfigured) {
    const row = document.createElement("div");
    row.className = "wallet-limit-unconfigured-row";
    row.appendChild(
      text("span", t("wallet-limit-none", { issuer: pair.issuer_did, currency: pair.currency }), "wallet-limit-text"),
    );
    const addBtn = text("button", t("wallet-limit-add"), "button wallet-limit-add") as HTMLButtonElement;
    addBtn.onclick = () => attachLimitEditor(row, pair.issuer_did, pair.currency, undefined, refresh);
    row.appendChild(addBtn);
    box.appendChild(row);
  }

  container.appendChild(box);
}
