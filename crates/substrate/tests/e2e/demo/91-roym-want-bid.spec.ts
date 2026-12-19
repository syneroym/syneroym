import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import { ensureOwnSynOrg, hubMessage, loginWithDelegatedKey, rpcCall } from '../hub-helpers';
import {
  closeWant, openWantBids, publishWant, searchWantHit, sendBidFromHit, writeWant,
} from '../hub-helpers-want';
import { newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test("Roym want-bid story: Alice publishes a want, Bob bids, and closing declines the other bid", async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'groceries';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), exchangeDid: need('BOB_EXCHANGE_DID'),
    addr: need('BOB_ADDR'),
  };
  const wantTitle = `Basmati rice (${Date.now().toString(36)})`;
  let wantId = '';
  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(page, "Bob's screen: set up his exchange and admit Alice", async () => {
      await page.goto(bob.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, bob.key);
      await ensureOwnSynOrg(page, bob.exchangeDid, category, 'en');
      const issued = await rpcCall(page, 'credential.issue', {
        member_did: alice.did,
        categories: [category],
        expires_at_secs: Math.floor(Date.now() / 1000) + 365 * 24 * 3600,
      });
      expect(issued.result?.record_id).toBeTruthy();
    });

    await step(page, "Alice's screen: write and publish a want", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      wantId = await writeWant(
        page, wantTitle, 'Need rice for the week', 'Any local basmati rice', category,
      );
      await publishWant(page, wantTitle, bob.exchangeDid);
    });

    await step(bobPage, "Bob's screen: find the want and send two bids", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      let hit = await searchWantHit(bobPage, bob.exchangeDid, wantId, wantTitle);
      await sendBidFromHit(bobPage, hit, 'Basmati rice 5 kg', '500', bob.addr);
      hit = await searchWantHit(bobPage, bob.exchangeDid, wantId, wantTitle);
      await sendBidFromHit(bobPage, hit, 'Basmati rice 10 kg', '900', bob.addr);
    });

    await step(page, "Alice's screen: see both bids, accept one and close the want", async () => {
      await page.bringToFront();
      const list = await openWantBids(page, wantTitle);
      await expect(list.locator('.want-bid')).toHaveCount(2, { timeout: 20_000 });
      const first = list.locator('.want-bid').filter({ hasText: '500' }).first();
      await first.locator('.want-bid-accept').click();
      await expect(first).toHaveCount(0, { timeout: 20_000 });
      await closeWant(page, wantTitle);
      await expect(page.locator('.want-close-out')).toContainText('closed', { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: the other bid is declined with the want-closed sentence", async () => {
      await bobPage.bringToFront();
      await bobPage.getByRole('button', { name: hubMessage('en', 'tab-messages'), exact: true }).click();
      await expect(bobPage.locator('.messages-screen')).toBeVisible({ timeout: 15_000 });
      await expect(bobPage.locator('.card-deal-decline').last()).toContainText('This want is closed', {
        timeout: 30_000,
      });
    });
  } finally {
    await bobSession.close();
  }
});
