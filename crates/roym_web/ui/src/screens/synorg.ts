import { errText, field, input, refiller, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { categoryPicker } from "../taxonomy/category_picker";
import {
  buildExchangePanel,
  type AuthoritySettings,
  type ExchangeSettings,
  type MembershipInfo,
} from "./synorg_exchange";
import { buildMembersPanel } from "./synorg_members";
import { buildReadersPanel } from "./synorg_readers";

interface MembershipForm {
  root: HTMLElement;
  read(): AuthoritySettings;
}

function buildMembershipForm(current: AuthoritySettings | null): MembershipForm {
  const wrap = document.createElement("div");
  wrap.className = "synorg-settings-form membership-settings-form";
  wrap.appendChild(
    text("h3", current ? t("synorg-settings-edit") : t("synorg-settings-create")),
  );

  const name = input(t("synorg-name-placeholder"), current?.name ?? "");
  name.className = "synorg-name";
  const rules = document.createElement("textarea");
  rules.className = "synorg-rules";
  rules.placeholder = t("synorg-rules-placeholder");
  rules.value = current?.rules ?? "";
  const categories = categoryPicker({
    className: "synorg-categories",
    max: 32,
    selected: current?.categories ?? [],
  });
  const support = input(t("synorg-support-placeholder"), current?.support_contact ?? "");
  support.className = "synorg-support";
  const dispute = document.createElement("textarea");
  dispute.className = "synorg-dispute";
  dispute.placeholder = t("synorg-dispute-placeholder");
  dispute.value = current?.dispute_path ?? "";

  wrap.append(
    field(t("synorg-label-name"), name),
    field(t("synorg-label-rules"), rules),
    field(t("synorg-label-categories"), categories.root),
    field(t("synorg-label-support"), support),
    field(t("synorg-label-dispute"), dispute),
  );
  return {
    root: wrap,
    read: () => ({
      name: name.value.trim(),
      rules: rules.value,
      area: current?.area ?? [],
      categories: categories.codes(),
      support_contact: support.value.trim(),
      dispute_path: dispute.value,
    }),
  };
}

export async function renderSynOrg(container: HTMLElement) {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "synorg-screen";
  box.appendChild(text("h2", t("synorg-title")));
  box.appendChild(text("p", t("synorg-intro"), "synorg-intro"));

  let authority: AuthoritySettings | null = null;
  let exchange: ExchangeSettings | null = null;
  let info: MembershipInfo | null = null;
  let limits = { window_secs: 86400, max_per_window: 20 };
  try {
    authority = await call<AuthoritySettings | null>("membership.settings");
  } catch (err) {
    box.appendChild(text("p", t("synorg-settings-load-failed", { detail: errText(err) })));
  }
  try {
    exchange = await call<ExchangeSettings | null>("exchange.settings");
  } catch (err) {
    box.appendChild(text("p", t("synorg-settings-load-failed", { detail: errText(err) })));
  }
  try {
    info = await call<MembershipInfo | null>("membership.info");
  } catch {
    info = null;
  }
  try {
    limits = await call<{ window_secs: number; max_per_window: number }>("exchange.limits");
  } catch {
    /* keep the default limit shown before an exchange exists */
  }

  box.dataset.authority = String(authority !== null);
  box.dataset.exchange = String(exchange !== null);
  const name = authority?.name ?? exchange?.name;
  box.appendChild(
    text(
      "p",
      name ? t("synorg-status-running", { name }) : t("synorg-status-none"),
      "synorg-status",
    ),
  );

  const membership = buildMembershipForm(authority);
  const exchangePanel = buildExchangePanel(exchange, info, limits, () => renderSynOrg(container));

  const setupBtn = text(
    "button",
    t("synorg-setup-both-button"),
    "button setup-both",
  ) as HTMLButtonElement;
  const setupStatus = text("p", "", "setup-both-status");
  const setupBox = document.createElement("div");
  setupBox.className = "synorg-setup-both";
  setupBox.append(
    text("p", t("synorg-setup-both-help"), "setup-both-help"),
    setupBtn,
    setupStatus,
  );
  box.appendChild(setupBox);

  const membershipSection = document.createElement("section");
  membershipSection.className = "synorg-membership";
  membershipSection.appendChild(text("h3", t("synorg-membership-heading")));
  const saveBtn = text(
    "button",
    t("synorg-save-button"),
    "button save-synorg synorg-save-button",
  ) as HTMLButtonElement;
  const saveStatus = text("p", "", "synorg-save-status");
  membership.root.append(saveBtn, saveStatus);
  membershipSection.appendChild(membership.root);
  if (authority) {
    membershipSection.appendChild(await buildRoster());
    membershipSection.appendChild(await buildMembersPanel(authority.categories));
    membershipSection.appendChild(await buildReadersPanel());
  }
  box.appendChild(membershipSection);

  box.appendChild(exchangePanel.root);
  container.appendChild(box);

  saveBtn.onclick = async () => {
    saveStatus.textContent = "";
    saveBtn.disabled = true;
    try {
      await call("membership.set-settings", { ...membership.read() });
      await renderSynOrg(container);
      const line = container.querySelector(".synorg-save-status");
      if (line) line.textContent = t("common-saved");
    } catch (err) {
      saveStatus.textContent = t("common-save-failed", { detail: errText(err) });
      saveBtn.disabled = false;
    }
  };

  setupBtn.onclick = async () => {
    setupStatus.textContent = "";
    const member = membership.read();
    const state = exchangePanel.read();
    if (!Number.isFinite(state.retention_secs)) {
      setupStatus.textContent = t("synorg-retention-invalid");
      return;
    }
    setupBtn.disabled = true;
    try {
      await call("membership.set-settings", { ...member });
      const fresh = await call<MembershipInfo | null>("membership.info");
      if (!fresh?.issuer_did || !fresh.address) {
        throw new Error(t("synorg-setup-both-missing-authority"));
      }
      const useOwnExchange = state.name !== "";
      await call("exchange.set-settings", {
        name: useOwnExchange ? state.name : member.name,
        rules: useOwnExchange ? state.rules : member.rules,
        area: state.area,
        categories: useOwnExchange ? state.categories : member.categories,
        support_contact: useOwnExchange ? state.support_contact : member.support_contact,
        dispute_path: useOwnExchange ? state.dispute_path : member.dispute_path,
        retention_secs: state.retention_secs,
        publication_limits: state.publication_limits,
        policy: {
          mode: "members",
          authorities: [
            {
              address: fresh.address,
              issuer_did: fresh.issuer_did,
              label: fresh.name,
            },
            ...state.remote_authorities,
          ],
        },
        status_cache_secs: state.status_cache_secs,
        friends: state.friends,
        max_hops: state.max_hops,
      });
      await renderSynOrg(container);
      const line = container.querySelector(".setup-both-status");
      if (line) line.textContent = t("common-saved");
    } catch (err) {
      setupStatus.textContent = t("common-save-failed", { detail: errText(err) });
      setupBtn.disabled = false;
    }
  };
}

async function buildRoster(): Promise<HTMLElement> {
  const wrap = document.createElement("div");
  wrap.className = "synorg-roster";
  wrap.appendChild(text("h3", t("synorg-roster-heading")));
  wrap.appendChild(text("p", t("synorg-roster-note"), "roster-note"));

  const list = document.createElement("div");
  list.className = "roster-list";
  const didInput = input(t("synorg-member-did-placeholder"));
  didInput.className = "roster-did";
  const noteInput = input(t("synorg-roster-note-placeholder"));
  noteInput.className = "roster-note-input";
  const addBtn = text("button", t("synorg-roster-add"), "button add-member") as HTMLButtonElement;
  const status = text("p", "", "roster-status");

  const reload = refiller(list, async (into) => {
    try {
      const res = await call<{ members: Array<{ did: string; note: string }> }>("member.list");
      for (const m of res.members) {
        const line = document.createElement("div");
        line.className = "roster-row";
        line.appendChild(text("span", m.did, "member-did"));
        if (m.note) line.appendChild(text("span", m.note, "member-note"));
        const rm = text("button", t("common-remove"), "button remove-member") as HTMLButtonElement;
        const refusal = text("span", "", "member-remove-error");
        rm.onclick = async () => {
          refusal.textContent = "";
          try {
            await call("member.remove", { did: m.did });
          } catch (err) {
            // Refused while the member's credential still stands: say why on
            // this row, and leave the roster as it is.
            refusal.textContent = t("synorg-roster-not-removed", { detail: errText(err) });
            return;
          }
          await reload();
        };
        line.append(rm, refusal);
        into.appendChild(line);
      }
    } catch (err) {
      into.appendChild(text("p", t("synorg-roster-load-failed", { detail: errText(err) })));
    }
  });

  addBtn.onclick = async () => {
    status.textContent = "";
    const did = didInput.value.trim();
    if (!did) return;
    try {
      await call("member.add", { did, note: noteInput.value.trim() });
      didInput.value = "";
      noteInput.value = "";
      await reload();
    } catch (err) {
      status.textContent = t("synorg-roster-add-failed", { detail: errText(err) });
    }
  };

  await reload();
  wrap.append(list, didInput, noteInput, addBtn, status);
  return wrap;
}
