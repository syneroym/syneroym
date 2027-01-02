import type { ServiceLocationKind } from "../listings/editor";
import { serviceLocationEditorLabel } from "../listings/labels";
import { t } from "../i18n/i18n";
import { currencyMinorExponent, minorToDecimal, MoneyInputError, toMinorUnits } from "../money";
import { parseDateInput, toDateInputValue } from "../screens/statement";
import type { CommitmentRowFields } from "../screens/quote_terms";

/// One live EEP the form may offer as an "EEP back" line.
export interface EepReturnOption {
  eep_id: string;
  version: number;
  eep_record: string;
  face_value_minor: number;
  expires_at_secs: number;
  /// "quote-author" when this node holds it, "counterparty" when the other
  /// person does.
  giver: "quote-author" | "counterparty";
  currency: string;
  label: string;
  /// Return is the default; transfer is an EEP this node gives away.
  optionKind?: "return" | "transfer";
  issuer_did?: string;
  version_envelope?: string;
  refusals?: string[];
}

export interface RowHandles {
  element: HTMLElement;
  read: () => CommitmentRowFields | undefined;
  setDeclaredValue: (val: string) => void;
  setEepReturns: (options: EepReturnOption[]) => void;
  refreshEepReturns: () => void;
  isFirstAuthorService: boolean;
  isFirstMoney: boolean;
  userModifiedValue: boolean;
}

function buildLocationSection(
  initial: Partial<CommitmentRowFields>,
  onChanged: () => void,
) {
  const locationWrap = document.createElement("div");
  locationWrap.className = "quote-row-location-wrap";
  const whereSelect = document.createElement("select");
  const optReceiver = document.createElement("option");
  optReceiver.value = "at-receiver";
  optReceiver.textContent = serviceLocationEditorLabel("at-receiver");
  const optGiver = document.createElement("option");
  optGiver.value = "at-giver";
  optGiver.textContent = serviceLocationEditorLabel("at-giver");
  const optRem = document.createElement("option");
  optRem.value = "remote";
  optRem.textContent = serviceLocationEditorLabel("remote");
  whereSelect.append(optReceiver, optGiver, optRem);
  if (initial.where) whereSelect.value = initial.where;

  const addressWrap = document.createElement("div");
  addressWrap.className = "quote-address-wrap";
  const addressNotice = document.createElement("p");
  addressNotice.className = "address-disclosure-notice";
  addressNotice.textContent = t("quote-address-disclosure-notice");
  const addressInput = document.createElement("input");
  addressInput.placeholder = t("quote-address-placeholder");
  addressInput.className = "quote-address-input";
  if (initial.address) addressInput.value = initial.address;
  addressWrap.append(addressNotice, addressInput);

  whereSelect.onchange = () => {
    addressWrap.style.display = whereSelect.value === "at-receiver" ? "block" : "none";
    onChanged();
  };
  addressWrap.style.display = whereSelect.value === "at-receiver" ? "block" : "none";
  locationWrap.append(whereSelect, addressWrap);

  return { locationWrap, whereSelect, addressInput };
}

function buildWindowSection(
  initial: Partial<CommitmentRowFields>,
  onChanged: () => void,
) {
  const windowWrap = document.createElement("div");
  windowWrap.className = "quote-row-window-wrap";
  windowWrap.style.display = "none";
  const whenLabel = document.createElement("label");
  whenLabel.className = "quote-row-when-label";
  whenLabel.textContent = t("deal-row-when");
  const fromInput = document.createElement("input");
  fromInput.className = "quote-row-from-input";
  fromInput.type = "date";
  fromInput.placeholder = t("deal-from-secs-placeholder");
  const toInput = document.createElement("input");
  toInput.className = "quote-row-to-input";
  toInput.type = "date";
  toInput.placeholder = t("deal-to-secs-placeholder");
  if (initial.window) {
    if (initial.window.earliest_secs) {
      fromInput.value = toDateInputValue(new Date(initial.window.earliest_secs * 1000));
    }
    if (initial.window.latest_secs) {
      toInput.value = toDateInputValue(new Date(initial.window.latest_secs * 1000));
    }
  }
  fromInput.oninput = onChanged;
  toInput.oninput = onChanged;
  windowWrap.append(whenLabel, fromInput, toInput);

  return { windowWrap, fromInput, toInput };
}

