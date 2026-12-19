import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  hubMessage, issueOwnCredential, loginWithDelegatedKey, pickCategory, publishListing, rpcCall,
} from '../hub-helpers';
import {
  addAuthority, addReader, openSynOrg, readExchangeAddress, setUpMembershipOnly, waitForLastRead,
} from '../hub-helpers-synorg';
import { newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test('Roym cross-SynOrg story: Bob\'s exchange accepts a member of Alice\'s guild on another node', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'cook';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
    shopAddr: need('ALICE_SHOP_ADDR'), membershipDid: need('ALICE_MEMBERSHIP_DID'),
  };
  const bob = { hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), exchangeDid: need('BOB_EXCHANGE_DID') };
  const listingTitle = `Cross-guild cooking class (${Date.now().toString(36)})`;
  let bobAddress = '';
  let issuer = '';
  let listingId = '';

  const aliceSession = await newSession(browser, testInfo);
  const alicePage = await aliceSession.newPage();

  try {
    await step(page, "Bob's screen: copy the address of his exchange", async () => {
      await page.goto(bob.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, bob.key);
      await openSynOrg(page);
      bobAddress = await readExchangeAddress(page);
      expect(bobAddress).toBe(bob.exchangeDid);
    });

    await step(alicePage, "Alice's screen: set up a guild and let Bob's exchange read it", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);
      await setUpMembershipOnly(alicePage, "Alice's Kitchen Guild", category);
      await addReader(alicePage, bobAddress, "Bob's exchange");
    });

    await step(page, "Bob's screen: add Alice's guild to his exchange", async () => {
      await page.bringToFront();
      await openSynOrg(page);
      issuer = await addAuthority(page, alice.membershipDid);
      expect(issuer).toBe(alice.did);
      await openSynOrg(page);
      await pickCategory(page.locator('.exchange-categories'), category, 'en');
      await page.locator('.save-exchange-settings').click();
      await expect(page.locator('.exchange-save-status')).toHaveText(hubMessage('en', 'common-saved'), {
        timeout: 15_000,
      });
    });

    await step(alicePage, "Alice's screen: give herself a credential and publish a cooking class to Bob", async () => {
      await alicePage.bringToFront();
      await issueOwnCredential(alicePage, category);
      listingId = await publishListing(
        alicePage, listingTitle, category, bob.exchangeDid, 'en', undefined, alice.addr, undefined,
        alice.shopAddr,
      );
    });

    await step(page, "Bob's screen: wait until his exchange has read Alice's guild", async () => {
      await page.bringToFront();
      await openSynOrg(page);
      await waitForLastRead(page, issuer);
    });

    await step(page, "Bob's screen: trust Alice's guild and find the class as a valid member's", async () => {
      await page.bringToFront();
      // The Trusted authorities list has no add form. Its offer names an exchange's first authority,
      // which is Bob's own guild, so the trust record is added directly.
      const added = await rpcCall(page, 'trust.add', { address: alice.membershipDid, issuer_did: alice.did });
      expect(added.error, 'Bob trusts Alice\'s guild').toBeUndefined();
      await page.getByRole('button', { name: hubMessage('en', 'tab-exchanges'), exact: true }).click();
      await expect(page.locator('.exchanges-sources h3')).toBeVisible({ timeout: 15_000 });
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
  } finally {
    await aliceSession.close();
  }
});
