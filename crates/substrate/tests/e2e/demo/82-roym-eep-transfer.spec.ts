import { execFileSync } from 'child_process';
import * as path from 'path';
import { expect, test, type Page } from '@playwright/test';
import { bootThirdNode, readDemoEnv, restartThirdNode, stopThirdNode } from '../demo-nodes';
import {
  askFromHit, ensureOwnSynOrg, findListingHit, loginWithDelegatedKey, openConversation,
  openMessages, publishListing, rpcCall, saveProfile, sendRequest, sendRequestFromForm,
  threadMessage,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';
const CAROL_SCRIPT = '82-roym-eep-transfer.sh';
const CATEGORY = 'language-lessons';

test.describe.configure({ mode: 'serial' });

/** Open a conversation again until the awaited item shows, so a stale thread does not fail. */
async function reopenUntil(
  page: Page,
  address: string,
  check: () => Promise<void>,
  timeout = DELIVERY_WAIT_MS,
) {
  await expect(async () => {
    await openMessages(page);
    await openConversation(page, address);
    await check();
  }).toPass({ timeout });
}

test.afterAll(async () => {
  await stopThirdNode();
});

test('Roym EEP transfer story: the third node comes up', async () => {
  test.setTimeout(300_000);
  await bootThirdNode();
  execFileSync('bash', [path.join(__dirname, CAROL_SCRIPT)], { stdio: 'inherit' });
});

test('Roym EEP transfer story: Alice gives Bob a promise that Carol made', async ({ browser, page }, testInfo) => {
  test.setTimeout(900_000);
  const env = readDemoEnv();
  const need = (key: string, script = SCRIPT) => requireEnv(env, key, script);
  const person = (name: string, script = SCRIPT) => ({
    hub: need(`${name}_HUB_URL`, script),
    key: need(`${name}_KEY`, script),
    did: need(`${name}_DID`, script),
    addr: need(`${name}_ADDR`, script),
  });
  const alice = { ...person('ALICE'), shopAddr: need('ALICE_SHOP_ADDR'), exchangeDid: need('ALICE_EXCHANGE_DID') };
  const bob = { ...person('BOB'), shopAddr: need('BOB_SHOP_ADDR'), exchangeDid: need('BOB_EXCHANGE_DID') };
  const carol = {
    ...person('CAROL', CAROL_SCRIPT),
    shopAddr: need('CAROL_SHOP_ADDR', CAROL_SCRIPT),
    exchangeDid: need('CAROL_EXCHANGE_DID', CAROL_SCRIPT),
  };

  const runTag = Date.now().toString(36);
  const aliceTitle = `Lesson paid with an EEP (${runTag})`;
  const carolTitle = `Carol's offering (${runTag})`;
  const issueRequest = `I want a lesson, I pay with my promise (${runTag})`;
  const issueScope = `Lesson paid with Carol's promise (${runTag})`;
  const transferRequest = `Please pass me that promise (${runTag})`;
  const transferScope = `Pass the promise (${runTag})`;
  const eepSentence = 'I will make an earnest effort to accept this promise';

  const bobSession = await newSession(browser, testInfo);
  const carolSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();
  const carolPage = await carolSession.newPage();
  const signIn = async (who: typeof page, hub: string, key: string) => {
    await who.goto(hub);
    await who.waitForLoadState('networkidle');
    await loginWithDelegatedKey(who, key);
  };

  try {
    await step(carolPage, "Carol's screen: sign in and set her profile", async () => {
      await signIn(carolPage, carol.hub, carol.key);
      await saveProfile(carolPage, 'Carol', carol.addr, carol.shopAddr);
    });

    await step(page, "Alice's screen: sign in and set her profile", async () => {
      await signIn(page, alice.hub, alice.key);
      await saveProfile(page, 'Alice', alice.addr, alice.shopAddr);
    });

    await step(bobPage, "Bob's screen: sign in and set his profile", async () => {
      await signIn(bobPage, bob.hub, bob.key);
      await saveProfile(bobPage, 'Bob', bob.addr, bob.shopAddr);
    });

    let aliceListingId = '';
    await step(page, "Alice's screen: publish an offering that accepts promises", async () => {
      await ensureOwnSynOrg(page, alice.exchangeDid, CATEGORY, 'en');
      aliceListingId = await publishListing(
        page, aliceTitle, CATEGORY, alice.exchangeDid, 'en', undefined, alice.addr,
        {
          acceptance: 'confirm-first',
          notLimited: true,
          cap: '20',
          quoteHours: '1',
          paymentTiming: 'none',
          cancellation: 'Free until 24 hours before',
          refund: 'Full refund',
          dispute: 'Write to us first',
          acceptsEep: true,
        },
        alice.shopAddr,
      );
    });

    let carolListingId = '';
    await step(carolPage, "Carol's screen: publish an active offering so she may issue a promise", async () => {
      await ensureOwnSynOrg(carolPage, carol.exchangeDid, CATEGORY, 'en');
      carolListingId = await publishListing(
        carolPage, carolTitle, CATEGORY, carol.exchangeDid, 'en', undefined, carol.addr,
        undefined, carol.shopAddr,
      );
      expect(carolListingId).toBeTruthy();
    });

    await step(carolPage, "Carol's screen: ask Alice for a lesson and pay with her promise", async () => {
      const hit = await findListingHit(
        carolPage, alice.exchangeDid, CATEGORY, aliceListingId, aliceTitle, 'en',
      );
      await askFromHit(carolPage, hit, aliceListingId, CATEGORY);
      await sendRequestFromForm(carolPage, issueRequest);
    });

    await step(page, "Alice's screen: quote the lesson with Carol's promise", async () => {
      await page.bringToFront();
      await reopenUntil(page, carol.addr, async () => {
        await expect(threadMessage(page, issueRequest).first()).toBeVisible({ timeout: 5_000 });
      });
      const request = threadMessage(page, issueRequest).first();
      await request.locator('.quote-request-button').click();
      const form = page.locator('.quote-form');
      await expect(form).toBeVisible();
      await form.locator('.quote-scope-input').fill(issueScope);
      await form.locator('.quote-give-input').fill('One lesson, one hour');
      await form.locator('.quote-currency-input').fill('INR');
      const eepRow = form.locator('.quote-commitment-row').last();
      await expect(eepRow.locator('.quote-row-kind-select')).toHaveValue('eep', {
        timeout: 15_000,
      });
      await eepRow.locator('.quote-row-value-input').fill('300');
      await eepRow.locator('.quote-row-eep-life').selectOption('12');
      await form.locator('.quote-amount-input').fill('100');
      await form.locator('.quote-payee-input').fill(alice.did);
      await form.locator('.submit-quote-button').click();
      await expect(form).toHaveCount(0, { timeout: 15_000 });
    });

    await step(carolPage, "Carol's screen: accept, and Alice holds Carol's promise", async () => {
      await carolPage.bringToFront();
      await reopenUntil(carolPage, alice.addr, async () => {
        await expect(threadMessage(carolPage, issueScope).first()).toBeVisible({ timeout: 5_000 });
      });
      const quote = threadMessage(carolPage, issueScope).first();
      await quote.locator('.accept-quote-button').click();
      await expect(carolPage.locator('.accept-mt-box')).toHaveCount(0);

      await page.bringToFront();
      await reopenUntil(page, carol.addr, async () => {
        const card = page.locator('.thread-messages .card-eep', { hasText: '₹300' }).last();
        await expect(card).toContainText(eepSentence, { timeout: 5_000 });
      });
      await page.getByRole('button', { name: 'Wallet', exact: true }).click();
      const held = page.locator('.wallet-held .wallet-eep').filter({ hasText: '₹300' }).first();
      await expect(held).toContainText(eepSentence, { timeout: DELIVERY_WAIT_MS });
    });

    await step(page, "Carol's node goes off; Alice opens Bob's chat from the wallet", async () => {
      await stopThirdNode();
      await carolSession.close();
      await page.bringToFront();
      const added = await rpcCall(page, 'contacts.upsert', {
        person_did: bob.did, display_name: 'Bob', conversation_address: bob.addr,
      });
      expect(added.result).toBeTruthy();
      await page.getByRole('button', { name: 'Wallet', exact: true }).click();
      const held = page.locator('.wallet-held .wallet-eep').filter({ hasText: '₹300' }).first();
      await expect(held.locator('.transfer-wallet-give-open')).toBeVisible({ timeout: 15_000 });
      await held.locator('.transfer-wallet-give-open').click();
      await page.locator('.transfer-give-person').fill(bob.did);
      await page.locator('.transfer-give-send').click();
      await expect(page.locator('.messages-screen')).toBeVisible({ timeout: 15_000 });
      await expect(page.locator('.open-error')).toHaveText('');
    });

    await step(bobPage, "Bob's screen: ask Alice to pass him the promise", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      await sendRequest(bobPage, transferRequest, CATEGORY);
    });

    await step(page, "Alice's screen: quote the promise as an eep-transfer", async () => {
      await page.bringToFront();
      await reopenUntil(page, bob.addr, async () => {
        await expect(threadMessage(page, transferRequest).first()).toBeVisible({ timeout: 5_000 });
      });
      const request = threadMessage(page, transferRequest).first();
      await request.locator('.quote-request-button').click();
      const form = page.locator('.quote-form');
      await expect(form).toBeVisible();
      await form.locator('.quote-scope-input').fill(transferScope);
      await form.locator('.quote-currency-input').fill('INR');
      await form.locator('.quote-commitment-row').last().locator('.quote-row-remove-button').click();
      const row = form.locator('.quote-commitment-row').first();
      const kind = row.locator('.quote-row-kind-select');
      await expect(kind.locator('option[value="eep-transfer"]')).toHaveCount(1, {
        timeout: 15_000,
      });
      await kind.selectOption('eep-transfer');
      await expect(row.locator('.quote-row-eep-transfer-select')).toBeVisible({ timeout: 15_000 });
      await expect(row.locator('.quote-row-value-input')).toHaveValue('300.00');
      await form.locator('.submit-quote-button').click();
      await expect(form).toHaveCount(0, { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: the quote names Carol, and Bob looks her up before he accepts", async () => {
      await bobPage.bringToFront();
      await reopenUntil(bobPage, alice.addr, async () => {
        const found = threadMessage(bobPage, transferScope).first();
        await expect(found).toBeVisible({ timeout: 5_000 });
        await expect(found.locator('.transfer-quote-slot')).toBeVisible({ timeout: 5_000 });
      });
      const quote = threadMessage(bobPage, transferScope).first();
      await expect(quote).toContainText('₹300');
      const slot = quote.locator('.transfer-quote-slot');
      await expect(slot.locator('.transfer-quote-line')).toContainText('₹300', { timeout: 15_000 });
      await expect(slot.locator('.transfer-quote-issuer')).toContainText(carol.did);
      await expect(slot.locator('.transfer-signature-checked')).toBeVisible({ timeout: 15_000 });
      await slot.locator('.view-open').click();
      await expect(slot.locator('.view-panel')).toBeVisible({ timeout: 15_000 });
      const accept = quote.locator('.accept-quote-button');
      await expect(accept).toBeEnabled({ timeout: 15_000 });
      await accept.click();
      await expect(bobPage.locator('.accept-mt-box')).toHaveCount(0);
    });

    await step(page, "Alice's screen: the deal says the promise is on its way to Bob", async () => {
      await page.bringToFront();
      await reopenUntil(page, bob.addr, async () => {
        const state = page.locator('.agreement-panel .transfer-state-endorsed').last();
        await expect(state).toContainText('On its way to', { timeout: 5_000 });
      });
    });

    await step(bobPage, "Carol's node starts again, and Bob's wallet shows the promise in his name", async () => {
      await restartThirdNode();
      await bobPage.bringToFront();
      await expect(async () => {
        await bobPage.getByRole('button', { name: 'Wallet', exact: true }).click();
        const transferred = bobPage
          .locator('.wallet-held .wallet-eep')
          .filter({ hasText: '₹300' })
          .filter({ has: bobPage.locator('.wallet-eep-cause', { hasText: 'Passed on' }) });
        await expect(transferred.first()).toContainText(eepSentence, { timeout: 5_000 });
        await expect(transferred.first().locator('.wallet-eep-cause')).toContainText('Passed on', {
          timeout: 5_000,
        });
      }).toPass({ timeout: 300_000 });
    });
  } finally {
    await carolSession.close();
    await bobSession.close();
  }
});
