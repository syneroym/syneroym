import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  ensureOwnSynOrg, exchangeAddedStatus, hubMessage, loginWithDelegatedKey, pickCategory,
  publishListing,
} from '../hub-helpers';
import { newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test('Roym exchange story: Alice publishes to Bob\'s exchange and Bob finds her as a valid member', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'language-lessons';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
    shopAddr: need('ALICE_SHOP_ADDR'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), did: need('BOB_DID'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };
  const runTag = Date.now().toString(36);
  const listingTitle = `Exchange story lesson (${runTag})`;
  let listingId = '';

  const aliceSession = await newSession(browser, testInfo);
  const alicePage = await aliceSession.newPage();

  try {
    await step(page, "Bob's screen: set up Membership and Exchange with one button", async () => {
      await page.goto(bob.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, bob.key);
      await ensureOwnSynOrg(page, bob.exchangeDid, category, 'en');
    });

    await step(page, "Bob's screen: issue Alice a credential", async () => {
      await expect(page.locator('.synorg-members')).toBeVisible({ timeout: 15_000 });
      await page.locator('.issue-member-did').fill(alice.did);
      await page.locator('.issue-days').fill('365');
      await page.locator('.issue-credential').click();
      await expect(page.locator('.issue-status')).toHaveText(hubMessage('en', 'synorg-issued'), {
        timeout: 15_000,
      });
      await expect(
        page.locator(`.credential-row[data-status="current"][data-member="${alice.did}"]`),
      ).toHaveCount(1, { timeout: 15_000 });
    });

    await step(alicePage, "Alice's screen: publish an offering to Bob's exchange", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);
      listingId = await publishListing(
        alicePage, listingTitle, category, bob.exchangeDid, 'en', undefined, alice.addr, undefined,
        alice.shopAddr,
      );
    });

    await step(page, "Bob's screen: add his exchange, tick its authority, and find Alice's offering", async () => {
      await page.bringToFront();
      await page.getByRole('button', { name: hubMessage('en', 'tab-exchanges'), exact: true }).click();
      await expect(page.locator('.exchanges-sources h3')).toBeVisible({ timeout: 15_000 });
      for (let i = 0; i < 12; i++) {
        const rows = page.locator('.exchanges-source-row');
        const n = await rows.count();
        if (n === 0) break;
        await rows.first().locator('.remove-source').click();
        await expect(page.locator('.exchanges-source-row')).toHaveCount(n - 1, { timeout: 10_000 });
      }
      for (let i = 0; i < 16; i++) {
        const rows = page.locator('.trust-authority-row');
        const n = await rows.count();
        if (n === 0) break;
        await rows.first().locator('.remove-trust').click();
        await expect(page.locator('.trust-authority-row')).toHaveCount(n - 1, { timeout: 10_000 });
      }
      await page.locator('.add-source-did').fill(bob.exchangeDid);
      await page.getByRole('button', { name: hubMessage('en', 'exchanges-add-button') }).click();
      await expect(page.locator('.add-source-status')).toHaveText(exchangeAddedStatus('en'), {
        timeout: 15_000,
      });
      const tick = page.locator('.trust-offer-tick');
      await expect(tick).toBeVisible({ timeout: 15_000 });
      await tick.check();
      await expect(page.locator('.trust-offer-status')).toContainText('Trusted', { timeout: 15_000 });

      await pickCategory(page.locator('.search-categories'), category, 'en');
      const found = page.waitForResponse(
        (res) => res.url().includes('/rpc') && res.request().postData()?.includes('exchange.find') === true,
      );
      await page.getByRole('button', { name: hubMessage('en', 'exchanges-search-button'), exact: true }).click();
      await found;
      const hit = page.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
      await expect(hit.locator('.evidence-membership')).toContainText('Member of');
    });

    await step(page, "Bob's screen: remove the guild from Trusted authorities and search again", async () => {
      await page.locator('.trust-authority-row .remove-trust').first().click();
      await expect(page.locator('.trust-authority-row')).toHaveCount(0, { timeout: 15_000 });
      const again = page.waitForResponse(
        (res) => res.url().includes('/rpc') && res.request().postData()?.includes('exchange.find') === true,
      );
      await page.getByRole('button', { name: hubMessage('en', 'exchanges-search-button'), exact: true }).click();
      await again;
      const hit = page.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
      await expect(hit.locator('.evidence-membership')).toContainText('unknown authority');
    });
  } finally {
    await aliceSession.close();
  }
});
