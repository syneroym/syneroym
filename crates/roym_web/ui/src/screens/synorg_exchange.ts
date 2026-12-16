import { errText, field, input, select, text } from "../dom";
import { formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { categoryPicker } from "../taxonomy/category_picker";

export interface AuthorityRef {
  address: string;
  issuer_did: string;
  label: string;
}

export interface FriendRef {
  address: string;
  label: string;
}

export interface AuthoritySettings {
  name: string;
  rules: string;
  area: unknown[];
  categories: string[];
  support_contact: string;
  dispute_path: string;
}

export interface ExchangeSettings extends AuthoritySettings {
  retention_secs: number;
  publication_limits: { window_secs: number; max_per_window: number };
  policy: { mode: "open" | "members"; authorities: AuthorityRef[] };
  status_cache_secs: number;
  friends: FriendRef[];
}

export interface MembershipInfo extends AuthoritySettings {
  member_count: number;
  issuer_did?: string | null;
  signing_did?: string | null;
  address: string;
}

export interface ExchangeState {
  name: string;
  rules: string;
  area: unknown[];
  categories: string[];
  support_contact: string;
  dispute_path: string;
  retention_secs: number;
  mode: "open" | "members";
  own_authority: boolean;
  authorities: AuthorityRef[];
  friends: FriendRef[];
  publication_limits: { window_secs: number; max_per_window: number };
  status_cache_secs: number;
}

export interface ExchangePanel {
  root: HTMLElement;
  read(): ExchangeState;
}

const DEFAULT_LIMITS = { window_secs: 24 * 3600, max_per_window: 20 };

interface HideDecisionRow {
  record_id: string;
  intent_id: string;
  about: string;
  rule: string;
  reason: string;
  until_secs?: number | null;
  issued_at_secs: number;
  envelope: string;
}

interface HideView {
  row: HideDecisionRow;
  action: "suspend" | "lift";
  active: boolean;
}

function hideViews(rows: HideDecisionRow[]): HideView[] {
  const parsed = rows.map((row) => {
    let action: "suspend" | "lift" = "suspend";
    try {
      const envelope = JSON.parse(row.envelope) as { payload?: { action?: string } };
      if (envelope.payload?.action === "lift") action = "lift";
    } catch {
      /* a damaged row stays visible as a suspension */
    }
    return { row, action };
  });
  const lifted = new Set(
    parsed.filter((v) => v.action === "lift" && v.row.about).map((v) => v.row.about),
  );
  const now = Math.floor(Date.now() / 1000);
  return parsed
    .map(({ row, action }) => ({
      row,
      action,
      active:
        action === "suspend" &&
        !lifted.has(row.record_id) &&
        (row.until_secs == null || row.until_secs > now),
    }))
    .sort((a, b) => b.row.issued_at_secs - a.row.issued_at_secs);
}

export function buildExchangePanel(
  current: ExchangeSettings | null,
  info: MembershipInfo | null,
  limits: { window_secs: number; max_per_window: number },
): ExchangePanel {
  const root = document.createElement("section");
  root.className = "synorg-exchange";
  root.appendChild(text("h3", t("synorg-exchange-heading")));

  const name = input(t("synorg-name-placeholder"), current?.name ?? info?.name ?? "");
  name.className = "exchange-name";
  const rules = document.createElement("textarea");
  rules.className = "exchange-rules";
  rules.placeholder = t("synorg-rules-placeholder");
  rules.value = current?.rules ?? info?.rules ?? "";
  const categories = categoryPicker({
    className: "exchange-categories",
    max: 32,
    selected: current?.categories ?? info?.categories ?? [],
  });
  const support = input(
    t("synorg-support-placeholder"),
    current?.support_contact ?? info?.support_contact ?? "",
  );
  support.className = "exchange-support";
  const dispute = document.createElement("textarea");
  dispute.className = "exchange-dispute";
  dispute.placeholder = t("synorg-dispute-placeholder");
  dispute.value = current?.dispute_path ?? info?.dispute_path ?? "";
  const retentionDays = input(t("synorg-retention-placeholder"));
  retentionDays.className = "synorg-retention-days";
  retentionDays.value = String(Math.round((current?.retention_secs ?? 30 * 24 * 3600) / 86400));

  const mode = select(
    [
      ["open", t("synorg-policy-open")],
      ["members", t("synorg-policy-members")],
    ],
    current?.policy.mode ?? "members",
  );
  mode.className = "exchange-policy-mode";
  const existing = current?.policy.authorities ?? [];
  const own = document.createElement("input");
  own.type = "checkbox";
  own.className = "exchange-own-authority";
  own.checked = existing.length > 0 || (current !== null && current.policy.mode === "members");
  const ownLabel = document.createElement("label");
  ownLabel.className = "exchange-own-authority-label";
  const ownText = info?.issuer_did
    ? t("synorg-policy-authority-label", { name: info.name })
    : t("synorg-policy-own-authority");
  ownLabel.append(own, text("span", ownText));
  const ownDid = text(
    "p",
    info?.issuer_did ? info.issuer_did : "",
    "exchange-own-authority-did",
  );
  const existingHost = document.createElement("div");
  existingHost.className = "exchange-authorities";
  existingHost.appendChild(text("h4", t("synorg-policy-authorities-heading")));
  const rows = existing.length > 0 ? existing : current?.policy.mode === "members" && info?.issuer_did
    ? [{ address: info.address, issuer_did: info.issuer_did, label: info.name }]
    : [];
  for (const authority of rows) {
    existingHost.appendChild(
      text(
        "div",
        t("synorg-policy-authority-row", {
          label: authority.label,
          issuer: authority.issuer_did,
          address: authority.address,
        }),
        "exchange-authority-row",
      ),
    );
  }

  const friends: FriendRef[] = (current?.friends ?? []).map((f) => ({ ...f }));
  const friendsWrap = document.createElement("div");
  friendsWrap.className = "exchange-friends";
  friendsWrap.appendChild(text("h4", t("synorg-friends-heading")));
  const friendsList = document.createElement("div");
  friendsList.className = "exchange-friends-list";
  const drawFriends = () => {
    friendsList.replaceChildren();
    if (friends.length === 0) {
      friendsList.appendChild(text("p", t("synorg-friends-empty"), "friends-empty"));
      return;
    }
    friends.forEach((friend, index) => {
      const line = document.createElement("div");
      line.className = "friend-row";
      line.appendChild(text("span", friend.label || friend.address, "friend-name"));
      line.appendChild(text("span", friend.address, "friend-address"));
      const remove = text("button", t("synorg-friend-remove"), "button remove-friend") as HTMLButtonElement;
      remove.onclick = () => {
        friends.splice(index, 1);
        drawFriends();
      };
      line.appendChild(remove);
      friendsList.appendChild(line);
    });
  };
  const friendAddress = input(t("synorg-friend-address-placeholder"));
  friendAddress.className = "friend-address-input";
  const friendLabel = input(t("synorg-friend-label-placeholder"));
  friendLabel.className = "friend-label-input";
  const addFriend = text("button", t("synorg-friend-add"), "button add-friend") as HTMLButtonElement;
  addFriend.onclick = () => {
    const address = friendAddress.value.trim();
    if (!address) return;
    friends.push({ address, label: friendLabel.value.trim() });
    friendAddress.value = "";
    friendLabel.value = "";
    drawFriends();
  };
  drawFriends();
  friendsWrap.append(friendsList, friendAddress, friendLabel, addFriend);

  const saveBtn = text(
    "button",
    t("synorg-exchange-save-button"),
    "button save-exchange-settings",
  ) as HTMLButtonElement;
  const saveStatus = text("p", "", "exchange-save-status");

  const read = (): ExchangeState => {
    const days = Number.parseInt(retentionDays.value, 10);
    return {
      name: name.value.trim(),
      rules: rules.value,
      area: current?.area ?? [],
      categories: categories.codes(),
      support_contact: support.value.trim(),
      dispute_path: dispute.value,
      retention_secs: Number.isInteger(days) && days >= 1 ? days * 86400 : NaN,
      mode: mode.value === "open" ? "open" : "members",
      own_authority: own.checked,
      authorities: existing,
      friends: friends.map((f) => ({ ...f })),
      publication_limits: current?.publication_limits ?? limits ?? DEFAULT_LIMITS,
      status_cache_secs: current?.status_cache_secs ?? 900,
    };
  };

  const save = async () => {
    saveStatus.textContent = "";
    const state = read();
    if (!Number.isFinite(state.retention_secs)) {
      saveStatus.textContent = t("synorg-retention-invalid");
      return;
    }
    saveBtn.disabled = true;
    try {
      const fresh = await call<MembershipInfo | null>("membership.info");
      const ownRef =
        fresh?.issuer_did && fresh.address
          ? [{ address: fresh.address, issuer_did: fresh.issuer_did, label: fresh.name }]
          : state.authorities;
      const authorities =
        state.mode === "members" || state.own_authority ? ownRef : [];
      await call("directory.set-settings", {
        name: state.name,
        rules: state.rules,
        area: state.area,
        categories: state.categories,
        support_contact: state.support_contact,
        dispute_path: state.dispute_path,
        retention_secs: state.retention_secs,
        publication_limits: state.publication_limits,
        policy: { mode: state.mode, authorities },
        status_cache_secs: state.status_cache_secs,
        friends: state.friends,
      });
      saveStatus.textContent = t("common-saved");
    } catch (err) {
      saveStatus.textContent = t("common-save-failed", { detail: errText(err) });
    }
    saveBtn.disabled = false;
  };
  saveBtn.onclick = save;

  const settingsForm = document.createElement("div");
  settingsForm.className = "exchange-settings-form";
  settingsForm.append(
    field(t("synorg-label-name"), name),
    field(t("synorg-label-rules"), rules),
    field(t("synorg-label-categories"), categories.root),
    field(t("synorg-label-support"), support),
    field(t("synorg-label-dispute"), dispute),
    field(t("synorg-label-retention"), retentionDays),
    field(t("synorg-policy-mode-label"), mode),
    ownLabel,
    ownDid,
    existingHost,
    friendsWrap,
    saveBtn,
    saveStatus,
  );
  root.appendChild(settingsForm);

  const limitEditor = buildLimitEditor(current?.publication_limits ?? limits ?? DEFAULT_LIMITS);
  root.appendChild(limitEditor);
  const publications = document.createElement("div");
  publications.className = "synorg-publications";
  root.appendChild(publications);
  void fillPublications(publications);
  const hides = document.createElement("div");
  hides.className = "synorg-hides";
  root.appendChild(hides);
  void fillHides(hides);

  return { root, read };
}

function buildLimitEditor(limits: { window_secs: number; max_per_window: number }): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "synorg-limit-editor";
  wrap.appendChild(text("h3", t("synorg-limit-heading")));
  wrap.appendChild(text("p", t("synorg-limit-intro")));
  const windowInput = input(t("synorg-limit-window-placeholder"));
  windowInput.className = "limit-window";
  windowInput.value = String(limits.window_secs);
  const maxInput = input(t("synorg-limit-max-placeholder"));
  maxInput.className = "limit-max";
  maxInput.value = String(limits.max_per_window);
  const saveBtn = text("button", t("synorg-limit-save"), "button save-limit") as HTMLButtonElement;
  const status = text("p", "", "limit-status");

  saveBtn.onclick = async () => {
    status.textContent = "";
    const w = Number.parseInt(windowInput.value, 10);
    const m = Number.parseInt(maxInput.value, 10);
    if (!Number.isInteger(w) || !Number.isInteger(m)) {
      status.textContent = t("synorg-limit-whole");
      return;
    }
    saveBtn.disabled = true;
    try {
      await call("directory.set-limits", { window_secs: w, max_per_window: m });
      status.textContent = t("common-saved");
    } catch (err) {
      status.textContent = t("common-save-failed", { detail: errText(err) });
    }
    saveBtn.disabled = false;
  };

  wrap.append(windowInput, maxInput, saveBtn, status);
  return wrap;
}