/// The life and transfer choice of an `eep-issue` line. A life is a count
/// of months, not a date, and starts when the agreement forms.
function buildEepSection(initial: Partial<CommitmentRowFields>, onChanged: () => void) {
  const eepWrap = document.createElement("div");
  eepWrap.className = "quote-row-eep-wrap";
  const lifeLabel = document.createElement("label");
  lifeLabel.className = "quote-row-eep-life-label";
  lifeLabel.textContent = t("eep-life-label");
  const lifeSelect = document.createElement("select");
  lifeSelect.className = "quote-row-eep-life";
  for (const months of [1, 3, 6, 12, 24, 60]) {
    const option = document.createElement("option");
    option.value = String(months);
    option.textContent = t("eep-life-option", { count: months });
    lifeSelect.appendChild(option);
  }
  lifeSelect.value = String(initial.eepLifeMonths ?? 12);
  lifeSelect.onchange = onChanged;

  const transferLabel = document.createElement("label");
  transferLabel.className = "quote-row-eep-transferable-label";
  const transferableInput = document.createElement("input");
  transferableInput.type = "checkbox";
  transferableInput.className = "quote-row-eep-transferable";
  transferableInput.checked = initial.eepTransferable !== false;
  transferableInput.onchange = onChanged;
  transferLabel.append(transferableInput, " ", t("eep-transferable-label"));

  lifeLabel.appendChild(lifeSelect);
  eepWrap.append(lifeLabel, transferLabel);
  return { eepWrap, lifeSelect, transferableInput };
}

/// The EEP an "EEP back" line gives. The face value fills the declared value
/// and cannot be edited.
function buildEepTransferSection(onChanged: () => void) {
  const wrap = document.createElement("div");
  wrap.className = "quote-row-eep-transfer-wrap";
  wrap.style.display = "none";
  const select = document.createElement("select");
  select.className = "quote-row-eep-transfer-select";
  select.onchange = onChanged;
  wrap.appendChild(select);
  return { eepTransferWrap: wrap, eepTransferSelect: select };
}

function buildEepReturnSection(onChanged: () => void) {
  const eepReturnWrap = document.createElement("div");
  eepReturnWrap.className = "quote-row-eep-return-wrap";
  eepReturnWrap.style.display = "none";
  const select = document.createElement("select");
  select.className = "quote-row-eep-return-select";
  select.onchange = onChanged;
  eepReturnWrap.appendChild(select);
  return { eepReturnWrap, eepReturnSelect: select };
}

function buildMoneySection(
  initial: Partial<CommitmentRowFields>,
  isFirstMoney: boolean,
  getCurrency: () => string,
  onChanged: () => void,
  updateValueHint: () => void,
) {
  const moneyWrap = document.createElement("div");
  moneyWrap.className = "quote-row-money-wrap";
  let currencyInput: HTMLInputElement | undefined;
  if (isFirstMoney) {
    currencyInput = document.createElement("input");
    currencyInput.className = "quote-currency-input";
    currencyInput.placeholder = t("quote-currency-placeholder");
    currencyInput.defaultValue = getCurrency();
    currencyInput.oninput = () => {
      updateValueHint();
      onChanged();
    };
    moneyWrap.appendChild(currencyInput);
  }

  const payeeInput = document.createElement("input");
  payeeInput.placeholder = t("quote-payee-placeholder");
  if (initial.payee) payeeInput.value = initial.payee;
  payeeInput.oninput = onChanged;

  const taxInput = document.createElement("input");
  taxInput.className = "quote-tax-input";
  taxInput.placeholder = t("quote-tax-placeholder");
  if (initial.taxMinor !== undefined) {
    const exp = currencyMinorExponent(getCurrency()) ?? 2;
    taxInput.value = minorToDecimal(initial.taxMinor, exp);
  }
  taxInput.oninput = onChanged;

  const feesInput = document.createElement("input");
  feesInput.className = "quote-fees-input";
  feesInput.placeholder = t("quote-fees-placeholder");
  if (initial.feesMinor !== undefined) {
    const exp = currencyMinorExponent(getCurrency()) ?? 2;
    feesInput.value = minorToDecimal(initial.feesMinor, exp);
  }
  feesInput.oninput = onChanged;

  moneyWrap.append(payeeInput, taxInput, feesInput);
  return { moneyWrap, currencyInput, payeeInput, taxInput, feesInput };
}

