// What the node says when it refuses a step of a contact question.

import { errText } from "../dom";
import { lookupText, messageId } from "../i18n/i18n";
import { refusalCode, RpcError } from "../rpc";

export const CONTACT_REFUSALS = new Map<string, string>([
  ["subject-is-owner", messageId("contact-refused-subject-is-owner")],
  ["contact-is-subject", messageId("contact-refused-contact-is-subject")],
  ["not-a-contact", messageId("contact-refused-not-a-contact")],
  ["already-asked", messageId("contact-refused-already-asked")],
  ["too-many-contacts", messageId("contact-refused-too-many-contacts")],
  ["too-many-questions", messageId("contact-refused-too-many-questions")],
  ["question-unknown", messageId("contact-refused-question-unknown")],
  ["question-expired", messageId("contact-refused-question-expired")],
  ["question-closed", messageId("contact-refused-question-closed")],
  ["item-not-allowed", messageId("contact-refused-item-not-allowed")],
  ["bad-count", messageId("contact-refused-bad-count")],
  ["opinion-not-published", messageId("contact-refused-opinion-not-published")],
  ["opinion-withdrawn", messageId("contact-refused-opinion-withdrawn")],
  ["home-exchange-silent", messageId("contact-refused-home-exchange-silent")],
  ["answer-too-large", messageId("contact-refused-answer-too-large")],
]);

export function contactErrText(err: unknown): string {
  const code = err instanceof RpcError ? refusalCode(err) : undefined;
  const known = code === undefined ? undefined : lookupText(CONTACT_REFUSALS, code);
  return known ?? errText(err);
}
