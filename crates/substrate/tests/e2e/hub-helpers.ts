import * as fs from 'fs';
import * as path from 'path';
import { expect, type Locator, type Page } from './fixtures';

// Drive the real delegated-key login: hand the Hub the session-key.json that
// `roymctl session delegate` produced, exactly as a person would after running
// the command themselves. The main suite's global setup names the file in
// ROYM_SESSION_KEY_FILE; a story with several people passes each one's file.
export async function loginWithDelegatedKey(
  page: Page,
  keyFile: string | undefined = process.env.ROYM_SESSION_KEY_FILE,
) {
  await expect(page.locator('.login-picker h2')).toHaveText('Sign in');
  expect(keyFile, 'a session key file is needed: pass one, or set ROYM_SESSION_KEY_FILE').toBeTruthy();
  await page.locator('input[type="file"]').setInputFiles(keyFile!);
  await expect(page.locator('.session-bar')).toContainText('did:key:', { timeout: 15_000 });
  await expect(page.locator('.session-bar')).toContainText('delegated');
}

// One JSON-RPC method over the logged-in session's own bearer token, the
// same shape scenario 1's own whoami check uses -- for a setup step the
// Hub has no screen for.
export async function rpcCall(page: Page, method: string, params: unknown) {
  return page.evaluate(
    async ({ method, params }) => {
      const win = window as unknown as {
        RoymSession?: { authHeaders: () => Record<string, string> };
      };
      const headers = win.RoymSession?.authHeaders() ?? {};
      const res = await fetch('/rpc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', ...headers },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
      });
      return res.json();
    },
    { method, params },
  );
}

// The Hub steps below are the one place that knows the Hub's button names and
// class names. The main suite and the demo story both call them, so a change
// in the Hub needs one fix here.

/// The shop address a listing editor fills when a story does not pass the
/// person's real one, so no Playwright test needs a profile saved first.
export const E2E_SHOP_ADDRESS = 'iroh://e2e-shop';

/** Save the signed-in person's profile with a display name and conversation address. */
export async function saveProfile(
  page: Page,
  displayName: string,
  conversationAddress: string,
  shopAddress?: string,
) {
  await page.getByRole('button', { name: 'Profile', exact: true }).click();
  const textInputs = page.locator('.profile-screen input[type="text"]');
  await textInputs.nth(0).fill(displayName);
  await textInputs.nth(1).fill(conversationAddress);
  if (shopAddress) await textInputs.nth(2).fill(shopAddress);
  await page.locator('.profile-screen button[type="submit"]').click();
  await expect(page.locator('.profile-screen form p')).toContainText('Saved record rec_', { timeout: 15_000 });
}

/** Add a contact by person DID and conversation address. */
export async function addContact(page: Page, personDid: string, conversationAddress: string) {
  await page.getByRole('button', { name: 'Contacts' }).click();
  await page.locator('.contacts-screen .contacts-did-input').fill(personDid);
  await page.locator('.contacts-screen .contacts-address-input').fill(conversationAddress);
  await page.locator('.contacts-screen .contacts-upsert-button').click();
  await expect(page.locator('.contacts-screen')).toContainText(personDid, { timeout: 15_000 });
}

/**
 * Grant the signed-in person a membership credential for a category from the SynOrg on their own
 * node. A publish needs one. The Hub has no screen for issuing one yet, so this calls the node
 * directly, over the wire the test already authenticates with.
 */
export async function issueOwnCredential(page: Page, category: string) {
  const whoami = await rpcCall(page, 'session.whoami', {});
  const issued = await rpcCall(page, 'credential.issue', {
    member_did: whoami.result?.did,
    categories: [category],
    expires_at_secs: Math.floor(Date.now() / 1000) + 365 * 24 * 3600,
  });
  expect(issued.result?.record_id).toBeTruthy();
}

