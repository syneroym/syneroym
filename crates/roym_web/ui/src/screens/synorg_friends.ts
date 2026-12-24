// The friend exchanges of this node's exchange: the list the owner keeps and
// whether searches are passed on to them. The settings' Save button stores
// both.

import { errText, field, input, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import type { ExchangeSettings, FriendRef } from "./synorg_exchange";

const MAX_FRIENDS = 4;

export interface FriendsPanel {
  root: HTMLElement;
  friends(): FriendRef[];
  maxHops(): number;
}

export function buildFriendsPanel(current: ExchangeSettings | null): FriendsPanel {
  const root = document.createElement("div");
  root.className = "exchange-friends";
  let friends: FriendRef[] = [...(current?.friends ?? [])];

  const list = document.createElement("div");
  list.className = "friend-list";
  const draw = () => {
    list.replaceChildren(
      ...friends.map((friend) =>
        friendRow(friend, () => {
          friends = friends.filter((other) => other.address !== friend.address);
          draw();
        }),
      ),
    );
    if (friends.length === 0) {
      list.appendChild(text("p", t("synorg-friends-none"), "friend-none"));
    }
  };
  draw();

  const address = input(t("synorg-friends-add-address"));
  address.className = "friend-address";
  const label = input(t("synorg-friends-add-label"));
  label.className = "friend-label";
  const add = text("button", t("synorg-friends-add-button"), "button add-friend") as HTMLButtonElement;
  add.type = "button";
  const status = text("p", "", "friend-status");
  add.onclick = () => {
    const wanted = address.value.trim();
    status.textContent = "";
    if (!wanted.startsWith("did:key:")) {
      status.textContent = t("synorg-friends-bad-address");
    } else if (friends.length >= MAX_FRIENDS) {
      status.textContent = t("synorg-friends-full", { max: MAX_FRIENDS });
    } else if (friends.every((friend) => friend.address !== wanted)) {
      friends.push({ address: wanted, label: label.value.trim() });
      address.value = "";
      label.value = "";
      draw();
    }
  };

  const askToo = document.createElement("input");
  askToo.type = "checkbox";
  askToo.className = "friends-ask-too";
  askToo.checked = (current?.max_hops ?? 1) > 0;

  root.append(
    text("h4", t("synorg-friends-heading")),
    text("p", t("synorg-friends-help", { max: MAX_FRIENDS }), "friend-help"),
    list,
    address,
    label,
    add,
    status,
    field(t("synorg-friends-ask-too"), askToo),
    text("p", t("synorg-friends-note-old-wants"), "friend-note"),
    text("p", t("synorg-friends-note-wants"), "friend-note"),
    text("p", t("synorg-friends-save-note"), "friend-note"),
  );

  return {
    root,
    friends: () => friends,
    maxHops: () => (askToo.checked ? 1 : 0),
  };
}

function friendRow(friend: FriendRef, remove: () => void): HTMLElement {
  const row = document.createElement("div");
  row.className = "friend-row";
  row.dataset.address = friend.address;
  const name = friend.label ? `${friend.label} (${friend.address})` : friend.address;
  const check = text("button", t("synorg-friends-check"), "button check-friend") as HTMLButtonElement;
  check.type = "button";
  const answer = text("span", "", "friend-check-answer");
  check.onclick = async () => {
    check.disabled = true;
    answer.textContent = "";
    try {
      const info = await call<{ name: string }>("exchange.probe-info", { did: friend.address });
      answer.textContent = t("synorg-friends-check-ok", { name: info.name });
    } catch (err) {
      answer.textContent = t("synorg-friends-check-failed", { detail: errText(err) });
    } finally {
      check.disabled = false;
    }
  };
  const removeBtn = text("button", t("synorg-friends-remove"), "button remove-friend") as HTMLButtonElement;
  removeBtn.type = "button";
  removeBtn.onclick = remove;
  row.append(text("span", name, "friend-name"), check, removeBtn, answer);
  return row;
}
