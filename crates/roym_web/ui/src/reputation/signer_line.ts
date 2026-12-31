// Who signed a card that somebody showed in a chat. A card can be signed by
// anyone, so the Hub names the signer and does not call them the sender.

import { readContactNames } from "../contacts/names";
import { text } from "../dom";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";

export function signerLine(did: string): HTMLElement {
  const box = document.createElement("div");
  box.className = "shown-signer";
  const words = (name: string) => t("shown-signed-by", { name });
  const name = text("p", words(shortAddress(did)), "shown-signer-name");
  box.append(name, text("p", t("shown-sender-unchecked"), "shown-sender-unchecked"));
  void readContactNames().then((nameOf) => {
    name.textContent = words(nameOf(did));
  });
  return box;
}