/** Ensure the signed-in person's node runs a SynOrg with generous limits. */
export async function ensureOwnSynOrg(
  page: Page,
  exchangeDid?: string,
  category = 'bicycle-repair',
  lang = 'en',
) {
  void exchangeDid;
  await page.getByRole('button', { name: hubMessage(lang, 'tab-synorg'), exact: true }).click();
  const screen = page.locator('.synorg-screen');
  await expect(screen).toBeVisible({ timeout: 15_000 });
  const hasAuthority = (await screen.getAttribute('data-authority')) === 'true';
  const hasExchange = (await screen.getAttribute('data-exchange')) === 'true';
  const hasCategory = (await page.locator(`.synorg-categories .picker-chip[data-code="${category}"]`).count()) > 0;
  if (!hasAuthority || !hasExchange) {
    await page.locator('.synorg-name').fill('E2E Trades');
    await page.locator('.synorg-rules').fill('Be honest. Show up.');
    if (!hasAuthority || !hasCategory) {
      await pickCategory(page.locator('.synorg-categories'), category, lang);
    }
    await page.locator('.synorg-support').fill('help@example.org');
    await page.locator('.synorg-dispute').fill('Email support.');
    await page.locator('.synorg-retention-days').fill('30');
    await page.locator('.setup-both').click();
    await expect(page.locator('.setup-both-status')).toHaveText(hubMessage(lang, 'common-saved'), { timeout: 15_000 });
    await page.getByRole('button', { name: hubMessage(lang, 'tab-synorg'), exact: true }).click();
  } else if (!hasCategory) {
    await pickCategory(page.locator('.synorg-categories'), category, lang);
    await page.locator('.setup-both').click();
    await expect(page.locator('.setup-both-status')).toHaveText(hubMessage(lang, 'common-saved'), { timeout: 15_000 });
    await page.getByRole('button', { name: hubMessage(lang, 'tab-synorg'), exact: true }).click();
  }
  // Every test shares this one node, so publications from earlier tests
  // sit in the 24 h ledger. Keep the limit generous so a fresh publish
  // does not hit it -- the one case that tests the limit lowers it again.
  await expect(page.locator('.limit-max')).toBeVisible({ timeout: 15_000 });
  await page.locator('.limit-window').fill('86400');
  await page.locator('.limit-max').fill('1000'); // the ceiling; 0 would block every publish
  await page.getByRole('button', { name: hubMessage(lang, 'synorg-limit-save') }).click();
  await expect(page.locator('.limit-status')).toHaveText(hubMessage(lang, 'common-saved'), { timeout: 15_000 });

  // The catalog's own save limiter is separate from the exchange's
  // publication limit. This suite shares one node and saves many listings
  // across tests, so both limits must stay generous. The SynOrg screen
  // edits only the exchange limit.
  const saved = await rpcCall(page, 'intent.set-limits', { window_secs: 86400, max_per_window: 1000 });
  expect(saved.result?.max_per_window).toBe(1000);

  // A publish needs a credential: always ensure one is issued for the category.
  await issueOwnCredential(page, category);
}

/**
 * Name one friend exchange in the SynOrg settings and save them. A friend that
 * is there already stays as it is.
 */
export async function addFriend(page: Page, address: string, label: string) {
  await page.getByRole('button', { name: hubMessage('en', 'tab-synorg'), exact: true }).click();
  const friends = page.locator('.exchange-friends');
  await expect(friends).toBeVisible({ timeout: 15_000 });
  const row = friends.locator(`.friend-row[data-address="${address}"]`);
  if ((await row.count()) > 0) return;
  await friends.getByPlaceholder(hubMessage('en', 'synorg-friends-add-address')).fill(address);
  await friends.getByPlaceholder(hubMessage('en', 'synorg-friends-add-label')).fill(label);
  await friends.locator('.add-friend').click();
  await expect(row).toHaveCount(1);
  await page.locator('.save-exchange-settings').click();
  await expect(page.locator('.exchange-save-status')).toHaveText(hubMessage('en', 'common-saved'), {
    timeout: 15_000,
  });
}

