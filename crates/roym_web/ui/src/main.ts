import "./boot-csp";
import sampleCards from "./cards/samples.json";
import { renderCard } from "./cards/render";
import { renderRefusedCard } from "./cards/refused";
import { errText, text } from "./dom";
import { initLanguage, t } from "./i18n/i18n";
import { languagePicker } from "./i18n/picker";
import { startFeed } from "./events";
import { renderBackup } from "./screens/backup";
import { renderContacts } from "./screens/contacts";
import { renderExchanges } from "./screens/exchanges";
import { createMatchesBadge } from "./matches/badge";
import { renderGroups } from "./screens/groups";
import { renderMemberships } from "./screens/memberships";
import {
  messageElement,
  openDeclineDialog,
  openQuoteForm,
  renderCardActions,
  renderMessages,
} from "./screens/messages";
import { setTabOpener, type TabKey, type TabOpener, type TabStateMap } from "./navigation";
import { renderProfile } from "./screens/profile";
import { renderSafety } from "./screens/safety";
import { renderSetup } from "./screens/setup";
import { renderStatement } from "./screens/statement";
import { renderSynOrg } from "./screens/synorg";
import { pendingEnrolment } from "./session/enrolment";
import { startTranslation } from "./translation/translation";
import {
  authHeaders,
  fetchMethods,
  hasStoredKey,
  loginWithBundle,
  loginWithStoredKey,
  logout,
  storedToken,
  whoami,
  type SessionKeyBundle,
} from "./session/login";

import { renderAgreementPanel, renderAgreementPanelView } from "./deals/agreement_panel";
import { renderVersionSummary, versionSummary } from "./deals/version_summary";

declare global {
  interface Window {
    RoymRegistry?: {
      renderCard: typeof renderCard;
      renderRefusedCard: typeof renderRefusedCard;
    };
    RoymSession?: {
      storedToken: typeof storedToken;
      authHeaders: typeof authHeaders;
      whoami: typeof whoami;
    };
    RoymMessages?: {
      openQuoteForm: typeof openQuoteForm;
      openDeclineDialog: typeof openDeclineDialog;
      renderCardActions: typeof renderCardActions;
      messageElement: typeof messageElement;
    };
    RoymDeals?: {
      renderAgreementPanel: typeof renderAgreementPanel;
      renderAgreementPanelView: typeof renderAgreementPanelView;
      versionSummary: typeof versionSummary;
      renderVersionSummary: typeof renderVersionSummary;
      renderStatement: typeof renderStatement;
    };
  }
}

// Test hook: lets the e2e suite call the real card renderer directly with a
// crafted fixture, instead of only ever seeing the sample gallery below.
window.RoymRegistry = { renderCard, renderRefusedCard };
window.RoymSession = { storedToken, authHeaders, whoami };
window.RoymMessages = {
  openQuoteForm,
  openDeclineDialog,
  renderCardActions,
  messageElement,
};
window.RoymDeals = {
  renderAgreementPanel,
  renderAgreementPanelView,
  versionSummary,
  renderVersionSummary,
  renderStatement,
};

async function main() {
  // First, so everything below is drawn in the Hub language. It never
  // rejects: a catalog that cannot load leaves the Hub in English.
  await initLanguage();
  document.title = t("hub-title");

  const app = document.getElementById("app");
  if (!app) return;

  const title = document.createElement("h1");
  title.textContent = t("hub-title");
  app.appendChild(title);

  const sessionBar = document.createElement("div");
  sessionBar.className = "session-bar";
  app.appendChild(sessionBar);

  const contentArea = document.createElement("div");
  contentArea.className = "content-area";
  app.appendChild(contentArea);

  // Check current session. No token, a 401, or a restarted substrate is an
  // ordinary "log in again" state, never an error banner.
  const whoamiData = await whoami();

  const did = whoamiData?.person_did;
  // Every screen draws from the list of languages the node can translate
  // into, so it is asked for first, once.
  await startTranslation(Boolean(did));
  if (did) {
    const didSpan = document.createElement("span");
    didSpan.textContent = t("session-logged-in", { did, auth: whoamiData?.auth || "delegated" });
    sessionBar.appendChild(didSpan);

    const logoutBtn = document.createElement("button");
    logoutBtn.className = "button";
    logoutBtn.textContent = t("session-logout");
    logoutBtn.onclick = async () => {
      await logout();
      window.location.reload();
    };
    sessionBar.appendChild(logoutBtn);
    sessionBar.appendChild(languagePicker());

    const pending = await pendingEnrolment();
    if (pending.length === 0) {
      renderTabs(contentArea, did);
    } else {
      await renderSetup(contentArea, () => renderTabs(contentArea, did), pending);
    }
  } else {
    const anonSpan = document.createElement("span");
    anonSpan.textContent = t("session-anonymous");
    sessionBar.appendChild(anonSpan);
    sessionBar.appendChild(languagePicker());
    await renderLogin(contentArea);
  }
}