function readWindowData(fromInput: HTMLInputElement, toInput: HTMLInputElement): {
  window?: { earliest_secs: number; latest_secs: number };
  error?: string;
} {
  const fromVal = fromInput.value.trim();
  const toVal = toInput.value.trim();
  if (!fromVal && !toVal) return {};
  if (!fromVal || !toVal) {
    return { error: t("deal-error-window-required") };
  }
  const fromD = parseDateInput(fromVal);
  const toD = parseDateInput(toVal);
  if (!fromD || !toD) {
    return { error: t("deal-error-window-required") };
  }
  if (fromD.getTime() > toD.getTime()) {
    return { error: t("deal-error-window-order") };
  }
  const earliest_secs = Math.floor(fromD.getTime() / 1000);
  const nextDay = new Date(toD.getFullYear(), toD.getMonth(), toD.getDate() + 1, 0, 0, 0, 0);
  const latest_secs = Math.floor(nextDay.getTime() / 1000) - 1;
  return { window: { earliest_secs, latest_secs } };
}

function readRowData(
  giverSelect: HTMLSelectElement,
  kindSelect: HTMLSelectElement,
  valueInput: HTMLInputElement,
  descInput: HTMLInputElement,
  whereSelect: HTMLSelectElement,
  addressInput: HTMLInputElement,
  fromInput: HTMLInputElement,
  toInput: HTMLInputElement,
  payeeInput: HTMLInputElement,
  taxInput: HTMLInputElement,
  feesInput: HTMLInputElement,
  lifeSelect: HTMLSelectElement,
  transferableInput: HTMLInputElement,
  eepReturnSelect: HTMLSelectElement,
  eepTransferSelect: HTMLSelectElement,
  eepOptions: () => EepReturnOption[],
  getCurrency: () => string,
): CommitmentRowFields {
  const giver = giverSelect.value as "quote-author" | "counterparty";
  const kind = kindSelect.value as
    | "service"
    | "goods"
    | "money"
    | "eep"
    | "eep-return"
    | "eep-transfer";
  const exp = currencyMinorExponent(getCurrency()) ?? 2;

  let declaredValueMinor = 0;
  let error: string | undefined;
  if (valueInput.value.trim()) {
    try {
      declaredValueMinor = toMinorUnits(valueInput.value.trim(), exp) ?? 0;
    } catch (e) {
      error = e instanceof MoneyInputError ? e.message : String(e);
    }
  }

  const res: CommitmentRowFields = {
    giver,
    kind,
    description: descInput.value.trim(),
    declaredValueMinor,
    ...(error ? { error } : {}),
  };

  if (kind === "service" && giver === "quote-author") {
    res.where = whereSelect.value as ServiceLocationKind;
    if (addressInput.value.trim()) res.address = addressInput.value.trim();
  }

  const win = readWindowData(fromInput, toInput);
  if (win.error && !res.error) res.error = win.error;
  if (win.window) res.window = win.window;

  if (kind === "eep") {
    res.eepLifeMonths = Number(lifeSelect.value) || 12;
    res.eepTransferable = transferableInput.checked;
  }

  if (kind === "eep-transfer") {
    const selected = eepTransferSelect.selectedOptions[0]?.value;
    const currency = getCurrency().trim().toUpperCase();
    const option = eepOptions().find(
      (o) =>
        `${o.eep_id}:${o.version}:${o.eep_record}` === selected &&
        o.giver === giver &&
        (o.optionKind ?? "return") === "transfer" &&
        o.currency.toUpperCase() === currency,
    );
    if (option) {
      res.eepTransfer = {
        eep_id: option.eep_id,
        version: option.version,
        eep_record: option.eep_record,
        issuer_did: option.issuer_did ?? "",
        face_value_minor: option.face_value_minor,
        version_envelope: option.version_envelope ?? "",
        refusals: option.refusals ?? [],
      };
      if (!declaredValueMinor || declaredValueMinor <= 0) {
        res.declaredValueMinor = option.face_value_minor;
      }
      if (res.declaredValueMinor > option.face_value_minor) {
        res.error = res.error ?? t("quote-eep-return-required");
      }
    } else if (!res.error) {
      res.error = t("quote-eep-return-required");
    }
  }

  if (kind === "eep-return") {
    const selected = eepReturnSelect.selectedOptions[0]?.value;
    const currency = getCurrency().trim().toUpperCase();
    const option = eepOptions().find(
      (o) =>
        `${o.eep_id}:${o.version}:${o.eep_record}` === selected &&
        o.giver === giver &&
        (o.optionKind ?? "return") === "return" &&
        o.currency.toUpperCase() === currency,
    );
    if (option) {
      res.eepReturn = {
        eep_id: option.eep_id,
        version: option.version,
        eep_record: option.eep_record,
        face_value_minor: option.face_value_minor,
      };
      res.declaredValueMinor = option.face_value_minor;
      res.description = option.label;
    } else if (!res.error) {
      res.error = t("quote-eep-return-required");
    }
  }

  if (kind === "money") {
    res.payee = payeeInput.value.trim();
    if (taxInput.value.trim()) {
      try {
        res.taxMinor = toMinorUnits(taxInput.value.trim(), exp) ?? 0;
      } catch (e) {
        if (!res.error && e instanceof MoneyInputError) res.error = e.message;
      }
    }
    if (feesInput.value.trim()) {
      try {
        res.feesMinor = toMinorUnits(feesInput.value.trim(), exp) ?? 0;
      } catch (e) {
        if (!res.error && e instanceof MoneyInputError) res.error = e.message;
      }
    }
  }

  return res;
}