/** Leave `exchangeDid` as the only exchange this person searches. */
export async function searchOnly(page: Page, exchangeDid: string) {
  const listed = await rpcCall(page, 'exchange.sources', {});
  for (const source of (listed.result?.sources ?? []) as Array<{ did: string }>) {
    await rpcCall(page, 'exchange.remove-source', { did: source.did });
  }
  await rpcCall(page, 'exchange.add-source', { did: exchangeDid, label: 'My exchange' });
}

/**
 * Publish a listing to the exchange under a SynOrg, and return its id. The listing's
 * conversation address is `conversationAddress`; it defaults to the exchange DID, which is
 * enough when no test opens a chat from the listing.
 */
export interface AsListedListing {
  acceptance: 'instant' | 'confirm-first';
  notLimited: boolean;
  cap: string;
  quoteHours: string;
  paymentTiming: 'none' | 'before-work' | 'after-work';
  cancellation: string;
  refund: string;
  dispute: string;
  /// The offering says it accepts EEPs from its buyers.
  acceptsEep?: boolean;
}

/// The fields that make an offering complete enough to agree as listed: a
/// fixed price, tax included, a currency entry with a payee, and the owner's
/// acceptance, cap, quote life, payment timing and three deal texts.
export async function fillAsListedSection(
  page: Page,
  asListed: AsListedListing,
  lang = 'en',
): Promise<void> {
  await page.locator('.price-model').selectOption('fixed');
  await page.locator('.price-tax-included').check();
  await page.locator('.block-accepts .accepts-currency-toggle').check();
  await page.locator('.accepts-method-upi').check();
  await page.locator('.accepts-payee-input').fill('Bob');
  await page.locator('.block-accepts .accepts-goods-toggle').check();
  if (asListed.acceptsEep) await page.locator('.accepts-eep-toggle').check();
  await pickCategory(page.locator('.accepts-categories'), 'groceries', lang);
  const block = page.locator('.block-as-listed');
  const instant = block.locator('.as-listed-acceptance option[value="instant"]');
  await expect(instant).toBeEnabled({ timeout: 15_000 });
  await block.locator('.as-listed-acceptance').selectOption(asListed.acceptance);
  await block.locator('.as-listed-not-limited').setChecked(asListed.notLimited);
  await block.locator('.as-listed-instant-cap').fill(asListed.cap);
  await block.locator('.as-listed-quote-hours').fill(asListed.quoteHours);
  await block.locator('.as-listed-payment-timing').selectOption(asListed.paymentTiming);
  await block.locator('.as-listed-cancellation').fill(asListed.cancellation);
  await block.locator('.as-listed-refund').fill(asListed.refund);
  await block.locator('.as-listed-dispute').fill(asListed.dispute);
}

/// Publishes one existing listing row and retries while the wake's drive
/// has not yet refreshed the exchange's cached membership status. The drive
/// can run every 60 s and may be busy with earlier work, so wait for one
/// wake plus a slow machine, as a message wait does.
const PUBLISH_WAIT_MS = 120_000;

export async function publishExistingListing(
  page: Page,
  title: string,
  exchangeDid: string,
  lang = 'en',
): Promise<void> {
  const row = page.locator('.listing-row', { hasText: title }).first();
  await row.locator('.publish-exchanges-did').fill(exchangeDid);
  const status = row.locator('.publish-status');
  const published = hubMessage(lang, 'listing-published');
  const deadline = Date.now() + PUBLISH_WAIT_MS;
  for (;;) {
    await row.locator('.publish-listing').click();
    await expect(status).not.toHaveText('', { timeout: 15_000 });
    const text = await status.innerText();
    if (text.includes(published)) return;
    if (Date.now() >= deadline) break;
    await page.waitForTimeout(500);
  }
  await expect(status).toContainText(published, { timeout: 1_000 });
}

