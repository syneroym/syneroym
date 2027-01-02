//! The transfer words, state lines, warnings, "Ask again" and the wallet's
//! give dialog. Loaded lazily by `slot.ts`.

import { errText, text } from "../dom";
import { formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { viewSlot } from "../reputation/view_slot";
import { call } from "../rpc";
import { openTab } from "../navigation";
import type {
  AgreementTransferInput,
  QuoteTransferInput,
  WalletGiveInput,
} from "./slot";

function reasonWord(reason: string | undefined): string {
  switch (reason) {
    case "double-spend":
      return t("transfer-reason-double-spend");
    case "eep-claimed":
      return t("transfer-reason-eep-claimed");
    case "eep-expired":
      return t("transfer-reason-eep-expired");
    case "eep-not-transferable":
      return t("transfer-reason-eep-not-transferable");
    case "endorsement-ended":
      return t("transfer-reason-endorsement-ended");
    case "version-unknown":
      return t("transfer-reason-version-unknown");
    default:
      return reason ?? "";
  }
}

function warningWord(code: string): string | undefined {
  switch (code) {
    case "issuer-mailbox-none":
      return t("transfer-warning-mailbox");
    case "no-home-exchange":
      return t("transfer-warning-home");
    case "expires-soon":
      return t("transfer-warning-expiry");
    case "revocation-not-good":
      return t("transfer-warning-revocation");
    case "issuer-refused-before":
      return t("transfer-warning-refusals");
    case "issuer-not-contact":
      return t("transfer-warning-contact");
    default:
      return undefined;
  }
}

export function renderQuoteTransfer(host: HTMLElement, input: QuoteTransferInput): void {
  host.replaceChildren();
  host.appendChild(
    text(
      "p",
      t("transfer-quote-line", {
        amount: formatMinor(input.amountMinor, input.currency),
        version: String(input.version),
      }),
      "transfer-quote-line",
    ),
  );
  host.appendChild(
    text(
      "p",
      t("transfer-quote-issuer", { issuer: input.issuer }),
      "transfer-quote-issuer",
    ),
  );
  host.appendChild(text("p", t("eep-sentence-v1"), "transfer-eep-sentence"));
  if (input.result === "good") {
    host.appendChild(
      text("p", t("transfer-quote-signature-checked"), "transfer-signature-checked"),
    );
  } else if (!input.result || input.result === "not-checked") {
    host.appendChild(text("p", t("transfer-quote-waiting"), "transfer-check-not-checked"));
    const again = text(
      "button",
      t("transfer-check-not-checked"),
      "button transfer-check-again",
    ) as HTMLButtonElement;
    again.onclick = async () => {
      again.disabled = true;
      try {
        await call("transaction.sync", { conversation: input.conversation });
        await input.onRefresh?.();
      } catch (err) {
        host.appendChild(text("p", errText(err), "transfer-check-error"));
      } finally {
        again.disabled = false;
      }
    };
    host.appendChild(again);
  } else {
    host.appendChild(
      text(
        "p",
        t("transfer-check-refused", { reason: reasonWord(input.result) }),
        "transfer-check-refused",
      ),
    );
  }
  const warnings = [...(input.warnings ?? [])];
  if (input.hasRefusals) warnings.push("issuer-refused-before");
  for (const code of warnings) {
    const word = warningWord(code);
    if (word) host.appendChild(text("p", word, `transfer-warning transfer-warning-${code}`));
  }
  if (input.issuer) {
    host.appendChild(
      viewSlot({
        subject: input.issuer,
        place: `transfer-quote:${input.commitmentId}`,
      }),
    );
  }
}

export function renderAgreementTransfer(
  host: HTMLElement,
  input: AgreementTransferInput,
): void {
  host.replaceChildren();
  const name = input.otherDid;
  let line: string;
  switch (input.state) {
    case "promised":
      line = t("transfer-state-waiting");
      break;
    case "endorsed":
      line = t("transfer-state-passing", { name });
      break;
    case "reissued":
      line = t("transfer-state-passed", { name, date: formatUtcDate(Math.floor(Date.now() / 1000)) });
      break;
    case "refused":
      line = t("transfer-state-refused-reason", { reason: reasonWord(input.reason) });
      break;
    case "cancelled":
    case "ended-unconfirmed":
      line = input.reason === "await-not-settled" || input.reason === "awaited-not-settled" ||
        input.reason === "transfer-not-done"
        ? t("transfer-state-waiting")
        : t("transfer-state-you-hold");
      break;
    default:
      line = t("transfer-state-waiting");
  }
  host.appendChild(text("p", line, `transfer-state transfer-state-${input.state}`));
  if (input.canAskAgain) {
    const ask = text("button", t("transfer-ask-again"), "button transfer-ask-again") as HTMLButtonElement;
    const status = text("p", "", "transfer-ask-status");
    ask.onclick = async () => {
      ask.disabled = true;
      status.textContent = "";
      try {
        await call("transfer.ask-again", {
          agreement: input.agreement,
          commitment_id: input.commitmentId,
        });
        status.textContent = t("transfer-ask-again-asked");
        await input.onRefresh?.();
      } catch (err) {
        status.textContent = t("transfer-ask-again-failed", { detail: errText(err) });
      } finally {
        ask.disabled = false;
      }
    };
    host.append(ask, status);
  }
}

export function renderWalletGive(
  host: HTMLElement,
  item: WalletGiveInput,
  onRefresh?: () => Promise<void>,
): void {
  host.replaceChildren();
  const open = text(
    "button",
    t("transfer-wallet-give"),
    "button transfer-wallet-give-open",
  ) as HTMLButtonElement;
  open.onclick = () => {
    if (host.querySelector(".transfer-give-dialog")) return;
    const dialog = document.createElement("div");
    dialog.className = "transfer-give-dialog";
    dialog.appendChild(text("h4", t("transfer-dialog-title")));
    const person = document.createElement("input");
    person.className = "transfer-give-person";
    person.placeholder = t("transfer-dialog-person");
    const amount = document.createElement("input");
    amount.className = "transfer-give-amount";
    amount.placeholder = t("transfer-dialog-amount");
    const send = text("button", t("transfer-dialog-send"), "button transfer-give-send") as HTMLButtonElement;
    const close = text("button", t("transfer-dialog-close"), "button transfer-give-close") as HTMLButtonElement;
    const err = text("p", "", "transfer-give-error");
    close.onclick = () => dialog.remove();
    send.onclick = async () => {
      err.textContent = "";
      const did = person.value.trim();
      if (!did) return;
      send.disabled = true;
      try {
        const res = await call<{ conversation_id: string }>("conversation.open", { address: did });
        dialog.remove();
        await openTab("messages", { conversationId: res.conversation_id });
        await onRefresh?.();
      } catch (e) {
        err.textContent = t("transfer-dialog-failed", { detail: errText(e) });
        send.disabled = false;
      }
    };
    dialog.append(person, amount, send, close, err);
    host.appendChild(dialog);
  };
  host.appendChild(open);
  void item;
}
