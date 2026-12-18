import { errText, field, input, refiller, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";

interface ReaderRow {
  address: string;
  label: string;
  added_at_secs: number;
}

/// The exchanges, on this node or another, that may read this membership
/// authority's changes. An exchange that is not on the list cannot list the
/// authority's members.
export async function buildReadersPanel(): Promise<HTMLElement> {
  const wrap = document.createElement("div");
  wrap.className = "synorg-readers";
  wrap.appendChild(text("h3", t("synorg-readers-heading")));
  wrap.appendChild(text("p", t("synorg-readers-help"), "readers-help"));
  wrap.appendChild(text("p", t("synorg-readers-removal-note"), "readers-removal-note"));

  const list = document.createElement("div");
  list.className = "reader-list";
  const address = input(t("synorg-readers-address-placeholder"));
  address.className = "reader-address";
  const label = input(t("synorg-readers-label-placeholder"));
  label.className = "reader-label";
  const addBtn = text("button", t("synorg-readers-add"), "button add-reader") as HTMLButtonElement;
  const status = text("p", "", "reader-status");

  const reload = refiller(list, async (into) => {
    try {
      const res = await call<{ readers: ReaderRow[] }>("membership.readers");
      if (res.readers.length === 0) {
        into.appendChild(text("p", t("synorg-readers-empty"), "reader-empty"));
      }
      for (const reader of res.readers) {
        const line = document.createElement("div");
        line.className = "reader-row";
        line.appendChild(text("span", reader.address, "reader-did"));
        if (reader.label) line.appendChild(text("span", reader.label, "reader-label-text"));
        const remove = text("button", t("common-remove"), "button remove-reader") as HTMLButtonElement;
        const error = text("span", "", "reader-remove-error");
        remove.onclick = async () => {
          error.textContent = "";
          remove.disabled = true;
          try {
            await call("membership.remove-reader", { address: reader.address });
          } catch (err) {
            remove.disabled = false;
            error.textContent = t("synorg-readers-remove-failed", { detail: errText(err) });
            return;
          }
          await reload();
        };
        line.append(remove, error);
        into.appendChild(line);
      }
    } catch (err) {
      into.appendChild(text("p", t("synorg-readers-load-failed", { detail: errText(err) })));
    }
  });

  addBtn.onclick = async () => {
    status.textContent = "";
    const value = address.value.trim();
    if (!value) return;
    addBtn.disabled = true;
    try {
      await call("membership.add-reader", { address: value, label: label.value.trim() });
      address.value = "";
      label.value = "";
      await reload();
    } catch (err) {
      status.textContent = t("synorg-readers-add-failed", { detail: errText(err) });
    }
    addBtn.disabled = false;
  };

  await reload();
  wrap.append(
    list,
    field(t("synorg-readers-address-placeholder"), address),
    field(t("synorg-readers-label-placeholder"), label),
    addBtn,
    status,
  );
  return wrap;
}
