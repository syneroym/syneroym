import { slotFromLocalDatetimes } from "./editor";
import { errText, field, input, refiller, text } from "../dom";
import { formatDateTime } from "../i18n/format";
import { t } from "../i18n/i18n";
import { call } from "../rpc";

/// The availability slots of one published listing.
export function availabilityEditor(listingId: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "availability-editor";
  wrap.appendChild(text("h4", t("listing-availability-heading")));

  const slotsHost = document.createElement("div");
  slotsHost.className = "slot-list";
  wrap.appendChild(slotsHost);

  const start = document.createElement("input");
  start.type = "datetime-local";
  const end = document.createElement("input");
  end.type = "datetime-local";
  const capacity = input(t("listing-placeholder-capacity"), "1");
  const addBtn = text("button", t("listing-add-slot"), "button add-slot") as HTMLButtonElement;
  const err = text("p", "", "slot-error");

  const reloadSlots = refiller(slotsHost, async (into) => {
    try {
      const res = await call<{
        slots: Array<{ slot_id: string; start_secs: number; end_secs: number; capacity: number }>;
      }>("availability.list", { intent_id: listingId });
      for (const s of res.slots) {
        const line = document.createElement("div");
        line.className = "slot-line";
        const startStr = formatDateTime(s.start_secs);
        const endStr = formatDateTime(s.end_secs);
        line.appendChild(
          text("span", t("listing-slot-line", { start: startStr, end: endStr, capacity: s.capacity })),
        );
        const rm = text("button", t("common-remove"), "button remove-slot") as HTMLButtonElement;
        rm.onclick = async () => {
          await call("availability.remove", { slot_id: s.slot_id });
          await reloadSlots();
        };
        line.appendChild(rm);
        into.appendChild(line);
      }
    } catch (e) {
      into.appendChild(text("p", t("listing-slots-load-failed", { detail: errText(e) })));
    }
  });

  addBtn.onclick = async () => {
    err.textContent = "";
    try {
      const slot = slotFromLocalDatetimes(start.value, end.value, capacity.value);
      await call("availability.set", { intent_id: listingId, slots: [slot] });
      await reloadSlots();
    } catch (e) {
      err.textContent = errText(e);
    }
  };

  wrap.append(
    field(t("listing-label-start"), start),
    field(t("listing-label-end"), end),
    field(t("listing-label-capacity"), capacity),
    addBtn,
    err,
  );
  void reloadSlots();
  return wrap;
}
