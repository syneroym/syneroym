// The want editor: the Q6 fields, one approximate area, and the address
// warning under the area and description.

import { checkbox, errText, field, input, select, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { categoryPicker } from "../taxonomy/category_picker";
import { attributesSection } from "../listings/attributes_section";
import { toMinorUnits, currencyMinorExponent } from "../money";
import { call, RpcError, refusalCode } from "../rpc";

export interface WantEditor {
  element: HTMLElement;
  reset: () => void;
}

function numberOr(value: string, fallback: number): number {
  const n = Number(value);
  return Number.isFinite(n) ? n : fallback;
}

function refusalMessage(err: unknown): string {
  if (err instanceof RpcError) {
    switch (refusalCode(err)) {
      case "want-required":
        return t("want-error-required");
      case "want-description":
        return t("want-error-description");
      case "want-categories":
      case "accepts-categories":
        return t("want-error-categories");
      case "want-gives":
        return t("want-error-gives");
      case "want-area":
        return t("want-error-area");
      case "want-close-time":
        return t("want-error-close-time");
      case "want-window":
        return t("want-error-window");
      case "want-budget":
        return t("want-error-budget");
      default:
        return errText(err);
    }
  }
  return t("want-save-failed", { detail: errText(err) });
}

export function buildWantEditor(onSaved: () => Promise<void>): WantEditor {
  const root = document.createElement("div");
  root.className = "want-editor";
  root.appendChild(text("h3", t("want-editor-heading")));

  const title = input(t("want-title-placeholder"));
  title.className = "want-title-input";
  const summary = input(t("want-summary-placeholder"));
  summary.className = "want-summary-input";
  const attributes = attributesSection();
  const categories = categoryPicker({
    className: "want-categories",
    max: 8,
    onChange: (codes) => attributes.setCategories(codes),
  });
  const description = document.createElement("textarea");
  description.className = "want-description-input";
  description.placeholder = t("want-description-placeholder");
  const descriptionWarning = text(
    "p",
    t("want-address-warning"),
    "want-address-warning want-description-warning",
  );
  const descriptionField = document.createElement("label");
  descriptionField.className = "field want-description-field";
  descriptionField.append(text("span", t("want-field-description")), description, descriptionWarning);

  const areaKind = select([
    ["named", t("want-area-named")],
    ["circle", t("want-area-circle")],
  ]);
  areaKind.className = "want-area-kind";
  const areaLabel = input(t("want-area-label-placeholder"));
  areaLabel.className = "want-area-label";
  const areaLat = input(t("want-area-lat-placeholder"));
  areaLat.className = "want-area-lat";
  const areaLon = input(t("want-area-lon-placeholder"));
  areaLon.className = "want-area-lon";
  const areaRadius = input(t("want-area-radius-placeholder"), "5000");
  areaRadius.className = "want-area-radius";
  const namedBox = field(t("want-field-area-label"), areaLabel);
  namedBox.className = "field want-area-named-field";
  const circleBox = document.createElement("div");
  circleBox.className = "want-area-circle-fields";
  circleBox.append(
    field(t("want-field-lat"), areaLat),
    field(t("want-field-lon"), areaLon),
    field(t("want-field-radius"), areaRadius),
  );
  const areaField = document.createElement("div");
  areaField.className = "want-area-field";
  areaField.append(
    field(t("want-field-area"), areaKind),
    namedBox,
    circleBox,
    text("p", t("want-address-warning"), "want-address-warning want-area-warning"),
  );
  const syncArea = () => {
    namedBox.hidden = areaKind.value !== "named";
    circleBox.hidden = areaKind.value !== "circle";
  };
  areaKind.onchange = syncArea;
  syncArea();

  const windowEarliest = input(t("want-window-earliest-placeholder"));
  windowEarliest.className = "want-window-earliest";
  const windowLatest = input(t("want-window-latest-placeholder"));
  windowLatest.className = "want-window-latest";
  const close = input(t("want-close-placeholder"));
  close.className = "want-close-input";

  const givesCurrency = checkbox(t("want-gives-currency"), true);
  givesCurrency.box.className = "want-gives-currency";
  const givesEep = checkbox(t("want-gives-eep"), false);
  givesEep.box.className = "want-gives-eep";
  const givesGoods = checkbox(t("want-gives-goods"), false);
  givesGoods.box.className = "want-gives-goods";
  const givesKinds = document.createElement("div");
  givesKinds.className = "want-gives-kinds want-gives-kind";
  givesKinds.append(givesCurrency.wrap, givesEep.wrap, givesGoods.wrap);
  const givesCategories = input(t("want-gives-categories-placeholder"));
  givesCategories.className = "want-gives-categories";
  const givesField = field(t("want-field-gives"), givesKinds);
  givesField.append(givesCategories);
  const syncGivesCategories = () => {
    givesCategories.hidden = !givesGoods.box.checked;
  };
  givesGoods.box.onchange = syncGivesCategories;
  syncGivesCategories();

  const notify = checkbox(t("want-field-notify"), true);
  notify.box.className = "want-notify";

  const budgetEnabled = document.createElement("input");
  budgetEnabled.type = "checkbox";
  budgetEnabled.className = "want-budget-enabled";
  const budgetCurrency = input(t("want-budget-currency-placeholder"), "INR");
  budgetCurrency.className = "want-budget-currency";
  const budgetMax = input(t("want-budget-max-placeholder"));
  budgetMax.className = "want-budget-max";
  const budgetBox = document.createElement("div");
  budgetBox.className = "want-budget-fields";
  const budgetLabel = document.createElement("label");
  budgetLabel.className = "checkbox-field";
  budgetLabel.append(budgetEnabled, text("span", t("want-field-budget")));
  budgetBox.append(
    budgetLabel,
    field(t("want-field-budget-currency"), budgetCurrency),
    field(t("want-field-budget-max"), budgetMax),
  );

  const submit = text("button", t("want-editor-submit"), "button want-editor-submit") as HTMLButtonElement;
  const err = text("p", "", "want-editor-error");

  const fillDefaults = () => {
    const now = Math.floor(Date.now() / 1000);
    windowEarliest.value = String(now + 60);
    windowLatest.value = String(now + 1200);
    close.value = String(now + 86_400);
  };

  const reset = () => {
    title.value = "";
    summary.value = "";
    categories.clear();
    attributes.setCategories([]);
    description.value = "";
    areaKind.value = "named";
    areaLabel.value = "";
    areaLat.value = "";
    areaLon.value = "";
    areaRadius.value = "5000";
    givesCurrency.box.checked = true;
    givesEep.box.checked = false;
    givesGoods.box.checked = false;
    givesCategories.value = "";
    syncGivesCategories();
    budgetEnabled.checked = false;
    budgetCurrency.value = "INR";
    budgetMax.value = "";
    notify.box.checked = true;
    err.textContent = "";
    fillDefaults();
    syncArea();
  };
  fillDefaults();

  submit.onclick = async () => {
    err.textContent = "";
    const titleText = title.value.trim();
    const descriptionText = description.value.trim();
    const chosenCategories = categories.codes();
    if (!titleText) {
      err.textContent = t("want-error-title");
      return;
    }
    if (!descriptionText) {
      err.textContent = t("want-error-description");
      return;
    }
    if (chosenCategories.length === 0 || chosenCategories.length > 8) {
      err.textContent = t("want-error-categories");
      return;
    }
    let area: Record<string, unknown>;
    if (areaKind.value === "circle") {
      const lat = Number(areaLat.value.trim());
      const lon = Number(areaLon.value.trim());
      const radius = numberOr(areaRadius.value.trim(), 0);
      if (!Number.isFinite(lat) || !Number.isFinite(lon) || radius < 1_000) {
        err.textContent = t("want-error-area");
        return;
      }
      area = {
        kind: "circle",
        lat_e6: Math.round(lat / 0.01) * 10_000,
        lon_e6: Math.round(lon / 0.01) * 10_000,
        radius_m: Math.round(radius),
      };
    } else {
      const label = areaLabel.value.trim();
      if (!label) {
        err.textContent = t("want-error-area");
        return;
      }
      area = { kind: "named", label };
    }
    const earliest = Number(windowEarliest.value.trim());
    const latest = Number(windowLatest.value.trim());
    const closes = Number(close.value.trim());
    if (!Number.isFinite(earliest) || !Number.isFinite(latest) || latest < earliest) {
      err.textContent = t("want-error-window");
      return;
    }
    if (!Number.isFinite(closes) || closes <= 0) {
      err.textContent = t("want-error-close-time");
      return;
    }
    const gives: Record<string, unknown>[] = [];
    if (givesCurrency.box.checked) gives.push({ kind: "currency", methods: [] });
    if (givesEep.box.checked) gives.push({ kind: "eep" });
    if (givesGoods.box.checked) {
      gives.push({
        kind: "goods-or-service",
        categories: givesCategories.value
          .split(",")
          .map((s) => s.trim().toLowerCase())
          .filter(Boolean),
      });
    }
    const want: Record<string, unknown> = {
      description: { lang: currentLanguage(), text: descriptionText },
      required_attributes: attributes.read(),
      area,
      window: { earliest_secs: earliest, latest_secs: latest },
      closes_at_secs: closes,
      gives,
    };
    if (budgetEnabled.checked) {
      const cur = budgetCurrency.value.trim().toUpperCase();
      const exp = currencyMinorExponent(cur);
      if (!cur || exp === undefined) {
        err.textContent = t("want-error-budget");
        return;
      }
      let minor: number | undefined;
      try {
        minor = toMinorUnits(budgetMax.value.trim(), exp);
      } catch {
        minor = undefined;
      }
      if (minor === undefined || minor <= 0) {
        err.textContent = t("want-error-budget");
        return;
      }
      want.budget = { currency: cur, max_minor: minor };
    }
    submit.disabled = true;
    try {
      await call("intent.set", {
        kind: "want",
        title: titleText,
        summary: summary.value.trim(),
        lang: currentLanguage(),
        categories: chosenCategories,
        notify: notify.box.checked,
        want,
      });
      reset();
      await onSaved();
    } catch (e) {
      err.textContent = refusalMessage(e);
    } finally {
      submit.disabled = false;
    }
  };

  root.append(
    field(t("want-field-title"), title),
    field(t("want-field-summary"), summary),
    field(t("want-field-categories"), categories.root),
    attributes.element,
    descriptionField,
    areaField,
    field(t("want-field-window-earliest"), windowEarliest),
    field(t("want-field-window-latest"), windowLatest),
    field(t("want-field-close"), close),
    givesField,
    notify.wrap,
    budgetBox,
    submit,
    err,
  );
  return { element: root, reset };
}