function buildSelectors(
  initial: Partial<CommitmentRowFields>,
  index: number,
  offerEep: boolean,
) {
  const giverSelect = document.createElement("select");
  giverSelect.className = "quote-row-giver-select";
  const optMe = document.createElement("option");
  optMe.value = "quote-author";
  optMe.textContent = t("deal-giver-me");
  const optThem = document.createElement("option");
  optThem.value = "counterparty";
  optThem.textContent = t("deal-giver-them");
  giverSelect.append(optMe, optThem);
  giverSelect.value = initial.giver || (index === 0 ? "quote-author" : "counterparty");

  const kindSelect = document.createElement("select");
  kindSelect.className = "quote-row-kind-select";
  const optService = document.createElement("option");
  optService.value = "service";
  optService.textContent = t("deal-kind-service");
  const optGoods = document.createElement("option");
  optGoods.value = "goods";
  optGoods.textContent = t("deal-kind-goods");
  const optMoney = document.createElement("option");
  optMoney.value = "money";
  optMoney.textContent = t("deal-kind-money");
  kindSelect.append(optService, optGoods, optMoney);
  if (offerEep) {
    const optEep = document.createElement("option");
    optEep.value = "eep";
    optEep.textContent = t("deal-kind-eep");
    kindSelect.appendChild(optEep);
  }
  kindSelect.value = initial.kind || (index === 0 ? "service" : "money");

  return { giverSelect, kindSelect };
}

function buildDescAndValueInputs(
  initial: Partial<CommitmentRowFields>,
  isFirstAuthor: boolean,
  isFirstMoney: boolean,
  getCurrency: () => string,
  onChanged: () => void,
  markUserModified: () => void,
) {
  const descInput = document.createElement("input");
  descInput.className = "quote-row-desc-input";
  if (isFirstAuthor) {
    descInput.classList.add("quote-give-input");
    descInput.placeholder = t("quote-give-placeholder");
    descInput.setAttribute("aria-label", t("quote-give-label"));
  } else {
    descInput.placeholder = t("quote-give-placeholder");
  }
  if (initial.description) descInput.value = initial.description;

  const valueWrap = document.createElement("div");
  valueWrap.className = "quote-row-value-wrap";
  const valueInput = document.createElement("input");
  valueInput.className = "quote-row-value-input";
  if (isFirstMoney) {
    valueInput.classList.add("quote-amount-input");
  }
  valueInput.placeholder = t("quote-amount-placeholder");
  if (initial.declaredValueMinor !== undefined) {
    const exp = currencyMinorExponent(getCurrency()) ?? 2;
    valueInput.value = minorToDecimal(initial.declaredValueMinor, exp);
  }
  valueInput.oninput = () => {
    markUserModified();
    onChanged();
  };

  const valueHint = document.createElement("p");
  valueHint.className = "quote-row-value-hint";
  const updateValueHint = () => {
    const curr = getCurrency() || "INR";
    valueHint.textContent = t("deal-row-value-hint", { currency: curr });
  };
  updateValueHint();
  valueWrap.append(valueInput, valueHint);

  return { descInput, valueWrap, valueInput, valueHint, updateValueHint };
}

