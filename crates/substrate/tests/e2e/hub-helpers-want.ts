import { expect, type Locator, type Page } from '@playwright/test';
import {
  exchangeAddedStatus, hubMessage, openConversation, openMessages, pickCategory, rpcCall,
} from './hub-helpers';

export async function openWantTab(page: Page, lang = 'en') {
  await page.getByRole('button', { name: hubMessage(lang, 'tab-wants'), exact: true }).click();
  await expect(page.locator('.wants-screen')).toBeVisible({ timeout: 15_000 });
}

export async function writeWant(
  page: Page,
  title: string,
  summary: string,
  description: string,
  category: string,
  lang = 'en',
): Promise<string> {
  await openWantTab(page, lang);
  await page.locator('.want-new-button').click();
  await page.locator('.want-title-input').fill(title);
  await page.locator('.want-summary-input').fill(summary);
  await page.locator('.want-description-input').fill(description);
  await pickCategory(page.locator('.want-categories'), category, lang);
  await page.locator('.want-area-label').fill('Near the market');
  await page.locator('.want-editor-submit').click();
  const row = page.locator('.want-row', { hasText: title });
  await expect(row).toHaveCount(1, { timeout: 15_000 });
  const listed = await rpcCall(page, 'intent.list', { kind: 'want' });
  const item = (listed.result?.intents as Array<{ intent_id: string; title: string }> | undefined)
    ?.find((entry) => entry.title === title);
  expect(item?.intent_id, 'the saved want is listed').toBeTruthy();
  return item!.intent_id;
}

export async function publishWant(page: Page, title: string, exchangeDid: string) {
  const listed = await rpcCall(page, 'exchange.sources', {});
  const sources = (listed.result?.sources ?? []) as Array<{ did: string }>;
  if (!sources.some((source) => source.did === exchangeDid)) {
    await rpcCall(page, 'exchange.add-source', { did: exchangeDid, label: 'Exchange' });
  }
  const row = page.locator('.want-row', { hasText: title }).first();
  await row.locator('.want-publish-button').click();
  const box = row.locator(`.want-publish-source[value="${exchangeDid}"]`);
  await expect(box).toBeVisible({ timeout: 15_000 });
  await box.check();
  await row.locator('.want-publish-submit').click();
  await expect(row.locator(`.want-published-row[data-address="${exchangeDid}"]`)).toHaveCount(1, {
    timeout: 15_000,
  });
}

export async function searchWantHit(
  page: Page,
  exchangeDid: string,
  wantId: string,
  title: string,
  lang = 'en',
): Promise<Locator> {
  await openWantTab(page, lang).catch(() => {});
  await page.getByRole('button', { name: hubMessage(lang, 'tab-exchanges'), exact: true }).click();
  await expect(page.locator('.exchanges-search')).toBeVisible({ timeout: 15_000 });
  const addInput = page.locator('.add-source-did');
  if ((await page.locator('.exchanges-source-row', { hasText: exchangeDid }).count()) === 0) {
    await addInput.fill(exchangeDid);
    await page.getByRole('button', { name: hubMessage(lang, 'exchanges-add-button') }).click();
    await expect(page.locator('.add-source-status')).toHaveText(exchangeAddedStatus(lang), {
      timeout: 15_000,
    });
  }
  await page.locator('.exchange-kind-option[data-kind="want"]').click();
  const search = page.getByRole('button', { name: hubMessage(lang, 'exchanges-search-button'), exact: true });
  await search.click();
  const hit = page.locator(`.want-hit[data-intent-id="${wantId}"]`);
  await expect(hit).toHaveCount(1, { timeout: 20_000 });
  await expect(hit).toContainText(title);
  return hit;
}

export async function sendBidFromHit(
  page: Page,
  hit: Locator,
  scope: string,
  amount: string,
  payee: string,
) {
  await hit.locator('.want-hit-bid').click();
  const form = page.locator('.quote-form');
  await expect(form).toBeVisible({ timeout: 15_000 });
  await expect(form.locator('.quote-bid-on')).toContainText('Bid on:');
  await form.locator('.quote-scope-input').fill(scope);
  await form.locator('.quote-currency-input').fill('EUR');
  await form.locator('.quote-amount-input').fill(amount);
  await form.locator('.quote-payee-input').fill(payee);
  await form.locator('.quote-where-select').first().selectOption('at-giver');
  await form.locator('.submit-quote-button').click();
  await expect(form).toHaveCount(0, { timeout: 15_000 });
}

export async function openWantBids(page: Page, title: string, lang = 'en'): Promise<Locator> {
  await openWantTab(page, lang);
  const row = page.locator('.want-row', { hasText: title }).first();
  await row.locator('.want-bids-button').click();
  const list = page.locator('.want-bids');
  await expect(list).toBeVisible({ timeout: 15_000 });
  return list;
}

export async function closeWant(page: Page, title: string, lang = 'en') {
  await openWantTab(page, lang);
  page.once('dialog', (dialog) => void dialog.accept());
  const row = page.locator('.want-row', { hasText: title }).first();
  await row.locator('.want-close-button').click();
  await expect(page.locator('.want-close-out')).not.toBeEmpty({ timeout: 15_000 });
}

export async function reviseBidInChat(
  page: Page,
  peerAddr: string,
  oldScope: string,
  newAmount: string,
) {
  await openMessages(page);
  await openConversation(page, peerAddr);
  const message = page.locator('.thread-messages .message', {
    has: page.locator('.card-quote', { hasText: oldScope }),
  }).last();
  await expect(message).toBeVisible({ timeout: 20_000 });
  await message.locator('.quote-new-version-button').click();
  const form = message.locator('.quote-form');
  await expect(form).toBeVisible({ timeout: 15_000 });
  await form.locator('.quote-amount-input').fill(newAmount);
  await form.locator('.submit-quote-button').click();
  await expect(form).toHaveCount(0, { timeout: 15_000 });
}
