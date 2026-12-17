import { test, expect, type Page } from '../fixtures';
import { loginWithDelegatedKey, pickCategory, rpcCall } from '../hub-helpers';
import { readE2EPorts } from '../ports';

// The trust half of the Hub, on the one node the whole suite shares: the
// node's own directory is the loopback source, and its owner is at once the
// group's owner (who issues, suspends and revokes) and the listing owner (whose
// listing is published, hidden and shown). Each test leaves the next one's
// starting point behind, so they run in order and stop at the first failure.
test.describe.configure({ mode: 'serial' });

const NO_INSTANT_REMOVAL_NOTICE =
  "A group's decision reaches copies other people already hold only when they next check. " +
  'Nobody can promise it is removed everywhere at once.';
const LISTING_TITLE = 'Trust spec chain service';

test.describe('Roym Hub: cross-installation trust', () => {
  let HUB_URL: string;
  const EXCHANGE_DID = process.env.ROYM_EXCHANGE_DID;

  test.beforeAll(() => {
    HUB_URL = process.env.ROYM_HUB_URL || `http://127.0.0.1:${readE2EPorts().gatewayPort}`;
    expect(EXCHANGE_DID, 'ROYM_EXCHANGE_DID must be set by global-setup').toBeTruthy();
  });

  async function signIn(page: Page): Promise<string> {
    await page.goto(HUB_URL);
    await page.waitForLoadState('networkidle');
    await loginWithDelegatedKey(page);
    const whoami = await rpcCall(page, 'session.whoami', {});
    expect(whoami.result?.did).toBeTruthy();
    return whoami.result.did as string;
  }

  /// The SynOrg screen, with a SynOrg created first when this node runs none.
  async function openSynOrg(page: Page) {
    await page.getByRole('button', { name: 'SynOrg', exact: true }).click();
    const screen = page.locator('.synorg-screen');
    await expect(screen).toBeVisible({ timeout: 15_000 });
    const hasAuthority = (await screen.getAttribute('data-authority')) === 'true';
    const hasExchange = (await screen.getAttribute('data-exchange')) === 'true';
    if (!hasAuthority || !hasExchange) {
      if (!hasAuthority) {
        await page.locator('.synorg-name').fill('E2E Trades');
        await page.locator('.synorg-rules').fill('Be honest. Show up.');
        await pickCategory(page.locator('.synorg-categories'), 'bicycle-repair');
        await page.locator('.synorg-support').fill('help@example.org');
        await page.locator('.synorg-dispute').fill('Email support.');
        await page.locator('.synorg-retention-days').fill('30');
      }
      await page.locator('.setup-both').click();
      await expect(page.locator('.setup-both-status')).toHaveText('Saved.', { timeout: 15_000 });
      await page.getByRole('button', { name: 'SynOrg', exact: true }).click();
    }
    await expect(page.locator('.synorg-members')).toBeVisible({ timeout: 15_000 });
    // Every test shares this node's 24 h publication ledger.
    await page.locator('.limit-window').fill('86400');
    await page.locator('.limit-max').fill('1000');
    await page.getByRole('button', { name: 'Save limit' }).click();
    await expect(page.locator('.limit-status')).toHaveText('Saved.', { timeout: 15_000 });
  }

  function currentCredential(page: Page, did: string) {
    return page.locator(`.credential-row[data-status="current"][data-member="${did}"]`);
  }

  async function issueCredential(page: Page, did: string) {
    await page.locator('.issue-member-did').fill(did);
    await page.locator('.issue-days').fill('30');
    await page.locator('.issue-credential').click();
    await expect(page.locator('.issue-status')).toHaveText('Issued.', { timeout: 15_000 });
    await expect(currentCredential(page, did)).toHaveCount(1);
  }

  async function revokeCurrentCredential(page: Page, did: string) {
    const row = currentCredential(page, did);
    await row.locator('.revoke-reason').fill('spec: left the group');
    await row.locator('.revoke-credential').click();
    await expect(currentCredential(page, did)).toHaveCount(0, { timeout: 15_000 });
  }

  async function ensureListing(page: Page) {
    await page.getByRole('button', { name: 'Listings' }).click();
    await expect(page.locator('.listing-title-input')).toBeVisible({ timeout: 15_000 });
    if ((await page.locator('.listing-row', { hasText: LISTING_TITLE }).count()) > 0) return;
    await page.locator('.listing-title-input').fill(LISTING_TITLE);
    await pickCategory(page.locator('.listing-categories-input'), 'bicycle-repair');
    await page.locator('.listing-address-input').fill(EXCHANGE_DID!);
    await page.locator('.block-price .block-enabled').check();
    await page.locator('.price-amount-input').fill('40');
    await page.locator('.listing-shop-address-input').fill('iroh://e2e-shop');
    await page.locator('.save-listing').click();
    await expect(page.locator('.listing-save-result')).toContainText('Saved int_', { timeout: 15_000 });
  }

  /// Publishes the listing to this node's own directory; returns the status line.
  async function publish(page: Page): Promise<string> {
    await ensureListing(page);
    const row = page.locator('.listing-row', { hasText: LISTING_TITLE }).first();
    await row.locator('.publish-exchanges-did').fill(EXCHANGE_DID!);
    await row.locator('.publish-listing').click();
    const status = row.locator('.publish-status');
    await expect(status).not.toHaveText('', { timeout: 15_000 });
    return status.innerText();
  }

  /// Searches the node's own directory, as the only source, for `cycling`.
  async function searchOwnExchange(page: Page) {
    await page.getByRole('button', { name: 'Exchanges', exact: true }).click();
    await expect(page.locator('.exchanges-sources h3')).toBeVisible({ timeout: 15_000 });
    for (let i = 0; i < 12 && (await page.locator('.exchanges-source-row').count()) > 0; i++) {
      const n = await page.locator('.exchanges-source-row').count();
      await page.locator('.exchanges-source-row').first().locator('.remove-source').click();
      await expect(page.locator('.exchanges-source-row')).toHaveCount(n - 1, { timeout: 10_000 });
    }
    await page.locator('.add-source-did').fill(EXCHANGE_DID!);
    await page.getByRole('button', { name: 'Add exchange' }).click();
    await expect(page.locator('.add-source-status')).toContainText('Added', { timeout: 15_000 });
    const tick = page.locator('.trust-offer-tick');
    const already = page.locator('.trust-offer-already');
    await expect(tick.or(already)).toBeVisible({ timeout: 15_000 });
    if ((await tick.count()) > 0) {
      await tick.check();
      await expect(page.locator('.trust-offer-status')).toContainText('Trusted', { timeout: 15_000 });
    }
    await pickCategory(page.locator('.search-categories'), 'bicycle-repair');
    await page.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(page.locator('.search-progress')).toContainText('searched', { timeout: 30_000 });
  }

  /// Polls the exchange's browse read until the wake's drive has refreshed
  /// the owner's status cache, so the listed window matches this state.
  async function waitForOwnListed(page: Page, listed: boolean) {
    await expect
      .poll(
        async () => {
          const res = await rpcCall(page, 'exchange.search', {
            query: {
              text: LISTING_TITLE,
              page: { size: 50 },
            },
          });
          expect(res.error, JSON.stringify(res)).toBeUndefined();
          return (res.result?.results ?? []).length;
        },
        { timeout: 10_000 },
      )
      .toBe(listed ? 1 : 0);
  }

  test('a listing from someone the group does not admit is refused with the reason in words', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    if ((await currentCredential(page, did).count()) === 0) await issueCredential(page, did);
    expect(await publish(page)).toBe('Published.');
    await page.getByRole('button', { name: 'SynOrg', exact: true }).click();
    await expect(page.locator('.synorg-members')).toBeVisible({ timeout: 15_000 });
    await revokeCurrentCredential(page, did);
    await waitForOwnListed(page, false);

    const status = await publish(page);
    expect(status).toContain('Not published: this group did not admit this listing.');
    expect(status).toContain('Membership revoked');
    expect(status.toLowerCase()).not.toMatch(/\bverified\b/);
  });

  test('the SynOrg issues a credential and the search result shows the membership checked on this node', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    await issueCredential(page, did);
    await expect(page.locator('.no-instant-removal-notice').first()).toHaveText(NO_INSTANT_REMOVAL_NOTICE);
    await waitForOwnListed(page, true);
    expect(await publish(page)).toBe('Published.');

    await searchOwnExchange(page);
    const hit = page.locator('.search-hit', { hasText: LISTING_TITLE });
    await expect(hit).toHaveCount(1, { timeout: 20_000 });
    const membership = hit.locator('.evidence-membership');
    await expect(membership).toContainText('Member of');
    await expect(membership).toContainText('checked on your node');
    await expect(membership).toContainText('Group withdrawals checked');
  });

  test('suspending the member removes the result, and the held copy shows the suspension only after "check again"', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    await page.locator('.suspend-member-did').fill(did);
    await page.locator('.suspend-rule').fill('r1');
    await page.locator('.suspend-reason').fill('spec: late twice');
    await page.locator('.suspend-member').click();
    await expect(page.locator('.suspend-status')).toHaveText('Suspended.', { timeout: 15_000 });
    await expect(page.locator('.decision-row[data-status="active"]')).toHaveCount(1);
    await waitForOwnListed(page, false);

    await searchOwnExchange(page);
    await expect(page.locator('.search-hit', { hasText: LISTING_TITLE })).toHaveCount(0);

    await page.getByRole('button', { name: 'Memberships', exact: true }).click();
    const row = page.locator('.membership-row', { hasText: did });
    await expect(row).toHaveCount(1, { timeout: 15_000 });
    await expect(page.locator('.no-instant-removal-notice')).toHaveText(NO_INSTANT_REMOVAL_NOTICE);
    // The copy this node already held is not rewritten by a search.
    await expect(row.locator('.membership-words')).toContainText('Member of');

    await row.locator('.check-again').click();
    await expect(row.locator('.membership-words')).toContainText('Membership suspended', { timeout: 15_000 });
    await expect(row.locator('.membership-checked')).toContainText('moments ago');
  });

  test('lifting the suspension brings the result back', async ({ page }) => {
    await signIn(page);
    await openSynOrg(page);
    await page.locator('.decision-row[data-status="active"] .lift-suspension').click();
    await expect(page.locator('.decision-row[data-status="active"]')).toHaveCount(0, { timeout: 15_000 });
    await waitForOwnListed(page, true);

    await searchOwnExchange(page);
    const hit = page.locator('.search-hit', { hasText: LISTING_TITLE });
    await expect(hit).toHaveCount(1, { timeout: 20_000 });
    await expect(hit.locator('.evidence-membership')).toContainText('Member of');
  });

  test('revoking the credential shows "revoked" on the next check', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    await revokeCurrentCredential(page, did);

    await page.getByRole('button', { name: 'Memberships', exact: true }).click();
    const row = page.locator('.membership-row', { hasText: did });
    await expect(row).toHaveCount(1, { timeout: 15_000 });
    await row.locator('.check-again').click();
    await expect(row.locator('.membership-words')).toContainText('Membership revoked', { timeout: 15_000 });
    await expect(row).toHaveAttribute('data-state', 'revoked');
  });

  test('no membership line ever uses the word "verified"', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    await issueCredential(page, did);
    await waitForOwnListed(page, true);
    await searchOwnExchange(page);
    const hit = page.locator('.search-hit', { hasText: LISTING_TITLE });
    await expect(hit).toHaveCount(1, { timeout: 20_000 });
    const lines = [await hit.locator('.evidence-membership').innerText()];

    await page.getByRole('button', { name: 'Memberships', exact: true }).click();
    const row = page.locator('.membership-row', { hasText: did });
    await expect(row).toHaveCount(1, { timeout: 15_000 });
    lines.push(await row.innerText());

    for (const line of lines) expect(line.toLowerCase(), line).not.toMatch(/\bverified\b/);
  });

  test('removing a trusted authority makes the result unknown-authority', async ({ page }) => {
    const did = await signIn(page);
    await openSynOrg(page);
    await issueCredential(page, did);
    await waitForOwnListed(page, true);
    expect(await publish(page)).toBe('Published.');
    await searchOwnExchange(page);
    const hit = page.locator('.search-hit', { hasText: LISTING_TITLE });
    await expect(hit).toHaveCount(1, { timeout: 20_000 });
    await expect(hit.locator('.evidence-membership')).toContainText('Member of');

    await page.locator('.trust-authority-row .remove-trust').first().click();
    await expect(page.locator('.trust-authority-row')).toHaveCount(0, { timeout: 15_000 });
    await page.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(page.locator('.search-progress')).toContainText('searched', { timeout: 30_000 });
    const after = page.locator('.search-hit', { hasText: LISTING_TITLE });
    await expect(after).toHaveCount(1, { timeout: 20_000 });
    await expect(after.locator('.evidence-membership')).toContainText('unknown authority');
  });
});
