import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  askFromHit, ensureOwnSynOrg, findListingHit, loginWithDelegatedKey, openConversation,
  openMessages, publishListing, sendRequestFromForm, threadMessage,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

// The no-mailbox warning waits for two drive runs and one outbox attempt, so
// the story needs more time than a single card does.
test.setTimeout(300_000);

test('Roym EEP story: Alice pays part of a deal with an EEP and both wallets show it', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
    shopAddr: need('ALICE_SHOP_ADDR'), directoryDid: need('ALICE_DIRECTORY_DID'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), did: need('BOB_DID'), addr: need('BOB_ADDR'),
    directoryDid: need('BOB_DIRECTORY_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };

  const runTag = Date.now().toString(36);
  const aliceTitle = `Guitar lessons (${runTag})`;
  const bobTitle = `Hindi lesson with EEP (${runTag})`;
  const enquiryText = `Hindi lesson, part with an EEP (${runTag})`;
  const quoteScope = `Hindi lesson (${runTag})`;
  const eepSentence = 'I will make an earnest effort to accept this promise';

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(page, "Alice's screen: sign in", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
    });

    await step(bobPage, "Bob's screen: sign in", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
    });

    await step(page, "Alice's screen: publish an active offering, so she may issue an EEP", async () => {
      // Alice publishes to her own directory: only a member may publish into
      // another person's.
      await ensureOwnSynOrg(page, alice.directoryDid, 'language-lessons', 'en');
      await publishListing(
        page, aliceTitle, 'language-lessons', alice.directoryDid, 'en', undefined, alice.addr,
        undefined, alice.shopAddr,
      );
    });

    let bobListingId = '';
    await step(bobPage, "Bob's screen: publish an offering that accepts EEPs", async () => {
      await ensureOwnSynOrg(bobPage, bob.directoryDid, 'language-lessons', 'en');
      bobListingId = await publishListing(
        bobPage, bobTitle, 'language-lessons', bob.directoryDid, 'en', undefined, bob.addr,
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
        bob.shopAddr,
      );
    });

    await step(page, "Alice's screen: find Bob's offering and tap Ask", async () => {
      const hit = await findListingHit(
        page, bob.directoryDid, 'language-lessons', bobListingId, bobTitle, 'en',
      );
      await askFromHit(page, hit, bobListingId, 'language-lessons');
    });

    await step(page, "Alice's screen: send Bob an enquiry", async () => {
      await sendRequestFromForm(page, enquiryText);
    });

    await step(bobPage, "Bob's screen: the quote form adds an EEP line from Alice", async () => {
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      const request = threadMessage(bobPage, enquiryText).first();
      await expect(request).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await request.locator('.quote-request-button').click();
      const form = bobPage.locator('.quote-form');
      await expect(form).toBeVisible();
      await form.locator('.quote-scope-input').fill(quoteScope);
      await form.locator('.quote-give-input').fill('One Hindi lesson, one hour');
      await form.locator('.quote-currency-input').fill('INR');
      // The offering accepts EEPs, so the form offers the line for Alice.
      const eepRow = form.locator('.quote-commitment-row').last();
      await expect(eepRow.locator('.quote-row-kind-select')).toHaveValue('eep', {
        timeout: 15_000,
      });
      await eepRow.locator('.quote-row-value-input').fill('200');
      await eepRow.locator('.quote-row-eep-life').selectOption('12');
      // Alice pays the rest in money on the line the form already has.
      await form.locator('.quote-amount-input').fill('100');
      await form.locator('.quote-payee-input').fill(bob.did);
      await expect(form.locator('.quote-size-line')).toBeVisible();
      await form.locator('.submit-quote-button').click();
      await expect(form).toHaveCount(0, { timeout: 15_000 });
    });

    await step(page, "Alice's screen: the quote shows the EEP line and Alice accepts", async () => {
      await page.bringToFront();
      const quote = threadMessage(page, quoteScope);
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(quote).toContainText('EEP');
      await expect(quote).toContainText('₹200');
      await quote.locator('.accept-quote-button').click();
      await expect(page.locator('.accept-mt-box')).toHaveCount(0);
    });

    await step(page, "Both conversations show the EEP card with the sentence", async () => {
      const aliceCard = page.locator('.thread-messages .card-eep').last();
      await expect(aliceCard).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(aliceCard).toContainText(eepSentence);
      await expect(aliceCard).toContainText('₹200');

      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      const bobCard = bobPage.locator('.thread-messages .card-eep').last();
      await expect(bobCard).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(bobCard).toContainText(eepSentence);
    });

    await step(page, "Alice's wallet shows the EEP she issued", async () => {
      await page.getByRole('button', { name: 'Wallet', exact: true }).click();
      await expect(page.locator('.wallet-screen')).toBeVisible();
      await expect(page.locator('.wallet-issued .wallet-eep').first()).toContainText(eepSentence);
      await expect(page.locator('.wallet-issued .wallet-eep').first()).toContainText('₹200');
    });

    await step(bobPage, "Bob's wallet shows the EEP he holds and the no-mailbox warning", async () => {
      await bobPage.getByRole('button', { name: 'Wallet', exact: true }).click();
      await expect(bobPage.locator('.wallet-screen')).toBeVisible();
      await expect(bobPage.locator('.wallet-held .wallet-eep').first()).toContainText('₹200');
      // Two drive runs and one outbox attempt stand between the issue and the
      // warning, so the story waits for it with a bounded poll.
      await expect(bobPage.locator('.wallet-eep-no-mailbox').first()).toBeVisible({
        timeout: 240_000,
      });
    });
  } finally {
    await bobSession.close();
  }
});
