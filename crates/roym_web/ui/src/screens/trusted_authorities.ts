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
/// issuer DID; an issuer already trusted at another address is refused.
export function renderTrustedAuthorities(host: HTMLElement): Promise<void> {
  return refiller(host, async (into) => {
    into.appendChild(text("h3", t("exchanges-trust-heading")));
    let rows: TrustedAuthority[] = [];
    try {
      const res = await call<{ authorities: TrustedAuthority[] }>("trust.list");
      rows = res.authorities ?? [];
    } catch {
      rows = [];
    }
    if (rows.length === 0) {
      into.appendChild(text("p", t("exchanges-trust-empty"), "trust-empty"));
      return;
    }
    for (const row of rows) {
      const line = document.createElement("div");
      line.className = "trust-authority-row";
      line.appendChild(text("span", row.name, "trust-authority-name"));
      line.appendChild(
        text("span", t("exchanges-trust-issuer", { issuer: row.issuer_did }), "trust-authority-issuer"),
      );
      line.appendChild(
        text("span", t("exchanges-trust-address", { address: row.address }), "trust-authority-address"),
      );
      const remove = text("button", t("exchanges-trust-remove"), "button remove-trust") as HTMLButtonElement;
      remove.onclick = async () => {
        remove.disabled = true;
        try {
          await call("trust.remove", { issuer_did: row.issuer_did });
          await refreshTrusted(host);
        } catch (err) {
          remove.disabled = false;
          line.appendChild(
            text("p", t("exchanges-trust-remove-failed", { detail: errText(err) }), "row-error"),
          );
        }
      };
      line.appendChild(remove);
      into.appendChild(line);
    }
  })();
}

export async function refreshTrusted(host: HTMLElement): Promise<void> {
  host.replaceChildren();
  await renderTrustedAuthorities(host);
}

/// Offers an authority found through a newly added exchange. The box starts
/// unticked and shows the authority's full DID; the name comes from the
/// authority's own `membership.info`, and the exchange's own label is shown
/// separately as what the exchange calls it. An issuer already on the
/// trusted list is not offered again.
export async function offerAuthority(
  host: HTMLElement,
  address: string,
  info: { name: string; issuer_did: string; exchange_label?: string },
  onTrusted: () => Promise<void>,
): Promise<void> {
  host.replaceChildren();
  const existing = (await loadTrustedAuthorities()).find(
    (row) => row.issuer_did === info.issuer_did,
  );
  if (existing) {
    host.appendChild(
      text(
        "p",
        t("exchanges-trust-already", { name: info.name }),
        "trust-offer-already",
      ),
    );
    return;
  }
  const box = document.createElement("div");
  box.className = "trust-offer";
  box.appendChild(
    text(
      "p",
      t("exchanges-trust-offer", { name: info.name }),
      "trust-offer-line",
    ),
  );
  if (info.exchange_label) {
    box.appendChild(
      text(
        "p",
        t("exchanges-trust-offer-exchange-label", { label: info.exchange_label }),
        "trust-offer-exchange-label",
      ),
    );
  }
  box.appendChild(
    text(
      "p",
      t("exchanges-trust-offer-did", { issuer: info.issuer_did }),
      "trust-offer-did",
    ),
  );
  const label = document.createElement("label");
  const tick = document.createElement("input");
  tick.type = "checkbox";
  tick.className = "trust-offer-tick";
  label.append(tick, text("span", t("exchanges-trust-confirm")));
  const status = text("p", "", "trust-offer-status");
  tick.onchange = async () => {
    if (!tick.checked) return;
    tick.disabled = true;
    try {
      await call("trust.add", { address, issuer_did: info.issuer_did });
      status.textContent = t("exchanges-trust-added", { name: info.name });
      await onTrusted();
    } catch (err) {
      tick.disabled = false;
      tick.checked = false;
      status.textContent = t("exchanges-trust-add-failed", { detail: errText(err) });
    }
  };
  box.append(label, status);
  host.appendChild(box);
}
