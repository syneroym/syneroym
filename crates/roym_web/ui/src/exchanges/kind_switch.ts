// The Offerings / Wants switch of the Exchanges tab.

import { text } from "../dom";
import { t } from "../i18n/i18n";

export type ExchangeKind = "offer" | "want";

export interface KindSwitch {
  element: HTMLElement;
  kind: () => ExchangeKind;
  setKind: (kind: ExchangeKind) => void;
}

export interface SearchKindSwitch {
  element: HTMLElement;
  kind: () => ExchangeKind;
}

export function buildSearchKindSwitch(
  onChange: (kind: ExchangeKind) => void,
): SearchKindSwitch {
  let current: ExchangeKind = "offer";
  const control = buildKindSwitch(current, (next) => {
    current = next;
    onChange(next);
  });
  return { element: control.element, kind: () => current };
}

export function buildKindSwitch(
  initial: ExchangeKind,
  onChange: (kind: ExchangeKind) => void,
): KindSwitch {
  let current = initial;
  const wrap = document.createElement("div");
  wrap.className = "exchange-kind-switch";
  const buttons: Array<[ExchangeKind, HTMLButtonElement]> = [];
  const sync = () => {
    for (const [kind, btn] of buttons) {
      btn.classList.toggle("active", kind === current);
      btn.setAttribute("aria-pressed", String(kind === current));
    }
  };
  for (const [kind, label] of [
    ["offer", t("exchanges-kind-offerings")],
    ["want", t("exchanges-kind-wants")],
  ] as Array<[ExchangeKind, string]>) {
    const btn = text("button", label, "button exchange-kind-option") as HTMLButtonElement;
    btn.type = "button";
    btn.dataset.kind = kind;
    btn.onclick = () => {
      if (current === kind) return;
      current = kind;
      sync();
      onChange(kind);
    };
    buttons.push([kind, btn]);
    wrap.appendChild(btn);
  }
  sync();
  return {
    element: wrap,
    kind: () => current,
    setKind(kind: ExchangeKind) {
      current = kind;
      sync();
    },
  };
}
