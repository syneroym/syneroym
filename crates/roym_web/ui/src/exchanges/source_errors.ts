// Human words for one search source's outcome or last error.

import { t } from "../i18n/i18n";

export function sourceErrorWords(kind: string, message?: string): string {
  if (kind === "refused" && message === "rate-limited") {
    return t("exchanges-source-error-busy");
  }
  switch (kind) {
    case "rate-limited":
      return t("exchanges-source-error-busy");
    case "not-started":
      return t("exchanges-source-error-not-started");
    case "timed-out":
      return t("exchanges-source-error-timed-out");
    case "not-found":
      return t("exchanges-source-error-not-found");
    case "refused":
      return t("exchanges-source-error-refused");
    default:
      return t("exchanges-source-error-unreadable");
  }
}
