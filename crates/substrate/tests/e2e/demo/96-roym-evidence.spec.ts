import { expect, test, type Locator, type Page } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  addFriend,
  closeEverything,
  conversationWith,
  ensureOwnSynOrg,
  fetchAgreement,
  findListingHit,
  hubMessage,
  loginWithDelegatedKey,
  openAgreementPanel,
  openConversation,
  openMessages,
  publishListing,
  rpcCall,
  searchOnly,
  sendQuote,
  sendRequestFromForm,
  threadMessage,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

/**
 * How long a signed record takes to be accepted. The home exchange signs its
 * receipt on a timer, and the sender asks again on a timer, so it is a few
 * minutes.
 */
const SEND_WAIT_MS = 240_000;

test.describe.configure({ mode: 'serial' });

/** Press "Check again" in a deal panel until it shows what is expected. */
async function checkUntil(panel: Locator, expected: () => Promise<void>) {
  await expect(async () => {
    const check = panel.locator('.outcome-actions .outcome-check');
    await expect(check).toBeEnabled({ timeout: 30_000 });
    await check.click();
    await expect(panel.locator('.outcome-reading')).toHaveCount(0, { timeout: 30_000 });
    await expected();
  }).toPass({ timeout: SEND_WAIT_MS, intervals: [10_000] });
}

/** Open the outcome part of a deal panel and wait until it was read. */
async function openOutcome(page: Page, quoteRecordId: string): Promise<Locator> {
  await page.bringToFront();
  const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
  await panel.locator('.outcome-open').click();
  await expect(panel.locator('.outcome-actions')).toBeVisible({ timeout: DELIVERY_WAIT_MS });
  await expect(panel.locator('.outcome-reading')).toHaveCount(0, { timeout: DELIVERY_WAIT_MS });
  return panel;
}

/** Send an opinion with a rating from the form that a button of the deal panel opens. */
async function sendOpinion(panel: Locator, button: string, rating: '1' | '2', words: string) {
  const open = panel.locator(button);
  await expect(open).toBeEnabled({ timeout: DELIVERY_WAIT_MS });
  await open.click();
  const form = panel.locator('.opinion-write-form');
  await form.locator(`.opinion-rating input[value="${rating}"]`).check();
  await form.locator('.opinion-text').fill(words);
  await form.locator('.outcome-send').click();
  await expect(form).toHaveCount(0, { timeout: 30_000 });
}

/** Wait until the exchange has this person's newest opinion. */
async function opinionTaken(panel: Locator) {
  await checkUntil(panel, async () => {
    await expect(panel.locator('.outcome-row-opinion .outcome-state').first()).toHaveText(
      hubMessage('en', 'outcome-opinion-taken'),
      { timeout: 2_000 },
    );
  });
}

/** Search no exchange yet, so that the one added next is where an offering is found. */
async function forgetExchanges(page: Page) {
  const listed = await rpcCall(page, 'exchange.sources', {});
  for (const source of (listed.result?.sources ?? []) as Array<{ did: string }>) {
    await rpcCall(page, 'exchange.remove-source', { did: source.did });
  }
  await page.reload();
}

