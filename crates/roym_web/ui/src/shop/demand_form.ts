// The "Redeem with this issuer's promise" action on an offering page. It
// lists the live promises this node holds from the offering's owner, takes an
// optional kind and note, and queues one signed demand.

import { errText, field, select, text } from "../dom";
import { t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { openTab } from "../navigation";
import { call } from "../rpc";

export interface HeldPromise {
  eep_id: string;
  version: number;
  state: string;
  issuer_did: string;
  currency: string;
  face_value_minor: number;
  record_id: string;
}

interface PromiseList {
  held?: HeldPromise[];
}

interface ProfileView {
  envelope?: string | null;
}

export interface DemandAction {
  ownerDid: string;
  envelope: string;
  variants: Array<{ variant_id: string; label?: { text?: string } }>;
}

function addressOf(view: ProfileView | null): string {
  if (!view?.envelope) return "";
  try {
    const env = JSON.parse(view.envelope) as { payload?: { conversation_address?: string } };
    return env.payload?.conversation_address ?? "";
  } catch {
    return "";
  }
}

function promiseLabel(item: HeldPromise): string {
  return `${formatMinor(item.face_value_minor, item.currency)} · v${item.version}`;
}

function drawForm(panel: HTMLElement, action: DemandAction, held: HeldPromise[]): void {
  panel.replaceChildren();
  const form = document.createElement("form");
  form.className = "shop-demand-form";
  form.appendChild(text("h3", t("demand-form-title"), "shop-demand-title"));

  const promise = select(
    held.map((item) => [item.eep_id + ":" + String(item.version), promiseLabel(item)]),
  );
  form.appendChild(field(t("demand-eep-label"), promise));

  let variant: HTMLSelectElement | undefined;
  if (action.variants.length > 0) {
    variant = select([
      ["", t("demand-variant-any")],
      ...action.variants.map((v): [string, string] => [v.variant_id, v.label?.text ?? v.variant_id]),
    ]);
    form.appendChild(field(t("demand-variant-label"), variant));
  }

  const note = document.createElement("textarea");
  note.className = "shop-demand-note";
  form.appendChild(field(t("demand-note-label"), note));
  form.appendChild(text("p", t("demand-note-warning"), "shop-demand-note-warning"));

  const send = text("button", t("demand-send"), "button shop-demand-send") as HTMLButtonElement;
  const error = text("p", "", "shop-demand-error");
  form.append(send, error);

  send.onclick = async () => {
    send.disabled = true;
    error.textContent = "";
    try {
      const [id, version] = promise.value.split(":");
      const profile = await call<ProfileView | null>("profile.get");
      const address = addressOf(profile);
      if (address === "") {
        error.textContent = t("demand-no-address");
        send.disabled = false;
        return;
      }
      await call("demand.send", {
        eep_id: id,
        version: Number(version),
        intent_envelope: action.envelope,
        variant_id: variant?.value ? variant.value : null,
        note: note.value.trim() === "" ? null : { lang: "en", text: note.value.trim() },
        conversation_address: address,
      });
      await openTab("wallet");
    } catch (err) {
      error.textContent = t("demand-send-failed", { detail: errText(err) });
      send.disabled = false;
    }
  };
  panel.appendChild(form);
}

/// Adds the redeem button when this node holds a live promise from the
/// offering's owner. A wallet that cannot be read adds nothing.
export async function drawDemandAction(
  host: HTMLElement,
  action: DemandAction,
): Promise<void> {
  let list: PromiseList;
  try {
    list = await call<PromiseList>("eep.list");
  } catch {
    return;
  }
  const held = (list.held ?? []).filter(
    (item) => item.state === "live" && item.issuer_did === action.ownerDid,
  );
  if (held.length === 0) return;

  const wrap = document.createElement("div");
  wrap.className = "shop-demand-action";
  const button = text(
    "button",
    t("demand-redeem-button"),
    "button shop-demand-open",
  ) as HTMLButtonElement;
  const panel = document.createElement("div");
  panel.className = "shop-demand-panel";
  button.onclick = () => {
    button.disabled = true;
    drawForm(panel, action, held);
  };
  wrap.append(button, panel);
  host.appendChild(wrap);
}