export async function publishListing(
  page: Page,
  title: string,
  category = 'bicycle-repair',
  exchangeDid = '',
  lang = 'en',
  textLang?: string,
  conversationAddress = exchangeDid,
  asListed?: AsListedListing,
  shopAddress: string = E2E_SHOP_ADDRESS,
): Promise<string> {
  await page.getByRole('button', { name: hubMessage(lang, 'tab-listings'), exact: true }).click();
  // The text language of the listing. Without it the select keeps the Hub's own language.
  if (textLang) await page.locator('.listing-text-lang').selectOption(textLang);
  await page.locator('.listing-title-input').fill(title);
  await pickCategory(page.locator('.listing-categories-input'), category, lang);
  await page.locator('.listing-address-input').fill(conversationAddress);
  // Always filled, so no test depends on a profile an earlier test saved.
  await page.locator('.listing-shop-address-input').fill(shopAddress);
  await page.locator('.block-price .block-enabled').check();
  await page.locator('.price-amount-input').fill('100');
  if (asListed) {
    await fillAsListedSection(page, asListed, lang);
  }
  await page.locator('.save-listing').click();
  await expect(page.locator('.listing-save-result')).toContainText('int_', { timeout: 15_000 });
  // The id is `int_` and the z-base-32 digest of the issuer and the slug.
  const saved = await page.locator('.listing-save-result').innerText();
  const listingId = saved.match(/int_[a-z0-9]+/)?.[0];
  expect(listingId, 'the save result shows the listing id').toBeTruthy();

  await publishExistingListing(page, title, exchangeDid, lang);
  return listingId!;
}

/** Open the Messages screen. The Hub fetches the list again each time it is opened. */
export async function openMessages(page: Page, tag = 'en') {
  // Exact: the Hindi tab name is also part of the "Message this listing owner" button of a hit.
  await page.getByRole('button', { name: hubMessage(tag, 'tab-messages'), exact: true }).click();
  await expect(page.locator('.messages-screen')).toBeVisible();
}

/** Start a conversation with an address and show its thread. */
export async function openConversation(page: Page, conversationAddress: string, tag = 'en') {
  const openButton = page.getByRole('button', { name: hubMessage(tag, 'messages-open-button') });
  await page.locator('.open-conversation-input').fill(conversationAddress);
  await openButton.click();
  await expect(page.locator('.conversation-thread h3').first()).toBeVisible({ timeout: 15_000 });
  // The Hub draws the first conversation by itself when the screen opens, and then draws the
  // opened one again. The click turns the button off and the Hub turns it on again when the work
  // of the click is over, so no drawing of the click is still pending and a form opened now is
  // not lost with a thread that is about to be replaced.
  await expect(openButton).toBeEnabled({ timeout: 15_000 });
  await expect(page.locator('.open-error')).toHaveText('');
}