test('Roym evidence story: a deal ends, and both write what they think of it', async ({ browser, page }, testInfo) => {
  // Each record and opinion waits for the timers of both nodes.
  test.setTimeout(900_000);
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), addr: need('ALICE_ADDR'),
    exchangeDid: need('ALICE_EXCHANGE_DID'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), did: need('BOB_DID'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };

  const runTag = Date.now().toString(36);
  const category = 'language-lessons';
  const listingTitle = `Tamil lessons (${runTag})`;
  const enquiryText = `Tamil lessons for my daughter (${runTag})`;
  const quoteScope = `Tamil lessons (${runTag})`;
  const answerText = `I gave the lesson on Sunday (${runTag})`;
  const aliceOpinion = `The lesson was moved twice (${runTag})`;
  const bobOpinion = `They were ready on time (${runTag})`;
  const aliceSecondOpinion = `It was moved, but the lesson was good (${runTag})`;
  let listingId = '';
  let quoteRecordId = '';

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  try {
    await step(bobPage, "Bob's screen: publish an offering at his exchange", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      await ensureOwnSynOrg(bobPage, bob.exchangeDid, category, 'en');
      listingId = await publishListing(
        bobPage, listingTitle, category, bob.exchangeDid, 'en', undefined, bob.addr,
        undefined, bob.shopAddr,
      );
    });

    await step(page, "Alice's screen: find it, open its page and ask", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      await forgetExchanges(page);
      const hit = await findListingHit(page, bob.exchangeDid, category, listingId, listingTitle, 'en');
      await hit.locator('.hit-open').click();
      await expect(page.locator('.shop-offering-title')).toContainText(listingTitle, {
        timeout: DELIVERY_WAIT_MS,
      });
      await page.locator('.shop-offering-ask').click();
      await expect(page.locator('.request-form')).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await sendRequestFromForm(page, enquiryText);
    });

    await step(bobPage, "Bob's screen: quote one lesson for 100 INR", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      await openConversation(bobPage, alice.addr);
      await expect(threadMessage(bobPage, enquiryText)).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await sendQuote(bobPage, enquiryText, {
        scope: quoteScope,
        give: 'One lesson, one hour',
        currency: 'INR',
        amount: '100',
        payee: bob.did,
      });
    });

    await step(page, "Alice's screen: see where opinions will go, then accept", async () => {
      await page.bringToFront();
      const quote = threadMessage(page, quoteScope);
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(quote.locator('.home-notice-warning')).toHaveText(
        hubMessage('en', 'home-notice-other-runs'),
        { timeout: DELIVERY_WAIT_MS },
      );
      await quote.locator('.accept-quote-button').click();
      const aliceConversation = await conversationWith(page, bob.addr);
      await expect
        .poll(
          async () => {
            quoteRecordId = (await fetchAgreement(page, aliceConversation, runTag))?.quote_record_id ?? '';
            return quoteRecordId;
          },
          { timeout: DELIVERY_WAIT_MS },
        )
        .not.toBe('');
    });

    await step(bobPage, "Bob's screen: say that he gave everything", async () => {
      await bobPage.bringToFront();
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      await closeEverything(panel, 'giver', DELIVERY_WAIT_MS);
      const aliceConversation = await conversationWith(page, bob.addr);
      await expect
        .poll(
          async () => {
            await rpcCall(page, 'transaction.sync', { conversation: aliceConversation });
            const agreement = await fetchAgreement(page, aliceConversation, runTag);
            return agreement?.commitments.map((c) => c.state);
          },
          { timeout: DELIVERY_WAIT_MS },
        )
        .toContain('claimed');
    });

    await step(page, "Alice's screen: publish that the lesson did not arrive", async () => {
      const panel = await openOutcome(page, quoteRecordId);
      await panel.locator('.outcome-publish').click();
      const form = panel.locator('.outcome-publish-form');
      await expect(form.locator('.outcome-owner-warning')).toContainText(
        hubMessage('en', 'home-notice-other-runs'),
        { timeout: DELIVERY_WAIT_MS },
      );
      const boxes = form.locator('.outcome-boxes input');
      await expect(boxes).toHaveCount(1);
      await boxes.check();
      await form.locator('.outcome-send').click();
      await expect(form).toHaveCount(0, { timeout: 30_000 });
      await checkUntil(panel, async () => {
        await expect(panel.locator('.outcome-row-evidence .outcome-state').first()).toHaveText(
          hubMessage('en', 'outcome-published'),
          { timeout: 2_000 },
        );
      });
    });

    await step(bobPage, "Bob's screen: read Alice's record and answer it", async () => {
      const panel = await openOutcome(bobPage, quoteRecordId);
      await checkUntil(panel, async () => {
        await expect(panel.locator('.evidence-record-line-disputed')).toBeVisible({ timeout: 2_000 });
      });
      await panel.locator('.outcome-answer').click();
      const form = panel.locator('.outcome-response-form');
      await form.locator('.outcome-response-text').fill(answerText);
      await form.locator('.outcome-send').click();
      await expect(form).toHaveCount(0, { timeout: 30_000 });
      await checkUntil(panel, async () => {
        await expect(panel.locator('.outcome-row-response .outcome-state').first()).toHaveText(
          hubMessage('en', 'outcome-answer-published'),
          { timeout: 2_000 },
        );
      });
    });

    await step(page, "Alice's screen: see the answer and take her record back", async () => {
      await page.bringToFront();
      const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
      await checkUntil(panel, async () => {
        await expect(panel.locator('.evidence-record-answer-text')).toContainText(answerText, {
          timeout: 2_000,
        });
      });
      // Everything known about Bob in one place. Her record stands under his exchange, and it is
      // hers, so the view does not warn that nobody she trusts has written about him.
      const view = panel.locator('.view-part');
      await view.locator('.view-open').click();
      await expect(view.locator('.view-column-published .evidence-record')).toContainText(
        answerText,
        { timeout: DELIVERY_WAIT_MS },
      );
      await expect(view.locator('.view-column-shown .view-shown-nothing')).toBeVisible();
      await expect(view.locator('.view-column-contacts .ask-panel')).toBeVisible();
      await expect(view.locator('.view-warning-nobody')).toHaveCount(0);
      await view.locator('.view-open').click();
    });

    await step(page, "Alice's screen: the same record, through her own exchange", async () => {
      // She runs an exchange now, names Bob's as its friend, and searches only her own.
      await ensureOwnSynOrg(page, alice.exchangeDid, category, 'en');
      await addFriend(page, bob.exchangeDid, "Bob's exchange");
      await searchOnly(page, alice.exchangeDid);
      const contactName = `Bob the teacher (${runTag})`;
      const added = await rpcCall(page, 'contacts.upsert', {
        person_did: bob.did, display_name: contactName, conversation_address: bob.addr,
      });
      expect(added.result).toBeTruthy();
      await page.getByRole('button', { name: hubMessage('en', 'tab-contacts'), exact: true }).click();
      const contact = page.locator('.contacts-screen .contact-item', { hasText: contactName });
      await contact.locator('.contacts-profile-button').click();
      const view = contact.locator('.view-part');
      await view.locator('.view-open').click();
      const friend = view.locator(`.view-friend[data-source="${bob.exchangeDid}"]`);
      await expect(friend.locator('.evidence-record')).toContainText(answerText, {
        timeout: DELIVERY_WAIT_MS,
      });
      await expect(view.locator('.view-warning-nobody')).toHaveCount(0);
    });

    await step(page, "Alice's screen: take her record back", async () => {
      await openMessages(page);
      await openConversation(page, bob.addr);
      const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
      await panel.locator('.outcome-withdraw').click();
      const form = panel.locator('.outcome-withdraw-form');
      await form.locator('.outcome-withdraw-label').selectOption('settled-otherwise');
      await form.locator('.outcome-send').click();
      await expect(form).toHaveCount(0, { timeout: 30_000 });
      await checkUntil(panel, async () => {
        await expect(panel.locator('.outcome-row-withdrawal .outcome-state').first()).toHaveText(
          hubMessage('en', 'outcome-taken-back'),
          { timeout: 2_000 },
        );
      });
    });

    await step(bobPage, "Bob's screen: the record shows that Alice took it back", async () => {
      await bobPage.bringToFront();
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      const label = hubMessage('en', 'record-label-settled-otherwise');
      await checkUntil(panel, async () => {
        await expect(panel.locator('.evidence-record')).toContainText(
          `${hubMessage('en', 'outcome-taken-back')}: ${label}`,
          { timeout: 2_000 },
        );
      });
    });

    await step(page, "Alice's screen: write an opinion that the exchange keeps closed", async () => {
      await page.bringToFront();
      const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
      await sendOpinion(panel, '.opinion-write', '1', aliceOpinion);
      await opinionTaken(panel);
      await expect(panel.locator('.opinion-line-sealed')).toBeVisible();
    });

    await step(bobPage, "Bob's screen: write his own, without seeing hers", async () => {
      await bobPage.bringToFront();
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      // The exchange has her opinion now, so this read shows that it stays closed.
      await checkUntil(panel, async () => {
        await expect(panel.locator('.opinion-line-window')).toBeVisible({ timeout: 2_000 });
      });
      await expect(panel).not.toContainText(aliceOpinion);
      await sendOpinion(panel, '.opinion-write', '2', bobOpinion);
    });

    await step(page, "Alice's screen: both opinions open, and she reads Bob's", async () => {
      await page.bringToFront();
      const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
      await checkUntil(panel, async () => {
        await expect(panel.locator('.opinion-part')).toContainText(bobOpinion, { timeout: 2_000 });
      });
    });

    await step(bobPage, "Bob's screen: read Alice's opinion", async () => {
      await bobPage.bringToFront();
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      await checkUntil(panel, async () => {
        await expect(panel.locator('.opinion-part')).toContainText(aliceOpinion, { timeout: 2_000 });
      });
    });

    await step(page, "Alice's screen: raise her rating", async () => {
      await page.bringToFront();
      const panel = await openAgreementPanel(page, quoteRecordId, DELIVERY_WAIT_MS);
      await sendOpinion(panel, '.opinion-change', '2', aliceSecondOpinion);
      await opinionTaken(panel);
    });

    await step(bobPage, "Bob's screen: the new version, the first one, and the label", async () => {
      await bobPage.bringToFront();
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      await checkUntil(panel, async () => {
        const theirs = panel.locator('.opinion-card', { hasText: aliceSecondOpinion });
        await expect(theirs.locator('.opinion-card-revised')).toBeVisible({ timeout: 2_000 });
        await expect(theirs.locator('.opinion-card-first')).toContainText(aliceOpinion, {
          timeout: 2_000,
        });
      });
    });
  } finally {
    await bobSession.close();
  }
});
