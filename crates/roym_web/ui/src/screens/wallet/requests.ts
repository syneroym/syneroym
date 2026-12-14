// The wallet's actions that change what a person holds: asking the issuer
// to split one live promise, and asking an issuer again for the promises
// this node should hold.

import { errText, field, text } from "../../dom";
import { t } from "../../i18n/i18n";
import { currencyMinorExponent, formatMinor, minorToDecimal, toMinorUnits } from "../../money";
import { call } from "../../rpc";

/// The most parts a split may name, and the fewest.
const MAX_PARTS = 16;
const MIN_PARTS = 2;

export interface SplitItem {
  eep_id: string;
  version: number;
  currency: string;
  face_value_minor: number;
}

export interface IssuerChoice {
  issuer_did: string;
  issuer_address: string;
}

/// Two equal parts, with the last one taking the rounding remainder so the
/// parts always add up to the face value exactly.
function equalParts(face: number, exponent: number, count: number): string[] {
  const each = Math.floor(face / count);
  const out: string[] = [];
  for (let i = 0; i < count; i += 1) {
    const minor = i === count - 1 ? face - each * (count - 1) : each;
    out.push(minorToDecimal(minor, exponent));
  }
  return out;
}

function partInput(value = ""): HTMLInputElement {
  const one = document.createElement("input");
  one.className = "wallet-eep-split-part-input";
  one.value = value;
  return one;
}

/// Reads the part inputs as minor units. A part that does not parse throws
/// the money error, so the caller shows that instead of sending.
function readParts(inputs: HTMLInputElement[], exponent: number): number[] {
  const out: number[] = [];
  for (const one of inputs) out.push(toMinorUnits(one.value, exponent) ?? 0);
  return out;
}

function splitError(parts: number[], face: number, currency: string): string | undefined {
  if (parts.length < MIN_PARTS || parts.length > MAX_PARTS) {
    return t("wallet-eep-split-count", { min: String(MIN_PARTS), max: String(MAX_PARTS) });
  }
  if (parts.some((part) => part <= 0)) {
    return t("wallet-eep-split-count", { min: String(MIN_PARTS), max: String(MAX_PARTS) });
  }
  const sum = parts.reduce((total, part) => total + part, 0);
  if (sum !== face) {
    return t("wallet-eep-split-sum-mismatch", { amount: formatMinor(face, currency) });
  }
  return undefined;
}

/// Opens the split form in place: one amount per part, adding up to the
/// promise's face value. The issuer still checks every rule.
export function splitPanel(item: SplitItem, anchor: HTMLElement): void {
  const panel = document.createElement("div");
  panel.className = "wallet-eep-split-panel";
  panel.style.display = "none";
  const exponent = currencyMinorExponent(item.currency) ?? 2;
  const inputs = equalParts(item.face_value_minor, exponent, MIN_PARTS).map(partInput);
  const list = document.createElement("div");
  list.className = "wallet-eep-split-parts";

  const drawParts = (): void => {
    list.replaceChildren();
    inputs.forEach((one, index) => {
      list.appendChild(field(t("wallet-eep-split-part", { n: String(index + 1) }), one));
    });
  };
  drawParts();

  const add = text(
    "button",
    t("wallet-eep-split-add"),
    "button wallet-eep-split-add",
  ) as HTMLButtonElement;
  add.onclick = () => {
    if (inputs.length >= MAX_PARTS) return;
    inputs.push(partInput());
    drawParts();
  };

  const error = text("p", "", "wallet-error");
  const done = text("p", "", "wallet-eep-split-asked");
  const send = text(
    "button",
    t("wallet-eep-split-send"),
    "button wallet-eep-split-send",
  ) as HTMLButtonElement;
  send.onclick = async () => {
    error.textContent = "";
    let parts: number[];
    try {
      parts = readParts(inputs, exponent);
    } catch (err) {
      error.textContent = errText(err);
      return;
    }
    const problem = splitError(parts, item.face_value_minor, item.currency);
    if (problem !== undefined) {
      error.textContent = problem;
      return;
    }
    send.disabled = true;
    try {
      await call("split.request", { eep_id: item.eep_id, version: item.version, parts });
      done.textContent = t("wallet-eep-split-asked");
    } catch (err) {
      error.textContent = t("wallet-eep-split-failed", { detail: errText(err) });
    } finally {
      send.disabled = false;
    }
  };
  panel.append(list, add, send, error, done);

  const open = text(
    "button",
    t("wallet-eep-split"),
    "button wallet-eep-split-open",
  ) as HTMLButtonElement;
  open.onclick = () => {
    panel.style.display = panel.style.display === "none" ? "block" : "none";
  };
  anchor.append(open, panel);
}

/// The tail of a `did:key` is what a person can tell apart; the whole DID
/// says nothing more in a button.
function issuerTail(issuer: string): string {
  return issuer.replace(/^did:key:/, "").slice(-8);
}

/// Draws "Ask for my promises again": one choice per issuer this node holds
/// a promise from. A lost promise comes back from that issuer's node.
export function holdingsPanel(issuers: IssuerChoice[], anchor: HTMLElement): void {
  if (issuers.length === 0) return;
  const panel = document.createElement("div");
  panel.className = "wallet-holdings-panel";
  panel.style.display = "none";
  panel.appendChild(text("h4", t("wallet-holdings-title")));
  const error = text("p", "", "wallet-error");
  const done = text("p", "", "wallet-holdings-asked");

  for (const issuer of issuers) {
    const tail = issuerTail(issuer.issuer_did);
    const ask = text(
      "button",
      t("wallet-holdings-issuer", { issuer: tail }),
      "button wallet-holdings-ask-one",
    ) as HTMLButtonElement;
    ask.onclick = async () => {
      ask.disabled = true;
      try {
        await call("holdings.request", {
          issuer_did: issuer.issuer_did,
          issuer_address: issuer.issuer_address,
        });
        done.textContent = t("wallet-holdings-asked", { issuer: tail });
      } catch (err) {
        error.textContent = t("wallet-holdings-failed", { detail: errText(err) });
        ask.disabled = false;
      }
    };
    panel.appendChild(ask);
  }
  panel.append(error, done);

  const open = text(
    "button",
    t("wallet-holdings-ask"),
    "button wallet-holdings-open",
  ) as HTMLButtonElement;
  open.onclick = () => {
    panel.style.display = panel.style.display === "none" ? "block" : "none";
  };
  anchor.append(open, panel);
}
