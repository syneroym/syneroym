import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  ensureOwnSynOrg, findListingHit, loginWithDelegatedKey, openConversation, openMessages,
  publishListing, saveProfile, sendRequestFromForm, threadMessage,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test('Roym EEP demand story: Bob redeems a promise, and Alice answers with a quote', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
    shopAddr: need('ALICE_SHOP_ADDR'), exchangeDid: need('ALICE_EXCHANGE_DID'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), did: need('BOB_DID'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };

  const runTag = Date.now().toString(36);
  const aliceTitle = `Demand lesson (${runTag})`;
  const bobTitle = `Promise for a Hindi lesson (${runTag})`;
  const requestText = `I want to earn your promise (${runTag})`;
  const issueScope = `Lesson paid with your promise (${runTag})`;
  const eepSentence = 'I will make an earnest effort to accept this promise';

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(page, "Alice's screen: sign in and set her profile", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      await saveProfile(page, 'Alice', alice.addr, alice.shopAddr);
    });

    await step(bobPage, "Bob's screen: sign in and set his profile", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      await saveProfile(bobPage, 'Bob', bob.addr, bob.shopAddr);
    });

    let aliceListingId = '';
    await step(page, "Alice's screen: publish the lesson offering she will honour", async () => {
      await ensureOwnSynOrg(page, alice.exchangeDid, 'language-lessons', 'en');
      aliceListingId = await publishListing(
        page, aliceTitle, 'language-lessons', alice.exchangeDid, 'en', undefined, alice.addr,
        undefined, alice.shopAddr,
      );
    });

    let bobListingId = '';
    await step(bobPage, "Bob's screen: publish an offering that accepts a promise", async () => {
      await ensureOwnSynOrg(bobPage, bob.exchangeDid, 'language-lessons', 'en');
      bobListingId = await publishListing(
        bobPage, bobTitle, 'language-lessons', bob.exchangeDid, 'en', undefined, bob.addr,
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

    await step(page, "Alice's screen: ask Bob for the lesson and give her promise", async () => {
      const hit = await findListingHit(
        page, bob.exchangeDid, 'language-lessons', bobListingId, bobTitle, 'en',
      );
      await hit.locator('.hit-engage').click();
      await expect(page.locator('.request-form')).toBeVisible({ timeout: 15_000 });
      await sendRequestFromForm(page, requestText);
    });

    await step(bobPage, "Bob's screen: quote the lesson with Alice's promise", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      const request = threadMessage(bobPage, requestText).first();
      await expect(request).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await request.locator('.quote-request-button').click();
      const form = bobPage.locator('.quote-form');
      await expect(form).toBeVisible();
      await form.locator('.quote-scope-input').fill(issueScope);
      await form.locator('.quote-give-input').fill('One Hindi lesson, one hour');
      await form.locator('.quote-currency-input').fill('INR');
      const eepRow = form.locator('.quote-commitment-row').last();
      await expect(eepRow.locator('.quote-row-kind-select')).toHaveValue('eep', {
        timeout: 15_000,
      });
      await eepRow.locator('.quote-row-value-input').fill('300');
      await eepRow.locator('.quote-row-eep-life').selectOption('12');
      await form.locator('.quote-amount-input').fill('100');
      await form.locator('.quote-payee-input').fill(bob.did);
      await form.locator('.submit-quote-button').click();
      await expect(form).toHaveCount(0, { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: set a limit on Alice's promises from the quote", async () => {
      const quote = threadMessage(bobPage, issueScope).first();
      await expect(quote.locator('.quote-limit-projected')).toContainText('₹300', { timeout: 15_000 });
      await quote.locator('.quote-limit-set-button').click();
      await quote.locator('.quote-limit-input').fill('200');
      await quote.locator('.quote-limit-save-button').click();
      await expect(quote.locator('.quote-limit-over')).toContainText('₹200', { timeout: 15_000 });
    });

    await step(page, "Alice's screen: accept the quote and Bob holds her promise", async () => {
      await page.bringToFront();
      const quote = threadMessage(page, issueScope);
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await quote.locator('.accept-quote-button').click();
      await expect(page.locator('.accept-mt-box')).toHaveCount(0);

      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      const newCard = bobPage
        .locator('.thread-messages .card-eep', { hasText: '₹300' })
        .last();
      await expect(newCard).toContainText(eepSentence, { timeout: DELIVERY_WAIT_MS });
      await bobPage.getByRole('button', { name: 'Wallet', exact: true }).click();
      const held = bobPage
        .locator('.wallet-held .wallet-eep')
        .filter({ hasText: '₹300' })
        .first();
      await expect(held).toContainText(eepSentence, { timeout: DELIVERY_WAIT_MS });
    });

    await step(page, "Alice's screen: Alice's wallet shows the total she stated", async () => {
      await page.bringToFront();
      await expect(async () => {
        await page.getByRole('button', { name: 'Wallet', exact: true }).click();
        await expect(page.locator('.wallet-stated-total-line')).toContainText('₹300', { timeout: 5_000 });
      }).toPass({ timeout: DELIVERY_WAIT_MS });
    });

    await step(bobPage, "Bob's screen: Bob's statement lists Alice's promise", async () => {
      await bobPage.bringToFront();
      await bobPage.getByRole('button', { name: 'Statement', exact: true }).click();
      await bobPage.locator('.statement-show-button').click();
      await expect(bobPage.locator('.statement-eep-end')).toContainText('₹300', { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: redeem the promise from Alice's offering", async () => {
      const hit = await findListingHit(
        bobPage, alice.exchangeDid, 'language-lessons', aliceListingId, aliceTitle, 'en',
      );
      await hit.locator('.hit-open').click();
      await expect(bobPage.locator('.shop-offering-title')).toContainText(aliceTitle, {
        timeout: 15_000,
      });
      const redeem = bobPage.locator('.shop-demand-open');
      await expect(redeem).toBeVisible({ timeout: 15_000 });
      await redeem.click();
      const form = bobPage.locator('.shop-demand-form');
      await expect(form).toBeVisible();
      await form.locator('.shop-demand-send').click();
      await expect(bobPage.locator('.wallet-screen')).toBeVisible({ timeout: 15_000 });
      const sent = bobPage.locator('.wallet-demand-sent .wallet-demand').first();
      await expect(sent).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(sent).toContainText(aliceTitle);
    });

    await step(page, "Alice's screen: answer the request with a quote", async () => {
      await page.bringToFront();
      await expect(async () => {
        await page.getByRole('button', { name: 'Wallet', exact: true }).click();
        await expect(page.locator('.wallet-demand-received .wallet-demand').first()).toBeVisible({
          timeout: 5_000,
        });
      }).toPass({ timeout: DELIVERY_WAIT_MS });
      const received = page.locator('.wallet-demand-received .wallet-demand').first();
      await received.locator('.wallet-demand-answer').click();
      const form = received.locator('.quote-form');
      await expect(form).toBeVisible({ timeout: 15_000 });
      await expect(form.locator('.quote-scope-input')).toHaveValue(aliceTitle);
      await expect(form.locator('.quote-row-eep-return-select:visible')).toHaveCount(1, {
        timeout: 15_000,
      });
      await form.locator('.submit-quote-button').click();
      await expect(form).toHaveCount(0, { timeout: 15_000 });
    });

    await step(bobPage, "Bob's screen: the quote answers his request and shows the price line", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      const quote = threadMessage(bobPage, aliceTitle).first();
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(quote.locator('.quote-answers-demand')).toHaveText('Answers your request');
      await expect(quote.locator('.quote-price-check')).toBeVisible();
      // Bob got the promise in a deal through his exchange, and the quote
      // names the same one.
      await expect(quote.locator('.quote-exchange-check')).toContainText(
        'You got this promise in a deal from the same exchange.',
      );
    });
  } finally {
    await bobSession.close();
  }
});