async function renderTabs(container: HTMLElement, did: string) {
  startFeed();
  container.replaceChildren();

  const nav = document.createElement("div");
  nav.className = "tab-nav";
  nav.style.display = "flex";
  nav.style.gap = "12px";
  nav.style.marginBottom = "16px";

  let tabContainer = document.createElement("div");
  tabContainer.className = "tab-content";
  container.appendChild(nav);
  container.appendChild(tabContainer);

  // Each tab gets its own fresh container that replaces the old one. A
  // screen that is still loading (it awaits the node before it appends)
  // then writes into a container that is already detached, so a quick tab
  // click can never leave two screens in the page.
  type TabRenderers = {
    [K in TabKey]: (host: HTMLElement, initial?: TabStateMap[K]) => Promise<void>;
  };

  const tabRenderers: TabRenderers = {
    profile: renderProfile,
    contacts: renderContacts,
    messages: (host, initial) => renderMessages(host, undefined, initial),
    groups: renderGroups,
    listings: (host) => import("./screens/listings").then((m) => m.renderListings(host, did)),
    wants: (host) => import("./wants/screen").then((m) => m.renderWants(host, did)),
    matches: (host) => import("./matches/screen").then((m) => m.renderMatches(host)),
    exchanges: renderExchanges,
    shop: (host, initial) => import("./screens/shop").then((m) => m.renderShop(host, initial)),
    memberships: renderMemberships,
    synorg: renderSynOrg,
    safety: renderSafety,
    statement: renderStatement,
    wallet: (host) => import("./screens/wallet").then((m) => m.renderWallet(host)),
    backup: renderBackup,
    components: (host) => renderHome(host, did),
  };

  const show: TabOpener = async (key, initial) => {
    const render = tabRenderers[key];
    const host = document.createElement("div");
    host.className = "tab-content";
    tabContainer.replaceWith(host);
    tabContainer = host;
    try {
      await render(host, initial as never);
    } catch (err) {
      host.appendChild(text("p", t("tab-error", { detail: errText(err) }), "tab-error"));
    }
  };

  setTabOpener(show);

  const tabs: Array<[name: string, tabKey: TabKey]> = [
    [t("tab-profile"), "profile"],
    [t("tab-contacts"), "contacts"],
    [t("tab-messages"), "messages"],
    [t("tab-groups"), "groups"],
    [t("tab-listings"), "listings"],
    [t("tab-wants"), "wants"],
    [t("tab-matches"), "matches"],
    [t("tab-exchanges"), "exchanges"],
    [t("tab-memberships"), "memberships"],
    [t("tab-synorg"), "synorg"],
    [t("tab-safety"), "safety"],
    [t("tab-statement"), "statement"],
    [t("tab-wallet"), "wallet"],
    [t("tab-backup"), "backup"],
    [t("tab-components"), "components"],
  ];

  const matchesBadge = createMatchesBadge();
  for (const [name, tabKey] of tabs) {
    const btn = document.createElement("button");
    btn.className = "button tab-button";
    btn.dataset.tab = tabKey;
    btn.textContent = name;
    if (tabKey === "matches") {
      btn.appendChild(document.createTextNode(" "));
      btn.appendChild(matchesBadge.element);
    }
    btn.onclick = () => void show(tabKey);
    nav.appendChild(btn);
  }

  // Default to Profile tab
  await show("profile");
}

