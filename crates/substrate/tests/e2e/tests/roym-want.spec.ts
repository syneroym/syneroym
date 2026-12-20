import { expect, test } from '../fixtures';
import { loginWithDelegatedKey, pickCategory } from '../hub-helpers';
import { readE2EPorts } from '../ports';

let HUB_URL: string;

test.describe('Roym wants and bids', () => {
  test.beforeAll(() => {
    const ports = readE2EPorts();
    HUB_URL = process.env.ROYM_HUB_URL || `http://127.0.0.1:${ports.gatewayPort}`;
  });

  test('1. the want editor refuses a too-small circle with the IN-5 message', async ({ page }) => {
    await page.route('**/rpc', async (route) => {
      const body = route.request().postDataJSON() as { method: string; id: number };
      if (body.method === 'intent.list') {
        await route.fulfill({
          contentType: 'application/json',
          body: JSON.stringify({ jsonrpc: '2.0', id: body.id, result: { intents: [] } }),
        });
        return;
      }
      await route.fallback();
    });
    await page.goto(HUB_URL);
    await page.waitForLoadState('networkidle');
    await loginWithDelegatedKey(page);
    await page.getByRole('button', { name: 'Wants', exact: true }).click();
    await expect(page.locator('.wants-screen')).toBeVisible({ timeout: 15_000 });
    await page.locator('.want-new-button').click();
    await page.locator('.want-title-input').fill('Rice');
    await page.locator('.want-summary-input').fill('Need rice');
    await page.locator('.want-description-input').fill('Any local rice');
    await pickCategory(page.locator('.want-categories'), 'groceries', 'en');
    await page.locator('.want-area-kind').selectOption('circle');
    await page.locator('.want-area-lat').fill('52.00');
    await page.locator('.want-area-lon').fill('13.00');
    await page.locator('.want-area-radius').fill('500');
    await page.locator('.want-editor-submit').click();
    await expect(page.locator('.want-editor-error')).toContainText('at least 1 km', { timeout: 10_000 });
  });

  test('2. a want hit opens a bid form naming the source exchange and sends a bid', async ({ page }) => {
    let quoteParams: Record<string, unknown> | undefined;
    const wantHit = {
      intent_id: 'int_want_spec',
      record_id: 'rec_want_spec',
      issuer: 'did:key:zWanter',
      title: 'Rice',
      summary: 'Need rice',
      lang: 'en',
      translations: [],
      categories: ['groceries'],
      conversation_address: 'did:key:zWanterConv',
      status: 'active',
      verified: true,
      revocation_status: 'good',
      age_secs: 5,
      kind: 'want',
      want: {
        description: { lang: 'en', text: 'Any local rice' },
        area: { kind: 'named', label: 'Near the market' },
        window: { earliest_secs: 1_700_000_000, latest_secs: 1_700_003_600 },
        closes_at_secs: 1_700_086_400,
        gives: [{ kind: 'currency', methods: ['cash'] }],
        budget: { currency: 'INR', max_minor: 50_000 },
      },
      sources: [{ source: 'did:key:zBobExchange', record_id: 'rec_want_spec', received_at_secs: 1 }],
      versions_differ: false,
    };
    await page.route('**/rpc', async (route) => {
      const body = route.request().postDataJSON() as { method: string; id: number; params: Record<string, unknown> };
      if (body.method === 'exchange.sources') {
        await route.fulfill({
          contentType: 'application/json',
          body: JSON.stringify({
            jsonrpc: '2.0', id: body.id,
            result: { sources: [{ did: 'did:key:zBobExchange', label: "Bob's exchange", added_at_secs: 1 }] },
          }),
        });
        return;
      }
      if (body.method === 'exchange.find') {
        await route.fulfill({
          contentType: 'application/json',
          body: JSON.stringify({
            jsonrpc: '2.0', id: body.id,
            result: {
              run_id: 'run_1', outcomes: [], hits: [wantHit], hits_truncated: false, refused: [], refused_truncated: false,
            },
          }),
        });
        return;
      }
      if (body.method === 'exchange.run-envelope') {
        await route.fulfill({
          contentType: 'application/json',
          body: JSON.stringify({ jsonrpc: '2.0', id: body.id, result: { envelope: 'want-env' } }),
        });
        return;
      }
      if (body.method === 'quote.set') {
        quoteParams = body.params;
        await route.fulfill({
          contentType: 'application/json',
          body: JSON.stringify({
            jsonrpc: '2.0', id: body.id,
            result: { quote_id: 'quo_1', record_id: 'rec_quote_1', version_count: 1, message_id: 'm1', state: 'sent' },
          }),
        });
        return;
      }
      await route.fallback();
    });
    await page.goto(HUB_URL);
    await page.waitForLoadState('networkidle');
    await loginWithDelegatedKey(page);
    await page.getByRole('button', { name: 'Exchanges', exact: true }).click();
    await expect(page.locator('.exchanges-search')).toBeVisible({ timeout: 15_000 });
    await page.locator('.exchange-kind-option[data-kind="want"]').click();
    await page.getByRole('button', { name: 'Search', exact: true }).click();
    const hit = page.locator('.want-hit[data-intent-id="int_want_spec"]');
    await expect(hit).toBeVisible({ timeout: 15_000 });
    await hit.locator('.want-hit-bid').click();
    const form = page.locator('.quote-form');
    await expect(form).toBeVisible();
    await expect(form.locator('.quote-bid-on')).toContainText("found on Bob's exchange");
    await form.locator('.quote-scope-input').fill('Rice');
    await form.locator('.quote-currency-input').fill('EUR');
    await form.locator('.quote-amount-input').fill('100');
    await form.locator('.quote-payee-input').fill('Bidder');
    await form.locator('.submit-quote-button').click();
    await expect.poll(() => quoteParams).toBeTruthy();
    expect(quoteParams!.want).toEqual({ envelope: 'want-env' });
    expect((quoteParams!.terms as Record<string, unknown>).home_exchange).toBe('did:key:zBobExchange');
    expect(quoteParams!.enquiry_record_id).toBeUndefined();
  });
});
