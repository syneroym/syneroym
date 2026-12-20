// "Ask": open the conversation with an offering's owner and fill the enquiry
// form with what the person is asking about. A result, an offering page and a
// find hit all use this one helper.

import { t } from "../i18n/i18n";
import { openTab } from "../navigation";
import { call } from "../rpc";

export interface AskInput {
  conversationAddress: string;
  listingId: string;
  categories: string[];
  title: string;
  variant?: string;
  foundAt?: string;
}

export async function askOwner(input: AskInput): Promise<void> {
  const conversation = await call<{ conversation_id: string }>("conversation.open", {
    address: input.conversationAddress,
  });
  const description = input.variant
    ? t("ask-about-variant", { title: input.title, variant: input.variant })
    : t("ask-about", { title: input.title });
  await openTab("messages", {
    conversationId: conversation.conversation_id,
    preFill: {
      listingId: input.listingId,
      categories: input.categories,
      description,
      foundAt: input.foundAt,
    },
  });
}