async function fillPublications(wrap: HTMLElement): Promise<void> {
  wrap.appendChild(text("h3", t("synorg-published-heading")));
  try {
    const res = await call<{
      publications: Array<{ intent_id: string; issuer: string; published_by: string }>;
    }>("directory.publications");
    if (res.publications.length === 0) {
      wrap.appendChild(text("p", t("synorg-published-empty")));
    }
    for (const p of res.publications) {
      const line = document.createElement("div");
      line.className = "publication-row";
      line.appendChild(text("span", p.intent_id, "publication-listing"));
      line.appendChild(
        text("span", t("synorg-published-by", { issuer: p.issuer }), "publication-issuer"),
      );
      const rm = text("button", t("common-remove"), "button unpublish") as HTMLButtonElement;
      rm.onclick = async () => {
        await call("directory.unpublish", { intent_id: p.intent_id });
        rm.disabled = true;
        line.appendChild(text("span", t("synorg-unpublished"), "publication-removed"));
      };
      line.appendChild(rm);
      wrap.appendChild(line);
    }
  } catch (err) {
    wrap.appendChild(text("p", t("synorg-publications-load-failed", { detail: errText(err) })));
  }
}

async function fillHides(wrap: HTMLElement): Promise<void> {
  wrap.appendChild(text("h3", t("synorg-hidden-heading")));
  const form = document.createElement("div");
  form.className = "hide-form";
  const intent = input(t("synorg-hide-intent-placeholder"));
  intent.className = "hide-intent-id";
  const rule = input(t("synorg-hide-rule-placeholder"));
  rule.className = "hide-rule";
  const reason = input(t("synorg-reason-placeholder"));
  reason.className = "hide-reason";
  const days = input(t("synorg-hide-days-placeholder"));
  days.className = "hide-days";
  const hideBtn = text("button", t("synorg-hide-button"), "button hide-intent") as HTMLButtonElement;
  const status = text("p", "", "hide-status");
  const list = document.createElement("div");
  list.className = "hide-decisions";

  const reload = async () => {
    list.replaceChildren();
    try {
      const res = await call<{ decisions: HideDecisionRow[] }>("directory.decisions");
      const views = hideViews(res.decisions ?? []);
      if (views.length === 0) {
        list.appendChild(text("p", t("synorg-hidden-empty"), "hide-empty"));
        return;
      }
      for (const view of views) {
        const line = document.createElement("div");
        line.className = "hide-row";
        line.dataset.status = view.active ? "active" : "inactive";
        line.appendChild(text("span", view.row.intent_id, "hide-intent"));
        if (view.row.rule) {
          line.appendChild(
            text("span", t("synorg-decision-rule", { rule: view.row.rule }), "hide-rule-text"),
          );
        }
        if (view.row.reason) {
          line.appendChild(text("span", view.row.reason, "hide-reason-text"));
        }
        line.appendChild(text("span", formatUtcDate(view.row.issued_at_secs), "hide-date"));
        if (view.active) {
          const undo = text("button", t("synorg-unhide-button"), "button unhide-intent") as HTMLButtonElement;
          const error = text("span", "", "unhide-error");
          undo.onclick = async () => {
            undo.disabled = true;
            error.textContent = "";
            try {
              await call("directory.unhide", { decision_record_id: view.row.record_id });
              await reload();
            } catch (err) {
              undo.disabled = false;
              error.textContent = t("synorg-unhide-failed", { detail: errText(err) });
            }
          };
          line.append(undo, error);
        }
        list.appendChild(line);
      }
    } catch (err) {
      list.appendChild(text("p", t("synorg-publications-load-failed", { detail: errText(err) })));
    }
  };

  hideBtn.onclick = async () => {
    status.textContent = "";
    const intentId = intent.value.trim();
    const ruleText = rule.value.trim();
    if (!intentId || !ruleText) {
      status.textContent = t("synorg-hide-required");
      return;
    }
    const params: Record<string, unknown> = {
      intent_id: intentId,
      rule: ruleText,
      reason: reason.value.trim(),
    };
    if (days.value.trim()) {
      const n = Number.parseInt(days.value, 10);
      if (!Number.isInteger(n) || n < 1) {
        status.textContent = t("synorg-hide-days-min");
        return;
      }
      params.until_secs = Math.floor(Date.now() / 1000) + n * 86400;
    }
    hideBtn.disabled = true;
    try {
      await call("directory.hide", params);
      status.textContent = t("synorg-hide-done");
      intent.value = "";
      reason.value = "";
      days.value = "";
      await reload();
    } catch (err) {
      status.textContent = t("synorg-hide-failed", { detail: errText(err) });
    }
    hideBtn.disabled = false;
  };

  form.append(
    field(t("synorg-hide-intent-label"), intent),
    field(t("synorg-hide-rule-label"), rule),
    field(t("synorg-label-reason"), reason),
    field(t("synorg-label-how-long"), days),
    hideBtn,
    status,
  );
  wrap.append(form, list);
  await reload();
}