/** Answer the first-message question when it is shown. */
async function answerFirstMessage(
  page: Page,
  mode: 'signed' | 'not-forwardable' | 'skip',
  tag: string,
) {
  const dialog = page.locator('.forward-mode-dialog');
  const input = page.locator('.compose-input');
  // The question is loaded before the send, so either it appears or a node
  // that already asked sends at once.
  await expect
    .poll(async () => (await dialog.isVisible()) || (await input.inputValue()) === '', {
      timeout: 15_000,
    })
    .toBe(true);
  if (!(await dialog.isVisible())) return;
  const name =
    mode === 'signed'
      ? hubMessage(tag, 'forward-mode-signed')
      : mode === 'not-forwardable'
        ? hubMessage(tag, 'forward-mode-not-forwardable')
        : hubMessage(tag, 'forward-first-skip');
  await page.getByRole('button', { name, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

/** Answer the first-message question with this choice. It must be shown. */
export async function chooseForwardMode(
  page: Page,
  mode: 'signed' | 'not-forwardable' | 'skip',
  tag = 'en',
) {
  const dialog = page.locator('.forward-mode-dialog');
  await expect(dialog).toBeVisible({ timeout: 15_000 });
  const name =
    mode === 'signed'
      ? hubMessage(tag, 'forward-mode-signed')
      : mode === 'not-forwardable'
        ? hubMessage(tag, 'forward-mode-not-forwardable')
        : hubMessage(tag, 'forward-first-skip');
  await page.getByRole('button', { name, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

/** Send a message in the open thread. The box clears only when the send succeeds. */
export async function sendMessage(
  page: Page,
  body: string,
  tag = 'en',
  firstMode: 'signed' | 'not-forwardable' | 'skip' = 'skip',
) {
  await page.locator('.compose-input').fill(body);
  await page.getByRole('button', { name: hubMessage(tag, 'messages-send-button'), exact: true }).click();
  await answerFirstMessage(page, firstMode, tag);
  await expect(page.locator('.compose-input')).toHaveValue('', { timeout: 15_000 });
}

/** Pick a language in the message composer's language list. */
export async function addMessageLanguage(page: Page, lang: string) {
  await page.locator('.messages-languages-add').selectOption(lang);
}

/** The message in the open thread that holds this text. */
export function threadMessage(page: Page, text: string) {
  return page.locator('.thread-messages .message', { hasText: text });
}

/** The id of the conversation a node already has with an address. */
export async function conversationWith(page: Page, address: string): Promise<string> {
  const opened = await rpcCall(page, 'conversation.open', { address });
  expect(opened.result?.conversation_id, 'conversation.open answers with the open thread').toBeTruthy();
  return opened.result.conversation_id as string;
}

/** What agreement.list says about one agreement. */
export interface AgreementSummary {
  quote_record_id: string;
  terms: { scope: string | { text?: string } };
  pair: { state: string };
  commitments: Array<{ commitment_id: string; state: string }>;
}

/** Reads the agreement of this run in one conversation from agreement.list. The scope holds the run tag. */
export async function fetchAgreement(
  page: Page,
  conversation: string,
  runTag: string,
): Promise<AgreementSummary | undefined> {
  await rpcCall(page, 'transaction.sync', { conversation });
  const listed = await rpcCall(page, 'agreement.list', { conversation });
  const agreements = (listed.result?.agreements ?? []) as AgreementSummary[];
  return agreements.find((a) => {
    const scopeStr = typeof a.terms.scope === 'object' && a.terms.scope !== null ? a.terms.scope.text : a.terms.scope;
    return typeof scopeStr === 'string' && scopeStr.includes(runTag);
  });
}

/**
 * Send a request in the open thread: a description and one category. `tag` is the Hub language,
 * which names the category in the picker. The request form closes when the send works.
 */
export async function sendRequest(page: Page, description: string, category: string, tag = 'en') {
  await page.locator('.toggle-request-form').click();
  await expect(page.locator('.request-form')).toBeVisible();
  await page.locator('.request-desc-input').fill(description);
  await pickCategory(page.locator('.request-cats-input'), category, tag);
  await page.locator('.send-request-button').click();
  await expect(page.locator('.request-form')).not.toBeVisible({ timeout: 15_000 });
}

/**
 * Send a request from the already-open pre-filled form: description only.
 * The request form closes when the send works.
 */
export async function sendRequestFromForm(page: Page, description: string) {
  await page.locator('.request-desc-input').fill(description);
  await page.locator('button.send-request-button').click();
  await expect(page.locator('.request-form')).not.toBeVisible({ timeout: 15_000 });
}

/**
 * In the exchange, add a source, search for a category, and return the hit matching the listing id.
 */
export async function findListingHit(
  page: Page,
  exchangeDid: string,
  category: string,
  listingId: string,
  listingTitle: string,
  lang = 'en',
): Promise<Locator> {
  await page.bringToFront();
  await page.getByRole('button', { name: hubMessage(lang, 'tab-exchanges'), exact: true }).click();
  await page.locator('.add-source-did').fill(exchangeDid);
  await page.getByRole('button', { name: hubMessage(lang, 'exchanges-add-button') }).click();
  await expect(page.locator('.add-source-status')).toHaveText(exchangeAddedStatus(lang), {
    timeout: 15_000,
  });

  await pickCategory(page.locator('.search-categories'), category, lang);
  const found = page.waitForResponse(
    (res) => res.url().includes('/rpc') && res.request().postData()?.includes('exchange.find') === true,
  );
  await page.getByRole('button', { name: hubMessage(lang, 'exchanges-search-button'), exact: true }).click();
  const answer = (await (await found).json()) as { result?: { hits?: Array<{ intent_id: string }> } };
  expect((answer.result?.hits ?? []).map((h) => h.intent_id)).toContain(listingId);

  const hit = page.locator(`.search-hit[data-listing-id="${listingId}"]`);
  await expect(hit).toHaveCount(1, { timeout: 20_000 });
  await expect(hit.locator('.hit-title')).toHaveText(listingTitle);
  return hit;
}

/**
 * Tap "Ask" on an exchange hit, assert navigation to Messages, and assert the request form
 * has the listing id and category pre-filled and a description that names the offering.
 */
export async function askFromHit(
  page: Page,
  hit: Locator,
  listingId: string,
  category: string,
): Promise<void> {
  await hit.locator('.hit-engage').click();
  await expect(page.locator('.messages-screen')).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('.request-form')).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('.request-listing-input')).toHaveValue(listingId);
  await expect(page.locator(`.request-cats-input .picker-chip[data-code="${category}"]`)).toBeVisible();
  await expect(page.locator('.request-desc-input')).not.toHaveValue('');
}

/** Open the quote form from a request and check what the offering filled in. */
export async function assertQuotePrefill(
  page: Page,
  requestText: string,
  expected: { currency: string; amount: string; payee: string },
) {
  const card = threadMessage(page, requestText).first();
  await card.locator('.quote-request-button').click();
  const form = page.locator('.quote-form');
  await expect(form).toBeVisible();
  await expect(form.locator('.quote-currency-input')).toHaveValue(expected.currency);
  await expect(form.locator('.quote-amount-input')).toHaveValue(expected.amount);
  await expect(form.locator('.quote-payee-input')).toHaveValue(expected.payee);
  await form.locator('.cancel-quote-button').click();
  await expect(form).toHaveCount(0);
}

/**
 * Answer the request card that holds `requestText` with a quote that is carried out at the
 * giver's place, so the form asks for no address. The quote form closes when the send works.
 */
export async function sendQuote(
  page: Page,
  requestText: string,
  quote: { scope: string; currency: string; amount: string; payee: string; give?: string },
) {
  const card = threadMessage(page, requestText).first();
  await card.locator('.quote-request-button').click();
  const form = page.locator('.quote-form');
  await expect(form).toBeVisible();
  await form.locator('.quote-scope-input').fill(quote.scope);
  if (quote.give) {
    await form.locator('.quote-give-input').fill(quote.give);
  }
  await form.locator('.quote-currency-input').fill(quote.currency);
  await form.locator('.quote-amount-input').fill(quote.amount);
  await form.locator('.quote-payee-input').fill(quote.payee);
  await form.locator('.quote-where-select').first().selectOption('at-giver');
  await expect(form.locator('.quote-size-line')).toBeVisible();
  await expect(form.locator('.quote-size-line')).toContainText('of 96 KiB');
  await form.locator('.submit-quote-button').click();
  await expect(form).toHaveCount(0, { timeout: 15_000 });
}

/**
 * The text of the status line after "Add exchange" succeeds, in the Hub language `tag`: `Added`,
 * `Added` with the probe note, or `Added` with the silent note. The note has an argument, so only
 * the text before the first `{` is known.
 */
export function exchangeAddedStatus(tag: string): RegExp {
  const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const note = hubMessage(tag, 'exchanges-added-note').split('{')[0].trim();
  const alternatives = [
    hubMessage(tag, 'exchanges-added'),
    hubMessage(tag, 'exchanges-added-silent'),
    note,
  ];
  return new RegExp(`^(?:${alternatives.map(escape).join('|')})`);
}

/**
 * The text of one message in the Hub's string catalog for a language, read from the catalog
 * file itself. A check that uses it still passes when the wording of a message is edited.
 * Only for messages on one line.
 */
export function hubMessage(tag: string, id: string): string {
  const i18n = path.join(__dirname, '../../../roym_web/ui/src/i18n');
  for (const folder of ['.', 'taxonomy', 'reputation']) {
    const file = path.join(i18n, folder, `${tag}.ftl`);
    if (!fs.existsSync(file)) continue;
    const line = fs
      .readFileSync(file, 'utf8')
      .split('\n')
      .find((candidate) => candidate.startsWith(`${id} = `));
    if (line !== undefined) return line.slice(`${id} = `.length).trim();
  }
  throw new Error(`message ${id} is not in the ${tag} texts`);
}

/** Pick a category in a category picker component by its code and UI language. */
export async function pickCategory(scope: Locator, code: string, tag = 'en') {
  const label = hubMessage(tag, 'taxonomy-category-' + code);
  const filter = scope.locator('.picker-filter');
  await filter.fill(label);
  await scope.locator(`.picker-option[data-code="${code}"]`).click();
  await expect(scope.locator(`.picker-chip[data-code="${code}"]`)).toBeVisible();
}

/** Add a translation row in the listing editor and fill its language and title. */
export async function addListingTranslation(page: Page, lang: string, title: string, tag = 'en') {
  const addBtnText = hubMessage(tag, 'listing-translation-add');
  await page.getByRole('button', { name: addBtnText, exact: true }).click();
  await page.locator('.listing-translation-lang').last().selectOption(lang);
  await page.locator('.listing-translation-title').last().fill(title);
}

/** Pick a language in the Hub's language list. The page loads again in that language. */
export async function chooseHubLanguage(page: Page, tag: string) {
  await page.locator('.language-picker').selectOption(tag);
  await expect(page.locator('html')).toHaveAttribute('lang', tag, { timeout: 15_000 });
}

/** Send a single-choice poll into the active conversation via the poll composer. */
export async function sendPoll(page: Page, question: string, options: string[]) {
  const form = page.locator('.poll-composer-form');
  const isVisible = await form.isVisible().catch(() => false);
  if (!isVisible) {
    await page.locator('.toggle-poll-button').click();
    await expect(form).toBeVisible({ timeout: 15_000 });
  }

  await form.locator('.widget-poll-question-input').fill(question);

  let currentCount = await form.locator('.widget-poll-option-input').count();
  while (currentCount < options.length) {
    await form.locator('.widget-poll-add-option').click();
    currentCount = await form.locator('.widget-poll-option-input').count();
  }

  for (let i = 0; i < options.length; i++) {
    await form.locator('.widget-poll-option-input').nth(i).fill(options[i]);
  }

  const sendBtn = form.locator('.widget-poll-send-btn');
  await expect(sendBtn).toBeEnabled({ timeout: 15_000 });
  await sendBtn.click();
  await expect(form).toBeHidden({ timeout: 15_000 });
}

/** Vote for an option in a poll widget card. */
export async function votePoll(page: Page, question: string, option: string) {
  const card = page.locator('.widget-card').filter({ hasText: question });
  await expect(card).toBeVisible({ timeout: 15_000 });
  const optBtn = card.locator('.widget-poll-option-btn').filter({ hasText: option });
  await optBtn.click();
  await expect(card.locator('.widget-poll-your-choice')).toContainText(option, { timeout: 15_000 });
}

/** Return the Locator for an option's vote count in a poll widget card. */
export function pollCount(page: Page, question: string, option: string): Locator {
  const card = page.locator('.widget-card').filter({ hasText: question });
  const optBtn = card.locator('.widget-poll-option-btn').filter({ hasText: option });
  return optBtn.locator('.poll-option-count');
}

/**
 * Add a commitment line to the open quote form. Clicks `.deal-add-line` and fills
 * the newly added commitment row fields.
 */
export async function addCommitment(
  page: Page,
  commitment: {
    giver?: 'me' | 'them';
    kind?: 'service' | 'goods' | 'money' | 'eep';
    description?: string;
    value?: string;
    location?: string;
    /// The life of an EEP line, in the select's own words, for example "12".
    life?: string;
    /// Clears the "transferable" box of an EEP line.
    notTransferable?: boolean;
  },
) {
  const form = page.locator('.quote-form');
  await form.locator('.deal-add-line').click();
  const row = form.locator('.quote-commitment-row').last();
  if (commitment.giver) {
    await row
      .locator('.quote-row-giver-select')
      .selectOption(commitment.giver === 'me' ? 'quote-author' : 'counterparty');
  }
  if (commitment.kind) {
    await row.locator('.quote-row-kind-select').selectOption(commitment.kind);
  }
  if (commitment.description) {
    await row.locator('.quote-row-desc-input').fill(commitment.description);
  }
  if (commitment.value) {
    await row.locator('.quote-row-value-input').fill(commitment.value);
  }
  if (commitment.life) {
    await row.locator('.quote-row-eep-life').selectOption(commitment.life);
  }
  if (commitment.notTransferable) {
    await row.locator('.quote-row-eep-transferable').uncheck();
  }
  if (commitment.location) {
    await row.locator('.quote-where-select').selectOption(commitment.location);
  }
}

/**
 * Locates the agreement panel in the thread under the newest card of the agreement.
 * When `quoteRecordId` is given, waits for that specific agreement's `.agreement-panel-<id>`
 * instead of matching text or falling back to another agreement in the thread.
 */
export async function openAgreementPanel(
  page: Page,
  quoteRecordId?: string,
  timeoutMs = 15_000,
): Promise<Locator> {
  const panel = quoteRecordId
    ? page.locator(`.agreement-panel-${quoteRecordId}`)
    : page.locator('.agreement-panel').last();
  await expect(panel.locator('.agreement-commitments-list')).toBeVisible({ timeout: timeoutMs });
  return panel;
}

/**
 * Close all open commitments for one side via "I gave everything" or "I received everything".
 */
export async function closeEverything(
  scope: Page | Locator,
  asSide: 'giver' | 'receiver',
  timeoutMs = 15_000,
) {
  const cls = asSide === 'receiver' ? '.deal-close-receive-button' : '.deal-close-give-button';
  const btn = scope.locator(cls).last();
  await expect(btn).toBeVisible({ timeout: timeoutMs });
  await btn.click();
  const list = scope.locator('.close-list').last();
  await expect(list).toBeVisible({ timeout: timeoutMs });
  await list.locator('.deal-close-sign-button').click();
  await expect(list).toHaveCount(0, { timeout: timeoutMs });
}

/**
 * Settle a commitment in the agreement panel: clicks `.deal-action-${action}-button`,
 * fills the settlement note if provided, and confirms.
 */
export async function settle(
  scope: Page | Locator,
  action: 'delivered' | 'paid' | 'received',
  note?: string,
  timeoutMs = 15_000,
) {
  const btn = scope.locator(`.deal-action-${action}-button`).last();
  await expect(btn).toBeVisible({ timeout: timeoutMs });
  await btn.click();
  const dialog = scope.locator('.settle-dialog').last();
  await expect(dialog).toBeVisible({ timeout: timeoutMs });
  if (note) {
    await dialog.locator('.settlement_note').fill(note);
  }
  await dialog.locator('.settle-confirm-button').click();
  await expect(dialog).toHaveCount(0, { timeout: timeoutMs });
}

