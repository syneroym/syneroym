//! Renders the available EEP positions and events section on the statement screen.

import { text } from "../dom";
import { codeWord, messageId, t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { formatLocalIso } from "./statement";

export interface StatementEepPosition {
  eep_id: string;
  version: number;
  role: "issuer" | "holder";
  issuer_did: string;
  holder_did: string;
  currency: string;
  face_value_minor: number | bigint;
  expires_at_secs: number;
  record_id: string;
}

export interface StatementEepEvent {
  occurred_at_secs: number;
  event: string;
  role: "issuer" | "holder";
  eep_id: string;
  version: number;
  counterparty_did: string;
  currency: string;
  face_value_minor: number | bigint;
  agreement?: string;
  records: string[];
}

export interface AvailableStatementEeps {
  status: "available";
  outstanding_at_start: StatementEepPosition[];
  outstanding_at_end: StatementEepPosition[];
  events: StatementEepEvent[];
}

const EVENT_KEYS = new Map<string, string>([
  ["eep-reinstated", messageId("wallet-eep-cause-given-back")],
  ["eep-split", messageId("eep-cause-split")],
  ["eep-split-part", messageId("eep-cause-split-part")],
  ["eep-expired", messageId("eep-state-expired")],
  ["eep-forked", messageId("wallet-eep-fork")],
  ["eep-caught-up", messageId("statement-eep-caught-up")],
  ["eep-conflict", messageId("statement-eep-conflict")],
]);

function renderPositionList(
  heading: string,
  positions: StatementEepPosition[],
  nameMap: Map<string, string>,
  className: string,
): HTMLElement {
  const block = document.createElement("div");
  block.className = className;
  block.appendChild(text("h4", heading));
  if (positions.length === 0) {
    block.appendChild(text("p", t("eep-wallet-empty"), "statement-eep-empty"));
    return block;
  }
  for (const pos of positions) {
    const row = document.createElement("div");
    row.className = "statement-eep-position-row";
    const roleLabel = pos.role === "holder" ? t("eep-wallet-held") : t("eep-wallet-issued");
    const cpDid = pos.role === "holder" ? pos.issuer_did : pos.holder_did;
    const cpText = nameMap.get(cpDid) || cpDid;
    row.append(
      text("span", roleLabel, "statement-eep-role"),
      text("span", cpText, "statement-eep-counterparty"),
      text("span", formatMinor(pos.face_value_minor, pos.currency), "statement-eep-value"),
      text("span", formatLocalIso(pos.expires_at_secs), "statement-eep-expiry"),
    );
    block.appendChild(row);
  }
  return block;
}

export function renderStatementEepAvailable(
  section: AvailableStatementEeps,
  nameMap: Map<string, string>,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "statement-eep-available";
  wrap.appendChild(
    renderPositionList(
      t("statement-eep-at-start"),
      section.outstanding_at_start ?? [],
      nameMap,
      "statement-eep-start",
    ),
  );
  wrap.appendChild(
    renderPositionList(
      t("statement-eep-at-end"),
      section.outstanding_at_end ?? [],
      nameMap,
      "statement-eep-end",
    ),
  );

  const events = section.events ?? [];
  if (events.length > 0) {
    const list = document.createElement("div");
    list.className = "statement-eep-events";
    for (const ev of events) {
      const row = document.createElement("div");
      row.className = "statement-eep-event-row";
      const eventWord = codeWord(EVENT_KEYS, ev.event);
      row.append(
        text("span", formatLocalIso(ev.occurred_at_secs), "statement-eep-event-date"),
        text("span", eventWord, "statement-eep-event-name"),
        text("span", formatMinor(ev.face_value_minor, ev.currency), "statement-eep-event-value"),
      );
      list.appendChild(row);
    }
    wrap.appendChild(list);
  }
  return wrap;
}
