import { HubError } from "./hub-error";
import { codeWord, lookupText, messageId, t } from "./i18n/i18n";
import { RpcError, refusalCode } from "./rpc";

/// A stranger's exchange label, listing text or error string is only ever
/// a text node -- never markup, never a URL turned into a link.
export function text(tag: string, value: string, className?: string): HTMLElement {
  const el = document.createElement(tag);
  el.textContent = value;
  if (className) el.className = className;
  return el;
}

/// Message id for each JSON-RPC code a Roym service or the `web` proxy
/// answers with. Any other code uses `error-service`. A `Map`, so a code
/// from another node can never hit an inherited property.
const ERROR_MESSAGES = new Map<number, string>([
  [-32001, messageId("error-service-unavailable")],
  [-32002, messageId("error-service-timeout")],
  [-32003, messageId("error-permission")],
  [-32004, messageId("error-quota")],
  [-32020, messageId("error-translation")],
  [-32010, messageId("error-not-signed-in")],
  [-32011, messageId("error-not-owner")],
  [-32012, messageId("error-no-owner")],
  [-32013, messageId("error-not-local")],
  [-32601, messageId("error-method-not-found")],
  [-32602, messageId("error-invalid-input")],
  [-32603, messageId("error-internal")],
]);

/// A domain refusal of the EEP rules travels as the message of a
/// `-32602` answer. The code is the whole answer, so each one gets a full
/// sentence here.
const EEP_REFUSALS = new Map<string, string>([
  ["no-active-offering", messageId("eep-error-no-active-offering")],
  ["currency-not-offered", messageId("eep-error-currency-not-offered")],
  ["eep-terms-mismatch", messageId("eep-error-terms-mismatch")],
  ["eep-not-held", messageId("eep-error-not-held")],
  ["eep-return-to-counterparty", messageId("eep-error-return-to-counterparty")],
  ["eep-claimed", messageId("eep-error-claimed")],
  ["eep-expired", messageId("eep-error-expired")],
  ["eep-closed", messageId("eep-error-closed")],
  ["version-superseded", messageId("eep-error-version-superseded")],
  ["not-holder", messageId("eep-error-not-holder")],
  ["eep-unknown", messageId("eep-error-unknown")],
  ["demand-open", messageId("demand-error-open")],
  ["demand-answered", messageId("demand-error-answered")],
  ["offering-invalid", messageId("demand-error-offering-invalid")],
  ["variant-unknown", messageId("demand-error-variant-unknown")],
  ["answers-missing", messageId("demand-error-answers-missing")],
  ["decline-cap", messageId("demand-error-decline-cap")],
]);

/// Refusals of `exchange.set-settings` that name a listed authority. The
/// service gives the word in `data.code`.
const AUTHORITY_REFUSALS = new Map<string, string>([
  ["authority-unreachable", messageId("synorg-refusal-authority-unreachable")],
  ["issuer-mismatch", messageId("synorg-refusal-issuer-mismatch")],
  ["duplicate-authority", messageId("synorg-refusal-duplicate-authority")],
  ["not-own-authority", messageId("synorg-refusal-not-own-authority")],
]);

function dataText(err: RpcError, key: string): string {
  const data = err.data;
  if (typeof data === "object" && data !== null && key in data) {
    return String((data as Record<string, unknown>)[key]);
  }
  return "";
}

function rpcErrorText(err: RpcError): string {
  // Codes go in as strings: a number argument would print as `-32,602`.
  const args = { detail: err.message, code: String(err.code) };
  if (err.code > 0) return t("error-http", args);
  if (err.code === 0) return t("error-network", args);
  if (err.code === -32602) {
    if (err.message === "reserve-failed") {
      const reason =
        typeof err.data === "object" && err.data !== null && "reason" in err.data
          ? String(err.data.reason)
          : "";
      const known = lookupText(EEP_REFUSALS, reason, args);
      if (known !== undefined) return known;
    }
    const known = lookupText(EEP_REFUSALS, err.message, args);
    if (known !== undefined) return known;
    const code = refusalCode(err);
    if (code !== undefined) {
      const authority = lookupText(AUTHORITY_REFUSALS, code, {
        ...args,
        address: dataText(err, "address"),
        reason: dataText(err, "reason"),
      });
      if (authority !== undefined) return authority;
    }
  }
  return lookupText(ERROR_MESSAGES, err.code, args) ?? t("error-service", args);
}

/// The text to show for a failure, in the Hub language. The service's own
/// English text is only a `$detail` inside the Hub's message. A `HubError`
/// is shown as it is; any other failure (a browser error, a thrown string)
/// is a `$detail` inside the Hub's own sentence.
export function errText(err: unknown): string {
  if (err instanceof RpcError) return rpcErrorText(err);
  if (err instanceof HubError) return err.message;
  const detail = err instanceof Error ? err.message : String(err);
  return t("error-unexpected", { detail });
}

/// A label, one space, then the value nodes. Fluent removes a space at the
/// end of a message, so the space between a label and its value is added
/// here and not in the string catalog. `label` is the translated text, so
/// each `t()` call keeps a literal id at the call site.
export function labelled(parent: HTMLElement, label: string, ...nodes: (Node | string)[]): void {
  const span = document.createElement("span");
  span.textContent = label;
  parent.append(span, " ", ...nodes);
}

export function field(labelText: string, control: HTMLElement): HTMLElement {
  const label = document.createElement("label");
  label.className = "field";
  label.appendChild(text("span", labelText));
  label.appendChild(control);
  return label;
}

export function input(placeholder: string, value = ""): HTMLInputElement {
  const el = document.createElement("input");
  el.placeholder = placeholder;
  el.value = value;
  return el;
}

/// A `<select>` of `[value, label]` pairs. The value is the code; the label
/// is the text the person reads.
export function select(options: Array<[string, string]>, value?: string): HTMLSelectElement {
  const el = document.createElement("select");
  for (const [optValue, optLabel] of options) {
    const o = document.createElement("option");
    o.value = optValue;
    o.textContent = optLabel;
    el.appendChild(o);
  }
  if (value) el.value = value;
  return el;
}

/// The options for `codes`, each shown as the word of `table`.
export function codeOptions(table: Map<string, string>, codes: string[]): Array<[string, string]> {
  return codes.map((code): [string, string] => [code, codeWord(table, code)]);
}

export function checkbox(labelText: string, checked = false): { wrap: HTMLElement; box: HTMLInputElement } {
  const wrap = document.createElement("label");
  wrap.className = "checkbox-field";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = checked;
  wrap.append(box, text("span", labelText));
  return { wrap, box };
}

/// Returns a function that refills `host` from the node. The content is
/// built off the page and swapped in only when no newer run has started
/// meanwhile, so two overlapping runs (a double click, or a reload that
/// follows an action) can never leave two copies of the rows. A run that
/// was replaced draws nothing and resolves to `undefined`; otherwise it
/// resolves to whatever `fill` returned.
///
/// `canSwap` is asked once, just before the swap, for the run that is still
/// the newest. When it says no, the run draws nothing and resolves to
/// `undefined`. It lets the host keep what the person is doing in it while
/// the run was waiting for the node.
export function refiller<A extends unknown[], T>(
  host: Element,
  fill: (into: DocumentFragment, ...args: A) => Promise<T>,
  canSwap: () => boolean = () => true,
): (...args: A) => Promise<T | undefined> {
  let newest = 0;
  return async (...args) => {
    const mine = ++newest;
    const into = document.createDocumentFragment();
    const result = await fill(into, ...args);
    if (mine !== newest || !canSwap()) return undefined;
    host.replaceChildren(into);
    return result;
  };
}
