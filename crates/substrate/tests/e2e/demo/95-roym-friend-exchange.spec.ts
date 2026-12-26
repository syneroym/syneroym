import { expect, test, type Page } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  ensureOwnSynOrg,
  hubMessage,
  loginWithDelegatedKey,
  pickCategory,
  publishExistingListing,
  rpcCall,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

/** Name one friend exchange in the SynOrg settings and save them. */
async function addFriend(page: Page, address: string, label: string) {
  await page.getByRole('button', { name: hubMessage('en', 'tab-synorg'), exact: true }).click();
  const friends = page.locator('.exchange-friends');
  await expect(friends).toBeVisible({ timeout: 15_000 });
  await friends.getByPlaceholder(hubMessage('en', 'synorg-friends-add-address')).fill(address);
  await friends.getByPlaceholder(hubMessage('en', 'synorg-friends-add-label')).fill(label);
  await friends.locator('.add-friend').click();
  await expect(friends.locator(`.friend-row[data-address="${address}"]`)).toHaveCount(1);
  await page.locator('.save-exchange-settings').click();
  await expect(page.locator('.exchange-save-status')).toHaveText(hubMessage('en', 'common-saved'), {
    timeout: 15_000,
  });
}

/** Leave `exchangeDid` as the only exchange this person searches. */
async function searchOnly(page: Page, exchangeDid: string) {
  const listed = await rpcCall(page, 'exchange.sources', {});
  for (const source of (listed.result?.sources ?? []) as Array<{ did: string }>) {
    await rpcCall(page, 'exchange.remove-source', { did: source.did });
  }
  await rpcCall(page, 'exchange.add-source', { did: exchangeDid, label: 'My exchange' });
}

/**
 * List a kurta on Bob's exchange. The location box is ticked, because a want
 * that names an area matches only an offering that states where it is.
 */
async function listKurta(
  page: Page,
  title: string,
  category: string,
  bob: { addr: string; shopAddr: string; exchangeDid: string },
) {
  await page.getByRole('button', { name: hubMessage('en', 'tab-listings'), exact: true }).click();
  await page.locator('.listing-title-input').fill(title);
  await page.locator('.listing-summary-input').fill('A handloom kurta in size M.');
  await pickCategory(page.locator('.listing-categories-input'), category, 'en');
  await page.locator('.listing-address-input').fill(bob.addr);
  await page.locator('.listing-shop-address-input').fill(bob.shopAddr);
  await page.locator('.block-price .block-enabled').check();
  await page.locator('.price-amount-input').fill('600');
  await page.locator('.block-location .block-enabled').check();
  await page.locator('.save-listing').click();
  await expect(page.locator('.listing-save-result')).toContainText('int_', { timeout: 20_000 });
  await publishExistingListing(page, title, bob.exchangeDid, 'en');
}

test("Roym friend exchange story: Alice finds Bob's offering and matches through her own exchange", async ({ browser, page }, testInfo) => {
  // The want and the match each cross two nodes on a timer of up to a minute.
  test.setTimeout(420_000);
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'handicrafts';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), addr: need('ALICE_ADDR'),
    exchangeDid: need('ALICE_EXCHANGE_DID'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };
  const runTag = Date.now().toString(36);
  const firstTitle = `Cotton kurta (${runTag})`;
  const secondTitle = `Silk kurta (${runTag})`;
  const wantTitle = `A handmade kurta (${runTag})`;

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(bobPage, "Bob's screen: set up his exchange and list a cotton kurta", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      await ensureOwnSynOrg(bobPage, bob.exchangeDid, category, 'en');
      await listKurta(bobPage, firstTitle, category, bob);
    });

    await step(page, "Alice's screen: set up her own exchange and name Bob's as a friend", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      await ensureOwnSynOrg(page, alice.exchangeDid, category, 'en');
      await addFriend(page, bob.exchangeDid, "Bob's exchange");
    });

    await step(bobPage, "Bob's screen: name Alice's exchange as a friend", async () => {
      await bobPage.bringToFront();
      await addFriend(bobPage, alice.exchangeDid, "Alice's exchange");
    });

    await step(page, "Alice's screen: search her own exchange and find Bob's kurta", async () => {
      await page.bringToFront();
      await searchOnly(page, alice.exchangeDid);
      await page.reload();
      await page.getByRole('button', { name: hubMessage('en', 'tab-exchanges'), exact: true }).click();
      await expect(page.locator('.exchanges-source-row')).toHaveCount(1, { timeout: 15_000 });
      await pickCategory(page.locator('.search-categories'), category, 'en');
      await page.getByRole('button', { name: hubMessage('en', 'exchanges-search-button'), exact: true }).click();
      const hit = page.locator('.search-hit', { hasText: firstTitle });
      await expect(hit).toHaveCount(1, { timeout: 30_000 });
      await expect(hit.locator('.hit-through-friend')).toBeVisible();
    });

    await step(page, "Alice's screen: ask for a kurta; the screen says Bob's exchange gets it too", async () => {
      // The search screen has its own "Wants" button, so pick the tab itself.
      await page.locator('button[data-tab="wants"]').click();
      await expect(page.locator('.wants-screen')).toBeVisible({ timeout: 15_000 });
      await page.locator('.want-new-button').click();
      await expect(page.locator('.want-notify')).toBeChecked();
      await page.locator('.want-title-input').fill(wantTitle);
      await page.locator('.want-summary-input').fill('Looking for a handmade kurta');
      await page.locator('.want-description-input').fill('A handmade kurta in size M');
      await pickCategory(page.locator('.want-categories'), category, 'en');
      await page.locator('.want-area-label').fill('Near the market');
      await page.locator('.want-editor-submit').click();
      await expect(page.locator('.want-row', { hasText: wantTitle })).toHaveCount(1, {
        timeout: 20_000,
      });
      const row = page.locator('.want-row', { hasText: wantTitle }).first();
      await row.locator('.want-publish-button').click();
      await row.locator(`.want-publish-source[value="${alice.exchangeDid}"]`).check();
      // The line is shown before publishing, so Alice knows who else gets the want.
      await expect(row.locator('.want-publish-friends')).toContainText("Bob's exchange", {
        timeout: 15_000,
      });
      await row.locator('.want-publish-submit').click();
      await expect(
        row.locator(`.want-published-row[data-address="${alice.exchangeDid}"]`),
      ).toHaveCount(1, { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: list a silk kurta", async () => {
      await bobPage.bringToFront();
      await listKurta(bobPage, secondTitle, category, bob);
    });

    await step(page, "Alice's screen: the Matches tab shows the silk kurta from Bob's exchange", async () => {
      await page.bringToFront();
      await expect(page.locator('.matches-badge')).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await page.locator('button[data-tab="matches"]').click();
      await expect(page.locator('.matches-screen')).toBeVisible({ timeout: 15_000 });
      const silk = page.locator('.match-item', { hasText: secondTitle });
      await expect(silk).toHaveCount(1, { timeout: DELIVERY_WAIT_MS });
      await expect(silk.locator('.match-own-title')).toHaveText(wantTitle);
      await expect(silk.locator('.match-exchange')).toBeVisible();
    });
  } finally {
    await bobSession.close();
  }
});