function applyRowVisibility(
  row: HTMLElement,
  kind: string,
  giver: string,
  descInput: HTMLElement,
  valueHint: HTMLElement,
  valueWrap: HTMLElement,
  locationWrap: HTMLElement,
  windowWrap: HTMLElement,
  moneyWrap: HTMLElement,
  eepWrap: HTMLElement,
  eepReturnWrap: HTMLElement,
  eepTransferWrap: HTMLElement,
  payeeInput: HTMLElement,
  whereSelect: HTMLElement,
  updateValueHint: () => void,
) {
  eepWrap.style.display = kind === "eep" ? "block" : "none";
  eepReturnWrap.style.display = kind === "eep-return" ? "block" : "none";
  eepTransferWrap.style.display = kind === "eep-transfer" ? "block" : "none";
  if (kind === "eep-transfer") {
    descInput.style.display = "none";
    valueHint.style.display = "none";
    valueWrap.style.display = "block";
    moneyWrap.style.display = "none";
    locationWrap.remove();
    windowWrap.style.display = "none";
    payeeInput.classList.remove("quote-payee-input");
    return;
  }
  if (kind === "eep-return") {
    descInput.style.display = "none";
    valueHint.style.display = "none";
    valueWrap.style.display = "block";
    moneyWrap.style.display = "none";
    locationWrap.remove();
    windowWrap.style.display = "none";
    payeeInput.classList.remove("quote-payee-input");
    return;
  }
  if (kind === "money") {
    descInput.style.display = "none";
    valueHint.style.display = "none";
    locationWrap.remove();
    windowWrap.style.display = "none";
    moneyWrap.style.display = "block";
    payeeInput.classList.add("quote-payee-input");
  } else {
    descInput.style.display = "block";
    valueHint.style.display = "block";
    updateValueHint();
    moneyWrap.style.display = "none";
    payeeInput.classList.remove("quote-payee-input");
    windowWrap.style.display = kind === "eep" ? "none" : "flex";
    if (kind === "service" && giver === "quote-author") {
      if (!row.contains(locationWrap)) {
        row.insertBefore(locationWrap, windowWrap);
      }
      locationWrap.style.display = "block";
      whereSelect.classList.add("quote-where-select");
    } else {
      locationWrap.remove();
      whereSelect.classList.remove("quote-where-select");
    }
  }
}

function wireRowEvents(
  row: HTMLElement,
  kindSelect: HTMLSelectElement,
  giverSelect: HTMLSelectElement,
  descInput: HTMLInputElement,
  valueHint: HTMLElement,
  valueWrap: HTMLElement,
  locationWrap: HTMLElement,
  windowWrap: HTMLElement,
  moneyWrap: HTMLElement,
  eepWrap: HTMLElement,
  eepReturnWrap: HTMLElement,
  eepTransferWrap: HTMLElement,
  payeeInput: HTMLInputElement,
  whereSelect: HTMLSelectElement,
  addressInput: HTMLInputElement,
  updateValueHint: () => void,
  onChanged: () => void,
): () => void {
  const updateVisibility = () => {
    applyRowVisibility(
      row,
      kindSelect.value,
      giverSelect.value,
      descInput,
      valueHint,
      valueWrap,
      locationWrap,
      windowWrap,
      moneyWrap,
      eepWrap,
      eepReturnWrap,
      eepTransferWrap,
      payeeInput,
      whereSelect,
      updateValueHint,
    );
  };

  giverSelect.onchange = () => {
    updateVisibility();
    onChanged();
  };
  kindSelect.onchange = () => {
    updateVisibility();
    onChanged();
  };
  descInput.oninput = onChanged;
  addressInput.oninput = onChanged;
  updateVisibility();
  return updateVisibility;
}

function makeRowReader(
  giverSelect: HTMLSelectElement,
  kindSelect: HTMLSelectElement,
  valueInput: HTMLInputElement,
  descInput: HTMLInputElement,
  whereSelect: HTMLSelectElement,
  addressInput: HTMLInputElement,
  fromInput: HTMLInputElement,
  toInput: HTMLInputElement,
  payeeInput: HTMLInputElement,
  taxInput: HTMLInputElement,
  feesInput: HTMLInputElement,
  lifeSelect: HTMLSelectElement,
  transferableInput: HTMLInputElement,
  eepReturnSelect: HTMLSelectElement,
  eepTransferSelect: HTMLSelectElement,
  eepOptions: () => EepReturnOption[],
  getCurrency: () => string,
): () => CommitmentRowFields {
  return () =>
    readRowData(
      giverSelect,
      kindSelect,
      valueInput,
      descInput,
      whereSelect,
      addressInput,
      fromInput,
      toInput,
      payeeInput,
      taxInput,
      feesInput,
      lifeSelect,
      transferableInput,
      eepReturnSelect,
      eepTransferSelect,
      eepOptions,
      getCurrency,
    );
}

