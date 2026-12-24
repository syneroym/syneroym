// The line under each ticked-or-not exchange that says which friend exchanges
// the want will also reach. It is shown only for a want that asks to be told of
// new offerings, because no other want is passed on.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";

interface FriendRef {
  address: string;
  label?: string;
}

export async function showPassedOnTo(
  intentId: string,
  rows: Array<{ did: string; row: HTMLElement }>,
): Promise<void> {
  if (!(await asksToBeTold(intentId))) return;
  await Promise.all(rows.map(({ did, row }) => showFriendsOf(did, row)));
}

async function asksToBeTold(intentId: string): Promise<boolean> {
  try {
    const got = await call<{ envelope?: string }>("intent.get", { intent_id: intentId });
    if (!got.envelope) return false;
    const parsed = JSON.parse(got.envelope) as { payload?: { inbox_address?: string } };
    return Boolean(parsed.payload?.inbox_address);
  } catch {
    return false;
  }
}

async function showFriendsOf(did: string, row: HTMLElement): Promise<void> {
  try {
    const info = await call<{ friends?: FriendRef[] }>("exchange.probe-info", { did });
    const friends = info.friends ?? [];
    if (friends.length === 0) return;
    const names = friends.map((friend) => friend.label || friend.address).join(", ");
    row.after(text("p", t("want-publish-friends", { names }), "want-publish-friends"));
  } catch {
    row.after(text("p", t("want-publish-friends-unread"), "want-publish-friends"));
  }
}
