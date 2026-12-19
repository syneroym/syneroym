import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  ensureOwnSynOrg, hubMessage, loginWithDelegatedKey, openConversation, openMessages, rpcCall,
} from '../hub-helpers';
import {
  closeWant, openWantBids, publishWant, reviseBidInChat, searchWantHit, sendBidFromHit, writeWant,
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

    await step(bobPage, "Bob's screen: revise his first bid to 600", async () => {
      await bobPage.bringToFront();
      await reviseBidInChat(bobPage, alice.addr, 'Basmati rice 5 kg', '600');
    });

    await step(page, "Alice's screen: see both bids with the revised one, accept it and close the want", async () => {
      await page.bringToFront();
      await expect
        .poll(
          async () => {
            await rpcCall(page, 'transaction.drive', {});
            const listed = await rpcCall(page, 'transaction.bids', { intent_id: wantId });
            const rows = (listed.result?.bids ?? []) as Array<{
              totals?: { gives_minor?: number };
            }>;
            return rows.map((row) => row.totals?.gives_minor ?? 0).sort((a, b) => a - b);
          },
          { timeout: 60_000 },
        )
        .toEqual([60_000, 90_000]);
      const list = await openWantBids(page, wantTitle);
      await expect(list.locator('.want-bid')).toHaveCount(2, { timeout: 20_000 });
      const first = list.locator('.want-bid').filter({ hasText: '600' }).first();
      await expect(first.locator('.want-bid-version')).toContainText('2', { timeout: 15_000 });
      await first.locator('.want-bid-accept').click();
      await expect(first.locator('.want-bid-state')).toHaveText(/Accepting|Accepted/, {
        timeout: 20_000,
      });
      await closeWant(page, wantTitle);
      await expect(page.locator('.want-close-out')).toContainText('closed', { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: the other bid is declined with the want-closed sentence", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      await expect(bobPage.locator('.card-deal-decline').last()).toContainText('This want is closed', {
        timeout: 30_000,
      });
    });
  } finally {
    await bobSession.close();
  }
});
