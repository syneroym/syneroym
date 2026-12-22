import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  ensureOwnSynOrg,
  hubMessage,
  loginWithDelegatedKey,
  pickCategory,
  publishExistingListing,
  rpcCall,
} from '../hub-helpers';
import { publishWant, openWantTab } from '../hub-helpers-want';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test("Roym match-notify story: Alice gets a match, stops matches for her want, and gets nothing new", async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'tailoring';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };
  const runTag = Date.now().toString(36);
  const wantTitle = `Size M cotton kurta (${runTag})`;
  const kurtaTitle = `Cotton kurta (${runTag})`;
  let wantId = '';
  let listingId = '';

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(bobPage, "Bob's screen: set up his exchange and admit Alice", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      await ensureOwnSynOrg(bobPage, bob.exchangeDid, category, 'en');
      const issued = await rpcCall(bobPage, 'credential.issue', {
        member_did: alice.did,
        categories: [category],
        expires_at_secs: Math.floor(Date.now() / 1000) + 365 * 24 * 3600,
      });
      expect(issued.result?.record_id, `credential.issue: ${JSON.stringify(issued)}`).toBeTruthy();
    });

    await step(page, "Alice's screen: write a size M kurta want and publish it to Bob's exchange", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      await openWantTab(page);
      await page.locator('.want-new-button').click();
      await expect(page.locator('.want-notify')).toBeChecked();
      await page.locator('.want-title-input').fill(wantTitle);
      await page.locator('.want-summary-input').fill('Need a cotton kurta');
      await page.locator('.want-description-input').fill('A size M cotton kurta for everyday use');
      await pickCategory(page.locator('.want-categories'), category, 'en');
      await page.locator('.want-area-label').fill('Near the market');
      await page.locator('.want-editor-submit').click();
      await expect(page.locator('.want-row', { hasText: wantTitle })).toHaveCount(1, {
        timeout: 20_000,
      });
      const listed = await rpcCall(page, 'intent.list', { kind: 'want' });
      wantId = ((listed.result?.intents ?? []) as Array<{ intent_id: string; title: string }>)
        .find((entry) => entry.title === wantTitle)?.intent_id ?? '';
      expect(wantId, 'the saved want is listed').toBeTruthy();
      await publishWant(page, wantTitle, bob.exchangeDid);
    });

    await step(page, "Alice's screen: First matches is empty because nobody published a kurta yet", async () => {
      await expect(page.locator('.first-matches-heading')).toHaveText('First matches', {
        timeout: 30_000,
      });
      await expect(page.locator('.first-matches-results .find-offerings-none')).toBeVisible({
        timeout: 30_000,
      });
    });

    await step(bobPage, "Bob's screen: publish a matching cotton kurta", async () => {
      await bobPage.getByRole('button', { name: hubMessage('en', 'tab-listings'), exact: true }).click();
      await bobPage.locator('.listing-title-input').fill(kurtaTitle);
      await bobPage.locator('.listing-summary-input').fill('Handloom cotton kurta in size M.');
      await pickCategory(bobPage.locator('.listing-categories-input'), category, 'en');
      await bobPage.locator('.listing-address-input').fill(bob.addr);
      await bobPage.locator('.listing-shop-address-input').fill(bob.shopAddr);
      await expect(bobPage.locator('.listing-notify')).not.toBeChecked();
      await bobPage.locator('.block-price .block-enabled').check();
      await bobPage.locator('.price-amount-input').fill('600');
      await bobPage.locator('.block-location .block-enabled').check();
      await bobPage.locator('.save-listing').click();
      await expect(bobPage.locator('.listing-save-result')).toContainText('int_', { timeout: 20_000 });
      const saved = await bobPage.locator('.listing-save-result').innerText();
      listingId = saved.match(/int_[a-z0-9]+/)?.[0] ?? '';
      expect(listingId, 'the saved offering is listed').toBeTruthy();
      await publishExistingListing(bobPage, kurtaTitle, bob.exchangeDid, 'en');
    });

    await step(page, "Alice's screen: the Matches tab shows one unseen match and the kurta", async () => {
      await expect(page.locator('.matches-badge')).toHaveText('1', { timeout: DELIVERY_WAIT_MS });
      await page.locator('button[data-tab="matches"]').click();
      const matches = page.locator('.matches-screen');
      await expect(matches).toBeVisible({ timeout: 15_000 });
      await expect(page.locator('.match-item')).toHaveCount(1, { timeout: 20_000 });
      const match = page.locator('.match-item').first();
      await expect(match.locator('.match-role')).toHaveText('For your want');
      await expect(match.locator('.match-own-title')).toHaveText(wantTitle);
      await expect(match.locator('.match-matched-title')).toHaveText(kurtaTitle);
      await expect(match.locator('.match-exchange')).toBeVisible();
    });

    await step(page, "Alice's screen: stop matches for this want", async () => {
      await page.locator('.match-item .match-mute').first().click();
      await expect(page.locator(`.match-muted-row[data-intent-id="${wantId}"]`)).toHaveCount(1, {
        timeout: 15_000,
      });
      await expect(page.locator('.match-muted-title')).toHaveText(wantTitle);
    });

    await step(bobPage, "Bob's screen: publish a new version of the matching kurta", async () => {
      await bobPage.bringToFront();
      await bobPage
        .getByRole('button', { name: hubMessage('en', 'tab-listings'), exact: true })
        .click();
      const before = await rpcCall(bobPage, 'intent.get', { intent_id: listingId });
      const beforeRecord = (before.result as { record_id: string }).record_id;
      const row = bobPage.locator('.listing-row', { hasText: kurtaTitle }).first();
      await row.locator('.edit-listing').click();
      await expect(bobPage.locator('.listing-title-input')).toHaveValue(kurtaTitle, {
        timeout: 20_000,
      });
      await bobPage.locator('.listing-summary-input').fill('Handloom cotton kurta in size M, updated.');
      await bobPage.locator('.save-listing').click();
      await expect(bobPage.locator('.listing-save-result')).toContainText('int_', { timeout: 20_000 });
      const after = await rpcCall(bobPage, 'intent.get', { intent_id: listingId });
      const afterRecord = (after.result as { record_id: string }).record_id;
      expect(afterRecord).not.toBe(beforeRecord);
      await publishExistingListing(bobPage, kurtaTitle, bob.exchangeDid, 'en');
      await expect
        .poll(async () => {
          const info = await rpcCall(bobPage, 'exchange.info', {});
          const matching = (info.result as { matching?: { notifications_stopped?: number } })
            ?.matching;
          return matching?.notifications_stopped ?? 0;
        }, { timeout: DELIVERY_WAIT_MS })
        .toBeGreaterThan(0);
    });

    await step(page, "Alice's screen: nothing new arrives for the muted want", async () => {
      await page.bringToFront();
      await page.locator('button[data-tab="matches"]').click();
      await expect(page.locator('.match-item')).toHaveCount(1, { timeout: 20_000 });
      await expect(page.locator('.match-matched-title')).toHaveText(kurtaTitle);
      await expect(page.locator('.matches-badge')).toHaveText('1');
    });
  } finally {
    await bobSession.close();
  }
});
