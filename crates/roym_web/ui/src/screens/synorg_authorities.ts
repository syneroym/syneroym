import { codeWord, messageId, t } from "../i18n/i18n";
import { timeElement } from "../i18n/format";
import { errText, field, input, labelled, text } from "../dom";
import { call } from "../rpc";
import type { AuthorityRef, ExchangeSettings, MembershipInfo } from "./synorg_exchange";

/// One listed authority as `exchange.authority-states` reports it. Only the
/// owner sees `last_error`.
export interface AuthorityStateView {
  issuer_did: string;
  address: string;
  label: string;
  last_ok_secs: number | null;
  last_full_secs: number | null;
  first_seen_secs: number | null;
  last_error: string | null;
  stale: boolean;
  reading: boolean;
}

export interface AuthoritiesPanel {
  root: HTMLElement;
  /// Whether this node's own authority is to be in the policy.
  ownChecked(): boolean;
  /// The listed authorities of other nodes, in policy order.
  remote(): AuthorityRef[];
}

interface Options {
  current: ExchangeSettings | null;
  info: MembershipInfo | null;
  /// Called after the policy was saved here, so the screen reloads.
  onChanged: () => Promise<void>;
}

/// What each `last_error` word of an authority means.
const PROBLEMS = new Map<string, string>([
  ["not-a-reader", messageId("synorg-problem-not-a-reader")],
  ["no-authority", messageId("synorg-problem-no-authority")],
  ["issuer-mismatch", messageId("synorg-problem-issuer-mismatch")],
  ["answer-too-large", messageId("synorg-problem-answer-too-large")],
  ["bad-answer", messageId("synorg-problem-bad-answer")],
  ["too-many-rows", messageId("synorg-problem-too-many-rows")],
  ["too-many-pages", messageId("synorg-problem-too-many-pages")],
  ["not-found", messageId("synorg-problem-not-found")],
  ["timed-out", messageId("synorg-problem-timed-out")],
  ["refused", messageId("synorg-problem-refused")],
  ["store-failed", messageId("synorg-problem-store-failed")],
  ["unreachable", messageId("synorg-problem-unreachable")],
]);

/// The authorities that are not this node's own, in policy order.
export function remoteAuthorities(
  authorities: AuthorityRef[],
  ownIssuer: string | null | undefined,
): AuthorityRef[] {
  return authorities.filter((authority) => authority.issuer_did !== ownIssuer);
}

/// The whole `exchange.set-settings` input for these settings with another
/// list of authorities. The policy is always sent whole.
export function settingsWithAuthorities(
  current: ExchangeSettings,
  authorities: AuthorityRef[],
): Record<string, unknown> {
  return {
    name: current.name,
    rules: current.rules,
    area: current.area,
    categories: current.categories,
    support_contact: current.support_contact,
    dispute_path: current.dispute_path,
    retention_secs: current.retention_secs,
    publication_limits: current.publication_limits,
    policy: { mode: current.policy.mode, authorities },
    status_cache_secs: current.status_cache_secs,
    friends: current.friends,
    max_hops: current.max_hops,
  };
}

function stateRow(
  view: AuthorityStateView,
  isOwn: boolean,
  onRemove: (view: AuthorityStateView) => Promise<void>,
): HTMLElement {
  const row = document.createElement("div");
  row.className = "exchange-authority-row";
  row.dataset.issuer = view.issuer_did;
  row.dataset.stale = String(view.stale);
  row.appendChild(
    text(
      "span",
      t("synorg-policy-authority-row", {
        label: view.label,
        issuer: view.issuer_did,
        address: view.address,
      }),
      "authority-did",
    ),
  );
  if (isOwn) row.appendChild(text("span", t("synorg-authority-own-tag"), "authority-own-tag"));
  const read = document.createElement("span");
  read.className = "authority-last-read";
  if (view.last_ok_secs === null) {
    read.textContent = t("synorg-authority-never-read");
  } else {
    labelled(read, t("synorg-authority-last-read"), timeElement(view.last_ok_secs));
  }
  row.appendChild(read);
  if (view.stale) row.appendChild(text("span", t("synorg-authority-stale"), "authority-stale"));
  if (view.reading) {
    row.appendChild(text("span", t("synorg-authority-reading"), "authority-reading"));
  }
  if (view.last_error) {
    row.appendChild(
      text(
        "span",
        t("synorg-authority-problem", { problem: codeWord(PROBLEMS, view.last_error) }),
        "authority-problem",
      ),
    );
  }
  if (!isOwn) {
    const remove = text("button", t("synorg-authority-remove"), "button remove-authority");
    const error = text("span", "", "authority-remove-error");
    remove.onclick = async () => {
      (remove as HTMLButtonElement).disabled = true;
      error.textContent = "";
      try {
        await onRemove(view);
      } catch (err) {
        (remove as HTMLButtonElement).disabled = false;
        error.textContent = t("synorg-authority-remove-failed", { detail: errText(err) });
      }
    };
    row.append(remove, error);
  }
  return row;
}

