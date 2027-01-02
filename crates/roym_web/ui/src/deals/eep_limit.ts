//! Per-issuer holding limit notice rendered beneath an incoming or authored
//! quote that issues an earnest effort promise to this node.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { currencyMinorExponent, formatMinor, toMinorUnits } from "../money";
import { call } from "../rpc";
import type { CardRow } from "../screens/messages";

interface LimitCheckOutput {
  held_minor: number;
  projected_minor: number;
  limit_minor?: number;
  over: boolean;
}

interface LimitGroup {
  issuerDid: string;
  currency: string;
  addMinor: number;
  returning: Array<{ eep_id: string; version: number }>;
}

function partyDid(role: string, authorDid: string, cpDid: string): string {
  return role === "quote-author" ? authorDid : cpDid;
}

function collectGroups(card: CardRow, myDid: string): LimitGroup[] {
  const data = card.data as Record<string, unknown> | undefined;
  const terms = data?.terms as { currency?: string; commitments?: Array<Record<string, unknown>> } | undefined;
  const currency = typeof terms?.currency === "string" ? terms.currency.trim().toUpperCase() : "";
  const commitments = Array.isArray(terms?.commitments) ? terms.commitments : [];
  if (!currency || commitments.length === 0) return [];

  const authorDid =
    typeof data?.quote_author_did === "string" ? data.quote_author_did : card.issuer ?? "";
  const cpDid = typeof data?.counterparty_did === "string" ? data.counterparty_did : "";
  if (!authorDid || !cpDid) return [];

  const groups = new Map<string, LimitGroup>();
  for (const c of commitments) {
    if (c.kind === "eep-transfer" && typeof c.giver === "string") {
      const giverDid = partyDid(c.giver, authorDid, cpDid);
      const receiverDid = giverDid === authorDid ? cpDid : authorDid;
      if (receiverDid !== myDid) continue;
      const eep = c.eep as { issuer_did?: unknown; face_value_minor?: unknown } | undefined;
      const issuerDid = typeof eep?.issuer_did === "string" ? eep.issuer_did : "";
      if (!issuerDid) continue;
      const face = Number(eep?.face_value_minor ?? c.declared_value_minor ?? 0);
      const existing = groups.get(issuerDid) ?? {
        issuerDid,
        currency,
        addMinor: 0,
        returning: [],
      };
      existing.addMinor += face;
      groups.set(issuerDid, existing);
      continue;
    }
    if (c.kind !== "eep-issue" || typeof c.giver !== "string") continue;
    const giverDid = partyDid(c.giver, authorDid, cpDid);
    const receiverDid = giverDid === authorDid ? cpDid : authorDid;
    if (receiverDid !== myDid) continue;
    const eep = c.eep as { face_value_minor?: unknown } | undefined;
    const face = Number(eep?.face_value_minor ?? c.declared_value_minor ?? 0);
    const existing = groups.get(giverDid) ?? {
      issuerDid: giverDid,
      currency,
      addMinor: 0,
      returning: [],
    };
    existing.addMinor += face;
    groups.set(giverDid, existing);
  }

  for (const c of commitments) {
    if (c.kind !== "eep-return" || typeof c.giver !== "string") continue;
    const giverDid = partyDid(c.giver, authorDid, cpDid);
    const receiverDid = giverDid === authorDid ? cpDid : authorDid;
    if (giverDid !== myDid) continue;
    const target = groups.get(receiverDid);
    const eep = c.eep as { eep_id?: unknown; version?: unknown } | undefined;
    if (target && typeof eep?.eep_id === "string" && typeof eep.version === "number") {
      target.returning.push({ eep_id: eep.eep_id, version: eep.version });
    }
  }
  return [...groups.values()];
}

async function fillGroupNotice(wrap: HTMLElement, group: LimitGroup): Promise<void> {
  const res = await call<LimitCheckOutput>("limit.check", {
    issuer_did: group.issuerDid,
    currency: group.currency,
    add_minor: group.addMinor,
    returning: group.returning,
  });

  const block = document.createElement("div");
  block.className = "quote-limit-group";
  block.appendChild(
    text(
      "p",
      t("quote-limit-projected", { amount: formatMinor(res.projected_minor, group.currency) }),
      "quote-limit-projected",
    ),
  );
  if (res.over && res.limit_minor !== undefined) {
    block.appendChild(
      text(
        "p",
        t("quote-limit-over", { limit: formatMinor(res.limit_minor, group.currency) }),
        "quote-limit-over",
      ),
    );
  }

  const setBtn = text("button", t("quote-limit-set"), "button quote-limit-set-button") as HTMLButtonElement;
  setBtn.onclick = () => {
    if (block.querySelector(".quote-limit-editor")) return;
    const editor = document.createElement("div");
    editor.className = "quote-limit-editor";
    const exp = currencyMinorExponent(group.currency) ?? 2;
    const input = document.createElement("input");
    input.className = "quote-limit-input";
    const saveBtn = text("button", t("wallet-limit-save"), "button quote-limit-save-button") as HTMLButtonElement;
    const errEl = text("p", "", "quote-limit-error");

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
        await call("limit.set", {
          issuer_did: group.issuerDid,
          currency: group.currency,
          max_minor: minor,
        });
        await fillGroupNotice(wrap, group);
      } catch (err) {
        saveBtn.disabled = false;
        errEl.textContent = errText(err);
      }
    };
    editor.append(input, saveBtn, errEl);
    block.appendChild(editor);
  };
  block.appendChild(setBtn);
  wrap.replaceChildren(block);
}

export function eepLimitNotice(card: CardRow, myDid: string): HTMLElement | null {
  if (!myDid) return null;
  const groups = collectGroups(card, myDid);
  if (groups.length === 0) return null;

  const container = document.createElement("div");
  container.className = "quote-limit-notice";
  for (const group of groups) {
    const slot = document.createElement("div");
    container.appendChild(slot);
    void fillGroupNotice(slot, group).catch(() => {
      slot.remove();
    });
  }
  return container;
}
