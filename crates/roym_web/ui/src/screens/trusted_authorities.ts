import { errText, refiller, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";

export interface TrustedAuthority {
  issuer_did: string;
  address: string;
  name: string;
}

export async function loadTrustedAuthorities(): Promise<TrustedAuthority[]> {
  try {
    const res = await call<{ authorities: TrustedAuthority[] }>("trust.list");
    return res.authorities ?? [];
  } catch {
    return [];
  }
}

/// The person's trusted membership authorities. A row is keyed by its
/// issuer DID; adding the same issuer again replaces its address.
export function renderTrustedAuthorities(host: HTMLElement): void {
  void refiller(host, async (into) => {
    into.appendChild(text("h3", t("directory-trust-heading")));
    let rows: TrustedAuthority[] = [];
    try {
      const res = await call<{ authorities: TrustedAuthority[] }>("trust.list");
      rows = res.authorities ?? [];
    } catch {
      rows = [];
    }
    if (rows.length === 0) {
      into.appendChild(text("p", t("directory-trust-empty"), "trust-empty"));
      return;
    }
    for (const row of rows) {
      const line = document.createElement("div");
      line.className = "trust-authority-row";
      line.appendChild(text("span", row.name, "trust-authority-name"));
      line.appendChild(
        text("span", t("directory-trust-issuer", { issuer: row.issuer_did }), "trust-authority-issuer"),
      );
      line.appendChild(
        text("span", t("directory-trust-address", { address: row.address }), "trust-authority-address"),
      );
      const remove = text("button", t("directory-trust-remove"), "button remove-trust") as HTMLButtonElement;
      remove.onclick = async () => {
        remove.disabled = true;
        try {
          await call("trust.remove", { issuer_did: row.issuer_did });
          await refreshTrusted(host);
        } catch (err) {
          remove.disabled = false;
          line.appendChild(
            text("p", t("directory-trust-remove-failed", { detail: errText(err) }), "row-error"),
          );
        }
      };
      line.appendChild(remove);
      into.appendChild(line);
    }
  });
}

export async function refreshTrusted(host: HTMLElement): Promise<void> {
  host.replaceChildren();
  renderTrustedAuthorities(host);
  await Promise.resolve();
}

/// Offers the authority a newly added exchange reports about itself. The
/// box starts unticked and shows the authority's full DID; the name is
/// labelled as what the exchange reports about itself.
export function offerAuthority(
  host: HTMLElement,
  address: string,
  info: { name: string; issuer_did: string },
  onTrusted: () => Promise<void>,
): void {
  host.replaceChildren();
  const box = document.createElement("div");
  box.className = "trust-offer";
  box.appendChild(
    text(
      "p",
      t("directory-trust-offer", { name: info.name }),
      "trust-offer-line",
    ),
  );
  box.appendChild(
    text(
      "p",
      t("directory-trust-offer-did", { issuer: info.issuer_did }),
      "trust-offer-did",
    ),
  );
  const label = document.createElement("label");
  const tick = document.createElement("input");
  tick.type = "checkbox";
  tick.className = "trust-offer-tick";
  label.append(tick, text("span", t("directory-trust-confirm")));
  const status = text("p", "", "trust-offer-status");
  tick.onchange = async () => {
    if (!tick.checked) return;
    tick.disabled = true;
    try {
      await call("trust.add", { address });
      status.textContent = t("directory-trust-added", { name: info.name });
      await onTrusted();
    } catch (err) {
      tick.disabled = false;
      tick.checked = false;
      status.textContent = t("directory-trust-add-failed", { detail: errText(err) });
    }
  };
  box.append(label, status);
  host.appendChild(box);
}
