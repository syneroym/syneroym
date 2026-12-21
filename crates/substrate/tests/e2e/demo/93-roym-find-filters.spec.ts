import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  hubMessage, loginWithDelegatedKey, pickCategory, rpcCall,
} from '../hub-helpers';
import { newSession, requireEnv, step } from './steps';

const SCRIPT = '20-roym-setup.sh';

test.describe.configure({ mode: 'serial' });

test('Roym find-filters story: a want finds fitting offerings and For you orders a search', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const category = 'clothing';
  const alice = {
    hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY'), did: need('ALICE_DID'), addr: need('ALICE_ADDR'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'), key: need('BOB_KEY'), addr: need('BOB_ADDR'),
    exchangeDid: need('BOB_EXCHANGE_DID'), shopAddr: need('BOB_SHOP_ADDR'),
  };
  const runTag = Date.now().toString(36);
  let remoteId = '';
  let unpricedId = '';
  let goodsId = '';

  const bobSession = await newSession(browser, testInfo);
  const bobPage = await bobSession.newPage();

  async function publishOffering(params: Record<string, unknown>): Promise<string> {
    const saved = await rpcCall(bobPage, 'intent.set', params);
    const intentId = saved.result?.intent_id as string | undefined;
    expect(intentId, `intent.set: ${JSON.stringify(saved)}`).toBeTruthy();
    const got = await rpcCall(bobPage, 'intent.get', { intent_id: intentId });
    const envelope = got.result?.envelope as string | undefined;
    expect(envelope, `intent.get: ${JSON.stringify(got)}`).toBeTruthy();
    const published = await rpcCall(bobPage, 'exchange.publish', { envelope });
    expect(published.result?.intent_id, `exchange.publish: ${JSON.stringify(published)}`).toBe(intentId);
    return intentId!;
  }

  try {
    await step(bobPage, "Bob's screen: set up his exchange and publish three offerings", async () => {
      await bobPage.goto(bob.hub);
      await bobPage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(bobPage, bob.key);
      const membership = await rpcCall(bobPage, 'membership.set-settings', {
        name: 'Find Filters SynOrg',
        rules: 'Be honest.',
        area: [],
        categories: [category],
        support_contact: 'help@example.org',
        dispute_path: 'Write first.',
      });
      expect(membership.error, `membership.set-settings: ${JSON.stringify(membership)}`).toBeUndefined();
      const info = await rpcCall(bobPage, 'membership.info', {});
      const authority = info.result as {
        address: string; issuer_did: string; name: string;
      };
      const settings = await rpcCall(bobPage, 'exchange.set-settings', {
        name: 'Find Filters SynOrg',
        rules: 'Be honest.',
        area: [],
        categories: [category],
        support_contact: 'help@example.org',
        dispute_path: 'Write first.',
        retention_secs: 2_592_000,
        publication_limits: { window_secs: 86400, max_per_window: 1000 },
        policy: {
          mode: 'open',
          authorities: [{ address: authority.address, issuer_did: authority.issuer_did, label: authority.name }],
        },
        status_cache_secs: 900,
      });
      expect(settings.error, `exchange.set-settings: ${JSON.stringify(settings)}`).toBeUndefined();
      const limits = await rpcCall(bobPage, 'intent.set-limits', { window_secs: 86400, max_per_window: 1000 });
      expect(limits.error, `intent.set-limits: ${JSON.stringify(limits)}`).toBeUndefined();
      const base = {
        lang: 'en',
        title: 'Garden bench',
        summary: 'A garden offering.',
        categories: [category],
        conversation_address: bob.addr,
        shop_address: bob.shopAddr,
        attributes: [{ code: 'size', value: 'm' }],
      };
      const named = {
        where: 'at-giver',
        service_area: [{ kind: 'named', label: 'Near the market' }],
        address_disclosure: 'on-agreement',
      };
      const eur = {
        currency: 'EUR', model: 'fixed', amount_minor: 3_000, tax_included: true,
      };
      remoteId = await publishOffering({
        ...base,
        slug: `garden-furniture-${runTag}`,
        title: 'Garden furniture delivery',
        summary: 'Garden table and garden chairs for your garden.',
        location: { where: 'remote', address_disclosure: 'on-agreement' },
        price: eur,
        accepts: [],
      });
      unpricedId = await publishOffering({
        ...base,
        slug: `garden-light-${runTag}`,
        title: 'Garden light installation',
        summary: 'Solar garden lamp fitted at home.',
        location: named,
        accepts: [{ kind: 'eep' }],
      });
      goodsId = await publishOffering({
        ...base,
        slug: `garden-plumbing-${runTag}`,
        title: 'Garden plumbing service',
        summary: 'Garden pipe repair for goods only.',
        location: named,
        price: eur,
        accepts: [{ kind: 'goods-or-service', categories: ['clothing'] }],
      });
    });

    await step(page, "Alice's screen: write a size M kurta want with a budget and money plus EEPs", async () => {
      await page.goto(alice.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, alice.key);
      const sources = await rpcCall(page, 'exchange.sources', {});
      for (const source of (sources.result?.sources ?? []) as Array<{ did: string }>) {
        if (source.did !== bob.exchangeDid) {
          await rpcCall(page, 'exchange.remove-source', { did: source.did });
        }
      }
      const current = await rpcCall(page, 'exchange.sources', {});
      const hasBob = ((current.result?.sources ?? []) as Array<{ did: string }>)
        .some((source) => source.did === bob.exchangeDid);
      if (!hasBob) {
        await rpcCall(page, 'exchange.add-source', { did: bob.exchangeDid, label: 'Bob Exchange' });
      }

      await page.getByRole('button', { name: hubMessage('en', 'tab-wants'), exact: true }).click();
      await page.locator('.want-new-button').click();
      await page.locator('.want-title-input').fill(`Size M kurta (${runTag})`);
      await page.locator('.want-summary-input').fill('Need a garden kurta');
      await page.locator('.want-description-input').fill('A size M kurta for garden work');
      await pickCategory(page.locator('.want-categories'), category, 'en');
      await page.locator('.listing-attribute-size').selectOption('m');
      await page.locator('.want-area-label').fill('Near the market');
      await page.locator('.want-gives-currency').check();
      await page.locator('.want-gives-eep').check();
      await page.locator('.want-budget-enabled').check();
      await page.locator('.want-budget-currency').fill('EUR');
      await page.locator('.want-budget-max').fill('50');
      await page.locator('.want-editor-submit').click();
      await expect(page.locator('.want-row', { hasText: `Size M kurta (${runTag})` }))
        .toHaveCount(1, { timeout: 20_000 });
    });

    await step(page, "Alice's screen: Find offerings shows the notice and the two fitting offerings only", async () => {
      const row = page.locator('.want-row', { hasText: `Size M kurta (${runTag})` }).first();
      const notice = row.locator('.find-offerings-notice');
      await expect(notice).toBeVisible({ timeout: 10_000 });
      await expect(notice).toContainText(
        "This sends the want's category, area, budget and what you give to every exchange you use.",
      );
      await row.locator('.want-find-button').click();
      await expect(notice).toBeVisible();
      const results = row.locator('.find-offerings-results');
      const remote = results.locator(`.search-hit[data-listing-id="${remoteId}"]`);
      await expect(remote).toHaveCount(1, { timeout: 30_000 });
      await expect(remote.locator('.hit-remote')).toHaveText('Remote');
      await expect(results.locator(`.search-hit[data-listing-id="${unpricedId}"]`)).toHaveCount(1);
      await expect(results.locator(`.search-hit[data-listing-id="${goodsId}"]`)).toHaveCount(0);
    });

    await step(page, "Alice's screen: a word search shows the For you order", async () => {
      await page.getByRole('button', { name: hubMessage('en', 'tab-exchanges'), exact: true }).click();
      await expect(page.locator('.exchanges-search')).toBeVisible({ timeout: 15_000 });
      await expect(page.locator('.exchanges-sort')).toHaveValue('for-you');
      await page.locator('.search-text-input').fill('garden');
      const found = page.waitForResponse(
        (res) => res.url().includes('/rpc') && res.request().postData()?.includes('exchange.find') === true,
      );
      await page.locator('.run-search').click();
      await found;
      const results = page.locator('.search-results .search-hit');
      await expect(results.first()).toBeVisible({ timeout: 30_000 });
      await expect(results.first()).toHaveAttribute('data-listing-id', remoteId);
    });
  } finally {
    await bobSession.close();
  }
});
