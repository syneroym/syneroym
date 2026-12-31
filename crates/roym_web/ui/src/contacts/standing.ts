// What became of a question that the person got, in words.

import { lookupText, messageId } from "../i18n/i18n";
import type { QuestionCardData } from "./types";

type Standing = NonNullable<QuestionCardData["standing"]>;

const STANDING_WORDS = new Map<Standing, string>([
  ["no-match", messageId("contact-standing-no-match")],
  ["about-the-asker", messageId("contact-standing-about-the-asker")],
  ["answered", messageId("contact-standing-answered")],
  ["declined", messageId("contact-standing-declined")],
  ["off", messageId("contact-standing-off")],
  ["expired", messageId("contact-standing-expired")],
  ["not-a-contact", messageId("contact-standing-not-a-contact")],
  ["too-many", messageId("contact-standing-too-many")],
]);

/// A state that the table does not know is shown as it came.
export function standingWords(standing: Standing): string {
  return lookupText(STANDING_WORDS, standing) ?? standing;
}
