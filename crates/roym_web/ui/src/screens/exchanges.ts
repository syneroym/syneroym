import {
  findListings,
  type MergedHit,
  type RefusedHit,
  type SourceOutcome,
} from "../exchanges/search";
import { errText, field, refiller, select, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { languageName } from "../i18n/text_lang";
import { call } from "../rpc";
import { categoryPicker } from "../taxonomy/category_picker";
import {
  offerAuthority,
  refreshTrusted,
  renderTrustedAuthorities,
} from "./trusted_authorities";
import { buildSearchKindSwitch } from "../exchanges/kind_switch";
import { buildFindQuery } from "../exchanges/query_builder";
import { rememberFriends, sourceLabels } from "../exchanges/exchange_names";
import { membershipLine, renderHitCard } from "../exchanges/hit_card";
import { renderFriendParts } from "../exchanges/friend_parts";
import { buildSortMenu } from "../exchanges/sort_menu";
import { loadPersonalSignals, rank } from "../exchanges/personal_rank";
import { sourceErrorWords } from "../exchanges/source_errors";
import { renderWantHit } from "../exchanges/want_hit";
import {
  machineNote,
  searchTargets,
  translateTexts,
  translationFailure,
} from "../translation/translation";

interface SourceRow {
  did: string;
  label: string;
  last_ok_secs?: number;
  last_error?: { kind: string; message?: string } | null;
}

export async function renderExchanges(container: HTMLElement) {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "exchanges-screen";
  box.appendChild(text("h2", t("exchanges-title")));
  box.appendChild(text("p", t("exchanges-intro"), "exchanges-intro"));

  const sourcesHost = document.createElement("div");
  sourcesHost.className = "exchanges-sources";
  box.appendChild(sourcesHost);
  const trustHost = document.createElement("div");
  trustHost.className = "trusted-authorities";
  box.appendChild(trustHost);
  void renderTrustedAuthorities(trustHost);
  const reloadTrust = async () => {
    await refreshTrusted(trustHost);
  };
  const offerHost = document.createElement("div");
  offerHost.className = "trusted-authority-offer";
  const addHost = buildAddSource(
    () => reloadSources(),
    (info) => {
      void offerAuthority(offerHost, info.address, info, () => reloadTrust());
    },
  );
  box.appendChild(addHost);
  box.appendChild(offerHost);

  let sources: SourceRow[] = [];
  let refreshMode: () => void = () => {};

  const reloadSources = refiller(sourcesHost, async (into) => {
    into.appendChild(text("h3", t("exchanges-yours-heading")));
    let rows: SourceRow[] = [];
    try {
      const res = await call<{ sources: SourceRow[] }>("exchange.sources");
      rows = res.sources ?? [];
      sources = rows;
    } catch (err) {
      into.appendChild(text("p", t("exchanges-load-failed", { detail: errText(err) })));
      return;
    }
    refreshMode();
    if (rows.length === 0) {
      into.appendChild(text("p", t("exchanges-empty"), "exchanges-empty"));
      return;
    }
    for (const row of rows) {
      sourceLabels.set(row.did, row.label);
      const line = document.createElement("div");
      line.className = "exchanges-source-row";
      line.appendChild(text("span", row.label || row.did, "source-label"));
      line.appendChild(text("span", row.did, "source-did"));
      if (row.last_error) {
        line.appendChild(
          text(
            "span",
            t("exchanges-last-error", { reason: sourceErrorWords(row.last_error.kind, row.last_error.message) }),
            "source-last-error",
          ),
        );
      } else if (row.last_ok_secs) {
        line.appendChild(text("span", t("exchanges-answered-recently"), "source-last-ok"));
      }
      const rm = text("button", t("common-remove"), "button remove-source") as HTMLButtonElement;
      rm.onclick = async () => {
        rm.disabled = true;
        try {
          await call("exchange.remove-source", { did: row.did });
          await reloadSources();
        } catch (err) {
          rm.disabled = false;
          line.appendChild(
            text("p", t("exchanges-remove-failed", { detail: errText(err) }), "row-error"),
          );
        }
      };
      line.appendChild(rm);
      into.appendChild(line);
    }
  });

  await reloadSources();
  box.appendChild(
    buildSearch(
      () => sources,
      (refresh) => {
        refreshMode = refresh;
      },
    ),
  );
  container.appendChild(box);
}

interface TrustOffer {
  address: string;
  issuer_did: string;
  name: string;
  exchange_label?: string;
}

function buildAddSource(
  onAdded: () => Promise<void>,
  onOffer: (info: TrustOffer) => void,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "add-source";
  wrap.appendChild(text("h3", t("exchanges-add-heading")));
  wrap.appendChild(text("p", t("exchanges-add-help")));
  const didInput = document.createElement("input");
  didInput.className = "add-source-did";
  didInput.placeholder = t("exchanges-add-did-placeholder");
  const labelInput = document.createElement("input");
  labelInput.className = "add-source-label";
  labelInput.placeholder = t("exchanges-add-label-placeholder");
  const addBtn = text("button", t("exchanges-add-button"), "button add-source-btn") as HTMLButtonElement;
  const status = text("p", "", "add-source-status");

  addBtn.onclick = async () => {
    status.textContent = "";
    const did = didInput.value.trim();
    if (!did) return;
    addBtn.disabled = true;
    try {
      const res = await call<{ source: SourceRow; probe: string | null }>("exchange.add-source", {
        did,
        label: labelInput.value.trim() || undefined,
      });
      if (res.probe) {
        // A probe that answered but returned no SynOrg -- stored anyway
        // (the SynOrg may be created later) but the person is told, so
        // they do not sit waiting for results that will never come.
        status.textContent = t("exchanges-added-note", { probe: res.probe });
      } else if (res.source.last_error) {
        status.textContent = t("exchanges-added-silent");
      } else {
        status.textContent = t("exchanges-added");
      }
      didInput.value = "";
      labelInput.value = "";
      await onAdded();
      try {
        const info = await call<{
          name: string;
          issuer_did?: string | null;
          policy?: { authorities?: Array<{ address: string; issuer_did: string; label: string }> };
        } | null>("exchange.probe-info", { did });
        const authority = info?.policy?.authorities?.[0];
        if (info?.issuer_did && authority?.address && authority.issuer_did) {
          const probed = await call<{
            authority: { address: string; issuer_did: string; name: string };
          }>("trust.probe", { address: authority.address });
          onOffer({
            address: probed.authority.address,
            issuer_did: probed.authority.issuer_did,
            name: probed.authority.name,
            exchange_label: authority.label || info.name,
          });
        }
      } catch {
        /* the authority can be added from the trusted list instead */
      }
    } catch (err) {
      status.textContent = t("exchanges-add-failed", { detail: errText(err) });
    }
    addBtn.disabled = false;
  };

  wrap.append(didInput, labelInput, addBtn, status);
  return wrap;
}

function buildSearch(
  getSources: () => SourceRow[],
  onModeReady: (refresh: () => void) => void,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "exchanges-search";
  wrap.appendChild(text("h3", t("exchanges-search-heading")));
  const signalsPromise = loadPersonalSignals();
  const sortMenu = buildSortMenu();
  const kindSwitch = buildSearchKindSwitch(() => {
    if (mode.value !== "") void startBrowse(mode.value, textInput.value.trim() || undefined);
  });
  wrap.appendChild(kindSwitch.element);

  const mode = select([]);
  const fillMode = () => {
    const chosen = mode.value;
    mode.replaceChildren();
    const all = document.createElement("option");
    all.value = "";
    all.textContent = t("exchanges-search-in-all");
    mode.appendChild(all);
    for (const row of getSources()) {
      const option = document.createElement("option");
      option.value = row.did;
      option.textContent = row.label || row.did;
      mode.appendChild(option);
    }
    if ([...mode.options].some((option) => option.value === chosen)) mode.value = chosen;
  };
  fillMode();
  onModeReady(fillMode);
  mode.className = "exchanges-search-in";
  wrap.appendChild(field(t("exchanges-search-in"), mode));

  const textInput = document.createElement("input");
  textInput.className = "search-text search-text-input";
  textInput.placeholder = t("exchanges-search-text-placeholder");
  const catPicker = categoryPicker({
    className: "search-categories",
    max: 1,
  });
  const help = text("p", t("exchanges-search-help"), "search-help");
  const friendsToo = document.createElement("input");
  friendsToo.type = "checkbox";
  friendsToo.checked = true;
  friendsToo.className = "search-friends-too";
  const friendsChoice = field(t("exchanges-friends-too"), friendsToo);
  const goBtn = text("button", t("exchanges-search-button"), "button run-search") as HTMLButtonElement;
  const progress = text("p", "", "search-progress");
  const results = document.createElement("div");
  results.className = "search-results";
  const refusedHost = document.createElement("div");
  refusedHost.className = "search-refused";
  const errorsHost = document.createElement("div");
  errorsHost.className = "search-source-errors";

  const browseHost = document.createElement("div");
  browseHost.className = "exchanges-browse";
  browseHost.hidden = true;
  const browsePanel = document.createElement("div");
  const browseResults = document.createElement("div");
  browseHost.append(browsePanel, browseResults);
  let browseView: { setText(text: string | undefined): Promise<void> } | null = null;
  let browseSource = "";

  const startBrowse = async (source: string, text: string | undefined) => {
    const { createExchangeBrowse } = await import("../shop/exchange_browse");
    browseSource = source;
    browseView = createExchangeBrowse({
      source,
      kind: kindSwitch.kind(),
      panel: browsePanel,
      results: browseResults,
      onBusy: (busy) => {
        goBtn.disabled = busy;
      },
      extra: (shown, card, answer) => {
        if (!shown.check.membership) return;
        const sourceEntry: MergedHit["sources"][number] = {
          source,
          record_id: shown.result.record_id,
          received_at_secs: answer.answered_at_secs,
          membership: shown.check.membership ?? null,
        };
        const hit = { issuer: shown.check.issuer ?? "" } as MergedHit;
        card.appendChild(membershipLine(sourceEntry, hit));
      },
    });
    await browseView.setText(text);
  };

  const setMode = () => {
    const browsing = mode.value !== "";
    browseHost.hidden = !browsing;
    catPicker.root.hidden = browsing;
    help.hidden = browsing;
    results.hidden = browsing;
    refusedHost.hidden = browsing;
    errorsHost.hidden = browsing;
    friendsChoice.hidden = browsing;
  };

  mode.onchange = () => {
    setMode();
    if (mode.value !== "") {
      void startBrowse(mode.value, textInput.value.trim() || undefined);
    } else {
      browseView = null;
      browseSource = "";
    }
  };

  goBtn.onclick = async () => {
    if (mode.value !== "") {
      const text = textInput.value.trim() || undefined;
      if (browseView !== null && browseSource === mode.value) {
        await browseView.setText(text);
      } else {
        await startBrowse(mode.value, text);
      }
      return;
    }
    results.replaceChildren();
    refusedHost.replaceChildren();
    errorsHost.replaceChildren();
    progress.textContent = t("exchanges-searching");
    goBtn.disabled = true;

    const query = buildFindQuery({ kind: kindSwitch.kind(), text: textInput.value.trim() || undefined, categories: catPicker.codes(), sort: sortMenu.sort() });

    try {
      const res = await findListings(query, friendsToo.checked);
      if (res.outcomes.length > 0 && res.outcomes.every((o) => o.kind === "not-started")) {
        progress.textContent = t("exchanges-search-not-started", {
          button: t("exchanges-search-button"),
        });
        return;
      }
      progress.textContent =
        res.outcomes.length === 0
          ? t("exchanges-no-sources")
          : t("exchanges-searched", { count: res.outcomes.length });
      results.replaceChildren();
      refusedHost.replaceChildren();
      errorsHost.replaceChildren();
      rememberFriends(res.outcomes);
      for (const outcome of res.outcomes) {
        renderSourceOutcome(errorsHost, outcome);
        renderFriendParts(errorsHost, outcome, res, () => ({
          kind: kindSwitch.kind(),
          text: textInput.value.trim() || undefined,
        }));
      }
      const hits = sortMenu.sort() === "for-you" ? rank(res.hits, await signalsPromise, currentLanguage()) : res.hits;
      renderHits(results, hits, res.hitsTruncated, res.runId);
      renderRefused(refusedHost, res.refused, res.refusedTruncated);
    } catch (err) {
      progress.textContent =
        err instanceof Error
          ? errText(err)
          : t("exchanges-search-failed", {
              detail: String(err),
              button: t("exchanges-search-button"),
            });
    } finally {
      goBtn.disabled = false;
    }
  };

  wrap.append(sortMenu.element, textInput, ...searchTranslateControls(textInput));
  wrap.append(catPicker.root, help, friendsChoice, goBtn, progress, results, refusedHost, errorsHost);
  wrap.append(browseHost);
  return wrap;
}

/// A language choice and a button that translates the words in the search
/// box into that language. The person sees the result in the box, and can
/// change it, before they press Search. Nothing is drawn when the node
/// cannot translate.
function searchTranslateControls(textInput: HTMLInputElement): HTMLElement[] {
  const targets = searchTargets();
  if (targets.length === 0) return [];

  const select = document.createElement("select");
  select.className = "search-translate-target";
  select.setAttribute("aria-label", t("exchanges-search-translate-target"));
  for (const target of targets) {
    const option = document.createElement("option");
    option.value = target;
    option.textContent = languageName(target);
    select.appendChild(option);
  }

  const note = text("span", "", "search-translate-note");
  const button = text("button", t("exchanges-search-translate-button"), "button search-translate") as HTMLButtonElement;
  button.type = "button";
  button.onclick = async () => {
    const words = textInput.value.trim();
    if (!words) return;
    button.disabled = true;
    note.textContent = "";
    try {
      const out = await translateTexts([words], null, select.value);
      textInput.value = out.texts[0] ?? words;
      note.textContent = machineNote(select.value, out.engine);
    } catch (err) {
      note.textContent = translationFailure(err);
    } finally {
      button.disabled = false;
    }
  };
  return [select, button, note];
}

function renderSourceOutcome(
  host: HTMLElement,
  outcome: SourceOutcome,
) {
  const clean = outcome.kind === "ok" && !outcome.truncated;
  if (clean) return;
  const line = document.createElement("div");
  line.className = "source-error-line";
  line.dataset.kind = outcome.kind === "ok" ? "truncated" : outcome.kind;
  line.appendChild(text("span", outcome.source, "source-error-did"));
  const reason =
    outcome.kind === "ok"
      ? t("exchanges-more-than-returned")
      : sourceErrorWords(outcome.kind, outcome.message);
  line.appendChild(text("span", reason, "source-error-reason"));
  host.appendChild(line);
}

function renderHits(host: HTMLElement, hits: MergedHit[], truncated: boolean, runId: string) {
  host.appendChild(text("h3", t("exchanges-results-heading")));
  if (hits.length === 0) {
    host.appendChild(text("p", t("exchanges-no-results"), "no-results"));
    return;
  }
  for (const hit of hits) {
    if (hit.kind === "want") {
      const label = sourceLabels.get(hit.sources[0]?.source ?? "");
      host.appendChild(renderWantHit(hit, runId, label));
    } else {
      host.appendChild(renderHitCard(hit, runId));
    }
  }
  if (truncated) {
    host.appendChild(text("p", t("exchanges-truncated"), "hits-truncated"));
  }
}

function renderRefused(host: HTMLElement, refused: RefusedHit[], truncated: boolean) {
  if (refused.length === 0) return;
  host.appendChild(text("h3", t("exchanges-refused-heading")));
  host.appendChild(text("p", t("exchanges-refused-intro"), "refused-intro"));
  for (const r of refused) {
    const line = document.createElement("div");
    line.className = "refused-hit";
    line.appendChild(text("div", r.reason || t("exchanges-refused-fallback"), "refused-reason"));
    line.appendChild(
      text("div", t("exchanges-served-by", { sources: r.sources.join(", ") }), "refused-sources"),
    );
    host.appendChild(line);
  }
  if (truncated) {
    host.appendChild(text("p", t("exchanges-refused-truncated"), "refused-truncated"));
  }
}
