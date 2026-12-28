// How an exchange is named on screen. It stands apart from the hit card so
// that a screen can name an exchange without loading the search results.

import { shortAddress } from "../groups/words";
import type { FriendRef } from "./search";

/// Each exchange's label as the person chose it, so a membership line
/// names the exchange the way the person knows it.
export const sourceLabels = new Map<string, string>();

/// The labels each answering exchange gave for its friend exchanges, kept per
/// answering exchange so one exchange cannot rename another's friend.
const friendLabels = new Map<string, Map<string, string>>();

export function rememberFriends(outcomes: Array<{ source: string; friends?: FriendRef[] }>): void {
  for (const outcome of outcomes) {
    for (const friend of outcome.friends ?? []) {
      if (!friend.label) continue;
      let labels = friendLabels.get(outcome.source);
      if (labels === undefined) {
        labels = new Map<string, string>();
        friendLabels.set(outcome.source, labels);
      }
      labels.set(friend.address, friend.label);
    }
  }
}

/// The person's own label for an exchange, else the label its answering
/// exchange gave together with a short address, else the short address.
export function exchangeName(address: string, via?: string | null): string {
  const own = sourceLabels.get(address);
  if (own) return own;
  const label = via ? friendLabels.get(via)?.get(address) : undefined;
  if (label) return `${label} (${shortAddress(address)})`;
  return shortAddress(address);
}