/// The views to show: the node's own states when an exchange exists, or the
/// saved policy alone when the states cannot be read.
async function loadViews(current: ExchangeSettings | null): Promise<AuthorityStateView[]> {
  if (current === null) return [];
  try {
    const res = await call<{ authorities: AuthorityStateView[] }>("exchange.authority-states");
    return res.authorities;
  } catch {
    return current.policy.authorities.map((authority) => ({
      ...authority,
      last_ok_secs: null,
      last_full_secs: null,
      first_seen_secs: null,
      last_error: null,
      stale: false,
      reading: false,
    }));
  }
}

function buildAddForm(options: Options): HTMLElement {
  const { current } = options;
  const form = document.createElement("div");
  form.className = "authority-add-form";
  form.appendChild(text("h4", t("synorg-authority-add-heading")));
  if (current === null) {
    form.appendChild(text("p", t("synorg-authority-needs-exchange"), "authority-needs-exchange"));
    return form;
  }
  const address = input(t("synorg-authority-address-placeholder"));
  address.className = "authority-address";
  const check = text("button", t("synorg-authority-check"), "button check-authority");
  const status = text("p", "", "authority-add-status");
  const found = document.createElement("div");
  found.className = "authority-found";

  check.onclick = async () => {
    status.textContent = "";
    found.replaceChildren();
    const value = address.value.trim();
    if (!value) return;
    try {
      const probed = await call<{ authority: { address: string; issuer_did: string; name: string } }>(
        "trust.probe",
        { address: value },
      );
      const candidate = probed.authority;
      found.appendChild(
        text("p", t("synorg-authority-found", { name: candidate.name }), "authority-found-name"),
      );
      found.appendChild(text("code", candidate.issuer_did, "authority-found-did"));
      const confirm = text("button", t("synorg-authority-confirm"), "button confirm-authority");
      confirm.onclick = async () => {
        (confirm as HTMLButtonElement).disabled = true;
        try {
          const added: AuthorityRef = {
            address: candidate.address,
            issuer_did: candidate.issuer_did,
            label: candidate.name,
          };
          const authorities = [...current.policy.authorities, added];
          await call("exchange.set-settings", settingsWithAuthorities(current, authorities));
          await options.onChanged();
        } catch (err) {
          (confirm as HTMLButtonElement).disabled = false;
          status.textContent = t("synorg-authority-add-failed", { detail: errText(err) });
        }
      };
      found.appendChild(confirm);
    } catch (err) {
      status.textContent = t("synorg-authority-check-failed", { detail: errText(err) });
    }
  };
  form.append(field(t("synorg-authority-address-placeholder"), address), check, found, status);
  return form;
}

/// The authorities of the exchange's policy: this node's own, with its check
/// box, and those of other nodes, with their read state, a remove button and
/// a form to add one.
export function buildAuthoritiesPanel(options: Options): AuthoritiesPanel {
  const { current, info } = options;
  const root = document.createElement("div");
  root.className = "exchange-authorities";
  root.appendChild(text("h4", t("synorg-policy-authorities-heading")));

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
  root.append(ownLabel, text("p", info?.issuer_did ?? "", "exchange-own-authority-did"));

  const address = text("p", "", "exchange-own-address");
  root.appendChild(address);
  if (current !== null) {
    void call<{ address?: string } | null>("exchange.info")
      .then((res) => {
        if (!res?.address) return;
        address.append(
          text("span", t("synorg-exchange-address", { address: res.address }), "exchange-address"),
          " ",
          text("span", t("synorg-exchange-address-help"), "exchange-address-help"),
        );
      })
      .catch(() => undefined);
  }

  const list = document.createElement("div");
  list.className = "authority-list";
  root.appendChild(list);
  const remove = async (view: AuthorityStateView) => {
    if (current === null) return;
    const authorities = current.policy.authorities.filter((a) => a.issuer_did !== view.issuer_did);
    await call("exchange.set-settings", settingsWithAuthorities(current, authorities));
    await options.onChanged();
  };
  void loadViews(current).then((views) => {
    if (views.length === 0) {
      list.appendChild(text("p", t("synorg-authority-none"), "authority-none"));
    }
    for (const view of views) {
      list.appendChild(stateRow(view, view.issuer_did === info?.issuer_did, remove));
    }
  });
  root.appendChild(buildAddForm(options));

  return {
    root,
    ownChecked: () => own.checked,
    remote: () => remoteAuthorities(existing, info?.issuer_did),
  };
}