async function renderLogin(container: HTMLElement) {
  container.replaceChildren();

  const box = document.createElement("div");
  box.className = "login-picker";
  const heading = document.createElement("h2");
  heading.textContent = t("login-title");
  box.appendChild(heading);

  const status = document.createElement("p");
  status.className = "login-status";
  const setStatus = (text: string) => {
    status.textContent = text;
  };

  let methods: string[] = [];
  try {
    methods = (await fetchMethods()).methods;
  } catch {
    setStatus(t("login-auth-unreachable"));
    box.appendChild(status);
    container.appendChild(box);
    return;
  }

  if (!methods.includes("delegated-key")) {
    setStatus(t("login-no-method"));
    box.appendChild(status);
    container.appendChild(box);
    return;
  }

  const intro = document.createElement("p");
  intro.textContent = t("login-intro");
  box.appendChild(intro);

  // Re-use a delegated key already held in this browser, if any.
  if (await hasStoredKey()) {
    const reuseBtn = document.createElement("button");
    reuseBtn.className = "button";
    reuseBtn.textContent = t("login-with-stored");
    reuseBtn.onclick = async () => {
      reuseBtn.disabled = true;
      setStatus(t("login-signing-in"));
      try {
        if (await loginWithStoredKey()) {
          window.location.reload();
          return;
        }
        setStatus(t("login-stored-gone"));
      } catch (e) {
        setStatus(t("login-failed", { detail: errText(e) }));
      }
      reuseBtn.disabled = false;
    };
    box.appendChild(reuseBtn);
  }

  const fileLabel = document.createElement("label");
  fileLabel.className = "button file-button";
  fileLabel.textContent = t("login-load-file");
  const fileInput = document.createElement("input");
  fileInput.type = "file";
  fileInput.accept = "application/json,.json";
  fileInput.style.display = "none";
  fileInput.onchange = async () => {
    const file = fileInput.files?.[0];
    if (!file) return;
    setStatus(t("login-signing-in"));
    try {
      const bundle = JSON.parse(await file.text()) as SessionKeyBundle;
      await loginWithBundle(bundle);
      window.location.reload();
    } catch (e) {
      setStatus(t("login-failed", { detail: errText(e) }));
      fileInput.value = "";
    }
  };
  fileLabel.appendChild(fileInput);
  box.appendChild(fileLabel);

  box.appendChild(status);
  container.appendChild(box);
}

async function renderHome(container: HTMLElement, did: string) {
  container.replaceChildren();

  const homeSection = document.createElement("div");
  const h2 = document.createElement("h2");
  h2.textContent = t("gallery-home-title");
  homeSection.appendChild(h2);

  const didP = document.createElement("p");
  didP.textContent = t("gallery-did", { did });
  homeSection.appendChild(didP);

  // Ping profile service via POST /rpc
  const rpcP = document.createElement("p");
  rpcP.textContent = t("gallery-contacting");
  homeSection.appendChild(rpcP);

  try {
    const rpcRes = await fetch("/rpc", {
      method: "POST",
      headers: { "Content-Type": "application/json", ...authHeaders() },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "profile.ping",
        params: {},
      }),
    });
    if (rpcRes.ok) {
      const rpcJson = await rpcRes.json();
      rpcP.textContent = t("gallery-ping-response", { response: JSON.stringify(rpcJson) });
    } else {
      rpcP.textContent = t("gallery-ping-failed", { status: String(rpcRes.status) });
    }
  } catch (e) {
    rpcP.textContent = t("gallery-ping-error", { error: String(e) });
  }

  // Card gallery section
  const gallerySection = document.createElement("div");
  gallerySection.style.marginTop = "24px";
  const galleryH3 = document.createElement("h3");
  galleryH3.textContent = t("gallery-heading");
  gallerySection.appendChild(galleryH3);

  for (const sample of sampleCards) {
    gallerySection.appendChild(renderCard(sample));
  }

  homeSection.appendChild(gallerySection);
  container.appendChild(homeSection);
}

window.addEventListener("DOMContentLoaded", main);
