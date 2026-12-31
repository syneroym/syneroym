// Who signed a card that somebody showed in a chat. A card can be signed by
// anyone, so the Hub names the signer and does not call them the sender.

import { readContactNames } from "../contacts/names";
import type { CardRow } from "../screens/messages";
import { text } from "../dom";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";

/// What can be said about who sent a shown card: nothing, or that the chat
/// shows another person.
export type Sender = "unchecked" | "another";

/// The node compares a card only with what the chat holds when it arrives, and
/// the sender chooses the order, so the chat is compared again when it is drawn.
export function senderOf(signer: string | undefined, chat: CardRow[]): Sender {
  const another = chat.some(
    (card) =>
      card.direction === "incoming" &&
      card.verified &&
      (card.card_type === "enquiry" || card.card_type === "quote") &&
      card.issuer !== signer,
  );
  return another ? "another" : "unchecked";
}

export function senderLine(sender: Sender): HTMLElement {
  return sender === "another"
    ? text("p", t("shown-sender-another"), "shown-sender-another error-text")
    : text("p", t("shown-sender-unchecked"), "shown-sender-unchecked");
}

export function signerLine(did: string, sender: Sender): HTMLElement {
  const box = document.createElement("div");
  box.className = "shown-signer";
  const words = (name: string) => t("shown-signed-by", { name });
  const name = text("p", words(shortAddress(did)), "shown-signer-name");
  box.append(name, senderLine(sender));
  void readContactNames().then((nameOf) => {
    name.textContent = words(nameOf(did));
  });
  return box;
}
