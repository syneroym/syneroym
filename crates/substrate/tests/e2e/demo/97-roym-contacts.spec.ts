import { execFileSync } from 'child_process';
import * as path from 'path';
import { expect, test, type Page } from '@playwright/test';
import { bootThirdNode, readDemoEnv, stopThirdNode } from '../demo-nodes';
import {
  conversationWith,
  fetchAgreement,
  hubMessage,
  loginWithDelegatedKey,
  openAgreementPanel,
  openConversation,
  openMessages,
  rpcCall,
  saveProfile,
  sendQuote,
  sendRequest,
  threadMessage,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';
const CAROL_SCRIPT = '97-roym-carol.sh';
const CATEGORY = 'language-lessons';

test.describe.configure({ mode: 'serial' });

test.afterAll(async () => {
  await stopThirdNode();
});

/** Add a contact with a name. The Contacts screen has no field for the name. */
async function addNamedContact(page: Page, name: string, did: string, address: string) {
  const added = await rpcCall(page, 'contacts.upsert', {
    person_did: did, display_name: name, conversation_address: address,
  });
  expect(added.result).toBeTruthy();
}

/** Ask for one lesson in a chat, so that the deal names no exchange. */
async function askForLesson(page: Page, address: string, words: string) {
  await page.bringToFront();
  await openMessages(page);
  await openConversation(page, address);
  await sendRequest(page, words, CATEGORY);
}

async function quoteLesson(page: Page, address: string, request: string, scope: string, payee: string) {
  await page.bringToFront();
  await openMessages(page);
  await openConversation(page, address);
  await expect(threadMessage(page, request)).toBeVisible({ timeout: DELIVERY_WAIT_MS });
  await sendQuote(page, request, {
    scope, give: 'One lesson, one hour', currency: 'INR', amount: '100', payee,
  });
}

test('Roym contact story: a third person, on a third node', async () => {
  test.setTimeout(300_000);
  await bootThirdNode();
  // Always run: the node did not exist when a presenter ran the other scripts.
  execFileSync('bash', [path.join(__dirname, CAROL_SCRIPT)], { stdio: 'inherit' });
});

test('Roym contact story: Alice asks Bob what Bob knows about Carol', async ({ browser, page }, testInfo) => {
  test.setTimeout(600_000);
  const env = readDemoEnv();
  const need = (key: string, script = SCRIPT) => requireEnv(env, key, script);
  const person = (name: string, script = SCRIPT) => ({
    hub: need(`${name}_HUB_URL`, script),
    key: need(`${name}_KEY`, script),
    did: need(`${name}_DID`, script),
    addr: need(`${name}_ADDR`, script),
  });
  const alice = person('ALICE');
  const bob = person('BOB');
  const carol = { ...person('CAROL', CAROL_SCRIPT), shopAddr: need('CAROL_SHOP_ADDR', CAROL_SCRIPT) };

  const runTag = Date.now().toString(36);
  const bobRequest = `A lesson for Bob (${runTag})`;
  const bobScope = `Bengali lesson for Bob (${runTag})`;
  const bobWords = `Carol came on time and teaches well (${runTag})`;
  const aliceRequest = `A lesson for Alice (${runTag})`;
  const aliceScope = `Bengali lesson for Alice (${runTag})`;

  const bobSession = await newSession(browser, testInfo);
  const carolSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();
  const carolPage = await carolSession.newPage();
  const signIn = async (who: Page, hub: string, key: string) => {
    await who.goto(hub);
    await who.waitForLoadState('networkidle');
    await loginWithDelegatedKey(who, key);
  };

  try {
    await step(carolPage, "Carol's screen: sign in on her own node", async () => {
      await signIn(carolPage, carol.hub, carol.key);
      await saveProfile(carolPage, 'Carol', carol.addr, carol.shopAddr);
    });

    await step(bobPage, "Bob's screen: Alice and Carol are his contacts", async () => {
      await signIn(bobPage, bob.hub, bob.key);
      await addNamedContact(bobPage, 'Alice', alice.did, alice.addr);
      await addNamedContact(bobPage, 'Carol', carol.did, carol.addr);
    });

    await step(bobPage, "Bob's screen: ask Carol for a lesson", async () => {
      await askForLesson(bobPage, carol.addr, bobRequest);
    });

    await step(carolPage, "Carol's screen: send Bob a quote", async () => {
      await quoteLesson(carolPage, bob.addr, bobRequest, bobScope, carol.did);
    });

    await step(bobPage, "Bob's screen: accept, and keep an opinion about the deal", async () => {
      await bobPage.bringToFront();
      const quote = threadMessage(bobPage, bobScope);
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await quote.locator('.accept-quote-button').click();
      const conversation = await conversationWith(bobPage, carol.addr);
      let quoteRecordId = '';
      await expect
        .poll(
          async () => {
            quoteRecordId = (await fetchAgreement(bobPage, conversation, runTag))?.quote_record_id ?? '';
            return quoteRecordId;
          },
          { timeout: DELIVERY_WAIT_MS },
        )
        .not.toBe('');
      const panel = await openAgreementPanel(bobPage, quoteRecordId, DELIVERY_WAIT_MS);
      await panel.locator('.opinion-open').click();
      await panel.locator('.opinion-write').click();
      const form = panel.locator('.opinion-write-form');
      await form.locator('.opinion-rating input[value="2"]').check();
      await form.locator('.opinion-text').fill(bobWords);
      await form.locator('.outcome-send').click();
      await expect(form).toHaveCount(0, { timeout: 30_000 });
    });

    await step(page, "Alice's screen: Carol is new to her, and Bob is a contact", async () => {
      await signIn(page, alice.hub, alice.key);
      await addNamedContact(page, 'Bob', bob.did, bob.addr);
      await askForLesson(page, carol.addr, aliceRequest);
    });

    await step(carolPage, "Carol's screen: send Alice a quote", async () => {
      await quoteLesson(carolPage, alice.addr, aliceRequest, aliceScope, carol.did);
    });

    const quote = threadMessage(page, aliceScope);
    await step(page, "Alice's screen: before she accepts, she asks Bob about Carol", async () => {
      await page.bringToFront();
      await expect(quote).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await quote.locator('.ask-open').click();
      await quote.locator('.ask-contact', { hasText: 'Bob' }).locator('input').check();
      await quote.locator('.ask-send').click();
      await expect(quote.locator('.ask-contact', { hasText: 'Bob' })).toContainText(
        hubMessage('en', 'contact-ask-waiting'),
        { timeout: DELIVERY_WAIT_MS },
      );
    });

    await step(bobPage, "Bob's screen: he chooses what to show Alice", async () => {
      await bobPage.bringToFront();
      await openMessages(bobPage);
      const entry = bobPage.locator('.contact-notice-entry', { hasText: 'Alice' });
      await expect(entry).toContainText('Carol', { timeout: DELIVERY_WAIT_MS });
      await entry.locator('.contact-choose').click();
      const deal = entry.locator('.contact-deal').first();
      await deal.locator('.contact-item-deal input').check();
      await deal.locator('.contact-item-opinion input').check();
      await entry.locator('.contact-send').click();
      // Both cards are gone, so the question no longer waits.
      await expect(entry).toHaveCount(0, { timeout: DELIVERY_WAIT_MS });
    });

    await step(page, "Alice's screen: what Bob showed is under Carol's quote", async () => {
      await page.bringToFront();
      const answers = quote.locator('.contact-answer-group', { hasText: 'Bob' });
      await expect(answers.locator('.contact-answer-card')).toHaveCount(2, {
        timeout: DELIVERY_WAIT_MS,
      });
      await expect(answers).toContainText(bobWords);
    });
  } finally {
    await carolSession.close();
    await bobSession.close();
  }
});