export function createCommitmentRow(
  index: number,
  initial: Partial<CommitmentRowFields>,
  isFirstAuthor: boolean,
  isFirstMoney: boolean,
  offerEep: boolean,
  eepReturns: EepReturnOption[],
  getCurrency: () => string,
  onChanged: () => void,
  onRemove: () => void,
): RowHandles {
  const row = document.createElement("div");
  row.className = "quote-commitment-row";
  row.dataset.index = String(index);

  let userModifiedValue = false;
  let eepOptions = eepReturns;
  const { giverSelect, kindSelect } = buildSelectors(initial, index, offerEep);
  const { descInput, valueWrap, valueInput, valueHint, updateValueHint } = buildDescAndValueInputs(
    initial,
    isFirstAuthor,
    isFirstMoney,
    getCurrency,
    onChanged,
    () => {
      userModifiedValue = true;
    },
  );

  const { locationWrap, whereSelect, addressInput } = buildLocationSection(initial, onChanged);
  const { windowWrap, fromInput, toInput } = buildWindowSection(initial, onChanged);
  const { eepWrap, lifeSelect, transferableInput } = buildEepSection(initial, onChanged);
  const { eepReturnWrap, eepReturnSelect } = buildEepReturnSection(onChanged);
  const { eepTransferWrap, eepTransferSelect } = buildEepTransferSection(onChanged);
  const { moneyWrap, payeeInput, taxInput, feesInput } = buildMoneySection(
    initial,
    isFirstMoney,
    getCurrency,
    onChanged,
    updateValueHint,
  );

  const selectedEepReturn = () => {
    const value = eepReturnSelect.selectedOptions[0]?.value;
    const currency = getCurrency().trim().toUpperCase();
    return eepOptions.find(
      (o) =>
        `${o.eep_id}:${o.version}:${o.eep_record}` === value &&
        o.giver === giverSelect.value &&
        (o.optionKind ?? "return") === "return" &&
        o.currency.toUpperCase() === currency,
    );
  };
  const selectedEepTransfer = () => {
    const value = eepTransferSelect.selectedOptions[0]?.value;
    const currency = getCurrency().trim().toUpperCase();
    return eepOptions.find(
      (o) =>
        `${o.eep_id}:${o.version}:${o.eep_record}` === value &&
        o.giver === giverSelect.value &&
        o.optionKind === "transfer" &&
        o.currency.toUpperCase() === currency,
    );
  };

  const syncEepReturnValue = () => {
    if (kindSelect.value !== "eep-return") return;
    const option = selectedEepReturn();
    if (!option) return;
    const exp = currencyMinorExponent(getCurrency()) ?? 2;
    valueInput.value = minorToDecimal(option.face_value_minor, exp);
    valueInput.readOnly = true;
  };

  const fillEepReturnOptions = () => {
    const previous = eepReturnSelect.value;
    const currency = getCurrency().trim().toUpperCase();
    const forGiver = eepOptions.filter(
      (o) =>
        o.giver === giverSelect.value &&
        (o.optionKind ?? "return") === "return" &&
        o.currency.toUpperCase() === currency,
    );
    const forTransfer = eepOptions.filter(
      (o) =>
        o.giver === giverSelect.value &&
        o.optionKind === "transfer" &&
        o.currency.toUpperCase() === currency,
    );
    const previousTransfer = eepTransferSelect.value;
    eepTransferSelect.replaceChildren();
    for (const option of forTransfer) {
      const el = document.createElement("option");
      el.value = `${option.eep_id}:${option.version}:${option.eep_record}`;
      el.textContent = option.label;
      eepTransferSelect.appendChild(el);
    }
    if (
      previousTransfer &&
      forTransfer.some((o) => `${o.eep_id}:${o.version}:${o.eep_record}` === previousTransfer)
    ) {
      eepTransferSelect.value = previousTransfer;
    }
    const existingTransfer = kindSelect.querySelector<HTMLOptionElement>('option[value="eep-transfer"]');
    if (forTransfer.length > 0 && !existingTransfer) {
      const el = document.createElement("option");
      el.value = "eep-transfer";
      el.textContent = t("deal-kind-eep-transfer");
      kindSelect.appendChild(el);
    } else if (forTransfer.length === 0 && existingTransfer) {
      existingTransfer.remove();
      if (kindSelect.value === "eep-transfer") kindSelect.value = "goods";
    }
    if (initial.kind === "eep-transfer" && forTransfer.length > 0) {
      kindSelect.value = "eep-transfer";
      const wanted = selectedEepTransfer();
      if (wanted) {
        eepTransferSelect.value = `${wanted.eep_id}:${wanted.version}:${wanted.eep_record}`;
      }
    }
    eepReturnSelect.replaceChildren();
    for (const option of forGiver) {
      const el = document.createElement("option");
      el.value = `${option.eep_id}:${option.version}:${option.eep_record}`;
      el.textContent = option.label;
      eepReturnSelect.appendChild(el);
    }
    if (
      previous &&
      forGiver.some((o) => `${o.eep_id}:${o.version}:${o.eep_record}` === previous)
    ) {
      eepReturnSelect.value = previous;
    }
    const existing = kindSelect.querySelector<HTMLOptionElement>('option[value="eep-return"]');
    if (forGiver.length > 0 && !existing) {
      const el = document.createElement("option");
      el.value = "eep-return";
      el.textContent = t("deal-kind-eep-back");
      kindSelect.appendChild(el);
    } else if (forGiver.length === 0 && existing) {
      existing.remove();
      if (kindSelect.value === "eep-return") kindSelect.value = "goods";
    }
    if (initial.kind === "eep-return" && forGiver.length > 0) {
      kindSelect.value = "eep-return";
    }
    syncEepReturnValue();
  };

  const removeBtn = document.createElement("button");
  removeBtn.type = "button";
  removeBtn.className = "button quote-row-remove-button";
  removeBtn.textContent = t("deal-remove-line");
  removeBtn.onclick = onRemove;

  row.append(
    giverSelect,
    kindSelect,
    descInput,
    valueWrap,
    windowWrap,
    moneyWrap,
    eepWrap,
    eepReturnWrap,
    eepTransferWrap,
    removeBtn,
  );

  const updateVisibility = wireRowEvents(
    row,
    kindSelect,
    giverSelect,
    descInput,
    valueHint,
    valueWrap,
    locationWrap,
    windowWrap,
    moneyWrap,
    eepWrap,
    eepReturnWrap,
    eepTransferWrap,
    payeeInput,
    whereSelect,
    addressInput,
    updateValueHint,
    onChanged,
  );
  fillEepReturnOptions();
  giverSelect.addEventListener("change", () => {
    fillEepReturnOptions();
    updateVisibility();
  });
  kindSelect.addEventListener("change", () => {
    valueInput.readOnly = kindSelect.value === "eep-return";
    syncEepReturnValue();
    if (kindSelect.value === "eep-transfer") {
      const option = selectedEepTransfer();
      if (option) {
        const exp = currencyMinorExponent(getCurrency()) ?? 2;
        valueInput.value = minorToDecimal(option.face_value_minor, exp);
      }
    }
  });
  eepReturnSelect.addEventListener("change", syncEepReturnValue);

  return {
    element: row,
    read: makeRowReader(
      giverSelect,
      kindSelect,
      valueInput,
      descInput,
      whereSelect,
      addressInput,
      fromInput,
      toInput,
      payeeInput,
      taxInput,
      feesInput,
      lifeSelect,
      transferableInput,
      eepReturnSelect,
      eepTransferSelect,
      () => eepOptions,
      getCurrency,
    ),
    setDeclaredValue: (v: string) => {
      valueInput.value = v;
    },
    setEepReturns: (options: EepReturnOption[]) => {
      eepOptions = options;
      fillEepReturnOptions();
      updateVisibility();
    },
    refreshEepReturns: () => {
      fillEepReturnOptions();
      updateVisibility();
    },
    isFirstAuthorService: isFirstAuthor,
    isFirstMoney,
    get userModifiedValue() {
      return userModifiedValue;
    },
  };
}
