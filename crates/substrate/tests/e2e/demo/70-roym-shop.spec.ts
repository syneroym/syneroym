import { expect, test } from '@playwright/test';
import { readDemoEnv } from '../demo-nodes';
import {
  directoryAddedStatus,
  ensureOwnSynOrg,
  fillAsListedSection,
  hubMessage,
  issueOwnCredential,
  loginWithDelegatedKey,
  pickCategory,
  rpcCall,
} from '../hub-helpers';
import { DELIVERY_WAIT_MS, hubHost, requireEnv, roymctlAs, runScript, step } from './steps';
import { noisyPhotoPng } from './photo';

// Story 70, the first part: Bob puts a photo on an offering, and Alice sees
// it on her search result. The photo carries a GPS block; the browser
// redraws it before the upload, so the bytes the node stores hold none.
// Bob also sets the fabric and two sizes, so the record carries its attribute
// values and its kinds. The last part: Bob names his shop and adds a section,
// and Alice finds the offering by the shop name in Latin letters.

const SCRIPT = '20-roym-setup.sh';
const SHOP_NAME = 'बॉब के कुर्ते';

let listingId = '';
let listingTitle = '';

/** One whole image, joined from the parts the node answers. */
async function readOwnImage(page: import('@playwright/test').Page, hash: string): Promise<Buffer> {
  const parts: Buffer[] = [];
  let offset = 0;
  for (;;) {
    const answer = await rpcCall(page, 'intent.image-get', { hash, offset });
    const result = answer.result as { data: string; done: boolean };
    const part = Buffer.from(result.data, 'base64url');
    parts.push(part);
    offset += part.length;
    if (result.done) return Buffer.concat(parts);
  }
}

test.describe.configure({ mode: 'serial' });

test('Roym shop story: deploy Roym on both nodes, in the terminal', async () => {
  runScript(SCRIPT);
});

test('Roym shop story: Bob adds a photo and Alice sees it', async ({ browser, page }, testInfo) => {
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = {
    hub: need('ALICE_HUB_URL'),
    key: need('ALICE_KEY'),
    directoryDid: need('ALICE_DIRECTORY_DID'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'),
    key: need('BOB_KEY'),
    addr: need('BOB_ADDR'),
    shopAddr: need('BOB_SHOP_ADDR'),
    directoryDid: need('BOB_DIRECTORY_DID'),
  };
  const runTag = Date.now().toString(36);
  listingTitle = `Cotton kurta ${runTag}`;

  const aliceSession = await browser.newContext();
  const alicePage = await aliceSession.newPage();

  try {
    await step(page, "Bob's screen: write an offering with a photo", async () => {
      await page.goto(bob.hub);
      await page.waitForLoadState('networkidle');
      await loginWithDelegatedKey(page, bob.key);
      await page.getByRole('button', { name: hubMessage('en', 'tab-listings') }).click();
      await page.locator('.listing-title-input').fill(listingTitle);
      await pickCategory(page.locator('.listing-categories-input'), 'clothing', 'en');
      await page.locator('.block-price .block-enabled').check();
      await fillAsListedSection(page, {
        acceptance: 'instant',
        notLimited: true,
        cap: '5',
        quoteHours: '1',
        paymentTiming: 'after-work',
        cancellation: 'Free until 24 hours before',
        refund: 'Full refund',
        dispute: 'Write to us first',
      });
      await page.locator('.listing-attribute-fabric').selectOption('cotton');
      await page.locator('.listing-variant-add-btn').click();
      await page.locator('.listing-variant-add-btn').click();
      const kinds = page.locator('.listing-variant-row');
      await kinds.nth(0).locator('.listing-variant-label').fill('Size M');
      await kinds.nth(0).locator('.listing-variant-amount').fill('1200');
      await kinds.nth(0).locator('.listing-variant-attribute-size').selectOption('m');
      await kinds.nth(1).locator('.listing-variant-label').fill('Size L');
      await kinds.nth(1).locator('.listing-variant-amount').fill('1300');
      await kinds.nth(1).locator('.listing-variant-attribute-size').selectOption('l');
      await page.locator('.listing-address-input').fill(bob.addr);
      await page.locator('.listing-shop-address-input').fill(bob.shopAddr);
      await page
        .locator('.listing-editor .listing-image-file')
        .setInputFiles({ name: 'noisy-photo.png', mimeType: 'image/png', buffer: noisyPhotoPng() });
      await expect(page.locator('.listing-editor .listing-image-thumb')).toHaveAttribute(
        'src',
        /^data:image\/jpeg;base64,/,
        { timeout: 30_000 },
      );
      await page.locator('.listing-editor .listing-image-alt').fill('A cotton kurta on a hanger');
    });

    await step(page, "Bob's screen: save it, and see the photo in the list", async () => {
      await page.locator('.save-listing').click();
      await expect(page.locator('.listing-save-result')).toContainText('int_', { timeout: 20_000 });
      const saved = await page.locator('.listing-save-result').innerText();
      listingId = saved.match(/int_[a-z0-9]+/)?.[0] ?? '';
      expect(listingId, 'the save result shows the listing id').toBeTruthy();

      const row = page.locator('.listing-row', { hasText: listingTitle }).first();
      await expect(row.locator('img')).toHaveAttribute('src', /^data:image\/jpeg;base64,/, {
        timeout: 20_000,
      });

      // The stored bytes hold no metadata: the browser drew the photo again
      // before it uploaded it, and this fixture carries a GPS block.
      const got = await rpcCall(page, 'intent.get', { intent_id: listingId });
      const envelope = JSON.parse(
        (got.result as { envelope: string }).envelope,
      ) as {
        payload: {
          images: Array<{ hash: string }>;
          attributes: Array<{ code: string; value: unknown }>;
          variants: Array<{ variant_id: string; amount_minor: number }>;
          price: { amount_minor: number };
        };
      };
      expect(envelope.payload.attributes).toEqual([{ code: 'fabric', value: 'cotton' }]);
      expect(envelope.payload.variants.map((v) => v.variant_id)).toEqual(['size-m', 'size-l']);
      expect(envelope.payload.variants.map((v) => v.amount_minor)).toEqual([120000, 130000]);
      expect(envelope.payload.price.amount_minor).toBe(120000);
      const bytes = await readOwnImage(page, envelope.payload.images[0].hash);
      // A real photo size: the browser's JPEG is over 200,000 bytes.
      expect(bytes.length).toBeGreaterThan(200_000);
      expect(bytes.includes(Buffer.from('Exif'))).toBe(false);
      expect(bytes.includes(Buffer.from('http://ns.adobe.com/xap'))).toBe(false);

      // A publish needs Bob's own SynOrg and a membership credential for the
      // category; the Hub has a screen for the first and none for the second.
      await ensureOwnSynOrg(page, bob.directoryDid, 'clothing', 'en');
      await issueOwnCredential(page, 'clothing');
      await page.getByRole('button', { name: hubMessage('en', 'tab-listings') }).click();
      const rowAgain = page.locator('.listing-row', { hasText: listingTitle }).first();
      await rowAgain.locator('.publish-directory-did').fill(bob.directoryDid);
      await rowAgain.locator('.publish-listing').click();
      await expect(rowAgain.locator('.publish-status')).toContainText(
        hubMessage('en', 'listing-published'),
        { timeout: 20_000 },
      );
    });

    await step(page, "Bob's screen: edit the summary and keep the kinds", async () => {
      const row = page.locator('.listing-row', { hasText: listingTitle }).first();
      await row.locator('.edit-listing').click();
      await expect(page.locator('.listing-title-input')).toHaveValue(listingTitle, {
        timeout: 20_000,
      });
      await expect(page.locator('.listing-variant-id').nth(0)).toHaveValue('size-m');
      await expect(page.locator('.listing-variant-id').nth(1)).toHaveValue('size-l');
      await page.locator('.listing-summary-input').fill('Edited after the first save.');
      await page.locator('.save-listing').click();
      await expect(page.locator('.listing-save-result')).toContainText('int_', {
        timeout: 20_000,
      });
      const got = await rpcCall(page, 'intent.get', { intent_id: listingId });
      const payload = (
        JSON.parse((got.result as { envelope: string }).envelope) as {
          payload: { summary: string; variants: Array<{ variant_id: string }> };
        }
      ).payload;
      expect(payload.summary).toBe('Edited after the first save.');
      expect(payload.variants.map((variant) => variant.variant_id)).toEqual(['size-m', 'size-l']);
    });

    await step(alicePage, "Alice's screen: find it and see Bob's photo", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'tab-directory'), exact: true })
        .click();
      await alicePage.locator('.add-source-did').fill(bob.directoryDid);
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'directory-add-button') })
        .click();
      await expect(alicePage.locator('.add-source-status')).toHaveText(
        directoryAddedStatus('en'),
        { timeout: 15_000 },
      );
      const tick = alicePage.locator('.trust-offer-tick');
      const already = alicePage.locator('.trust-offer-already');
      await expect(tick.or(already)).toBeVisible({ timeout: 15_000 });
      if ((await tick.count()) > 0) {
        await tick.check();
        await expect(alicePage.locator('.trust-offer-status')).toContainText('Trusted', {
          timeout: 15_000,
        });
      }
      await pickCategory(alicePage.locator('.search-categories'), 'clothing', 'en');
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'directory-search-button'), exact: true })
        .click();

      const hit = alicePage.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
      await expect(hit.locator('img')).toHaveCount(0);
      const show = hit.locator('.hit-show-photo');
      await expect(show).toBeVisible();
      await show.click();
      await expect(hit.locator('.hit-photo-img')).toHaveAttribute(
        'src',
        /^data:image\/jpeg;base64,/,
        { timeout: 30_000 },
      );
    });
  } finally {
    await aliceSession.close();
  }
});

test("Roym shop story, terminal: Alice browses Bob's shop and directory with roymctl", async ({
  page,
}) => {
  test.skip(!listingId, 'the listing test above did not run');
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const bobShop = need('BOB_SHOP_ADDR');
  const bobDir = need('BOB_DIRECTORY_DID');
  const bobIssuer = need('BOB_DID');
  const aliceHost = hubHost(need('ALICE_HUB_URL'));
  const aliceGateway = `http://127.0.0.1:${need('S1_GW')}`;

  await step(page, "Alice's terminal: browse Bob's shop and directory with roymctl", async () => {
    const output = roymctlAs(env, 'S1', [
      'roym',
      'browse',
      '--shop',
      bobShop,
      '--category',
      'clothing',
      '--gateway-url',
      aliceGateway,
      '--host',
      aliceHost,
    ]);
    console.log(output);
    expect(output).toContain(listingTitle);
    expect(output).toContain('fabric: cotton (1)');

    roymctlAs(env, 'S1', [
      'roym',
      'trust',
      'add',
      bobDir,
      '--issuer',
      bobIssuer,
      '--gateway-url',
      aliceGateway,
      '--host',
      aliceHost,
    ]);
    const dirOutput = roymctlAs(env, 'S1', [
      'roym',
      'browse',
      '--directory',
      bobDir,
      '--category',
      'clothing',
      '--thumbnails',
      '--gateway-url',
      aliceGateway,
      '--host',
      aliceHost,
    ]);
    console.log(dirOutput);
    expect(dirOutput).toContain(listingTitle);
    expect(dirOutput).toContain('fabric: cotton (1)');
    expect(dirOutput).toContain('picture: directory');
    expect(dirOutput).toContain('membership: valid');
  });
});

test('Roym shop story: Bob names his shop and Alice finds it by the name', async ({ browser, page }) => {
  test.skip(!listingId, 'the listing test above did not run');
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = {
    hub: need('ALICE_HUB_URL'),
    key: need('ALICE_KEY'),
  };
  const bob = {
    hub: need('BOB_HUB_URL'),
    key: need('BOB_KEY'),
    shopAddr: need('BOB_SHOP_ADDR'),
    directoryDid: need('BOB_DIRECTORY_DID'),
  };
  const shopName = SHOP_NAME;

  await step(page, "Bob's screen: name his shop and add a section", async () => {
    await page.goto(bob.hub);
    await page.waitForLoadState('networkidle');
    await loginWithDelegatedKey(page, bob.key);
    await page.getByRole('button', { name: hubMessage('en', 'tab-listings') }).click();
    await expect(
      page.locator(`.storefront-featured-listing[value="${listingId}"]`),
    ).toBeVisible({ timeout: 20_000 });

    await page.locator('.storefront-name').fill(shopName);
    await page.locator('.storefront-about').fill('Cotton kurtas from a small stall.');
    await page.locator('.storefront-section-add').click();
    const section = page.locator('.storefront-section').last();
    await section.locator('.storefront-section-name').fill('Summer');
    await section.locator(`.storefront-section-listing[value="${listingId}"]`).check();
    await page.locator(`.storefront-featured-listing[value="${listingId}"]`).check();
    await page.locator('.storefront-save').click();
    await expect(page.locator('.storefront-save-result')).toContainText(
      hubMessage('en', 'shop-saved'),
      { timeout: 20_000 },
    );
  });

  let bobDid = '';
  await step(page, "Bob's page: the storefront names his shop", async () => {
    const got = await rpcCall(page, 'storefront.get', {});
    const envelope = (got.result as { envelope: string }).envelope;
    const stored = JSON.parse(envelope) as {
      issuer: string;
      payload: { name: string };
    };
    expect(stored.payload.name).toBe(shopName);
    bobDid = stored.issuer;
    expect(bobDid).toContain('did:key:');
  });

  await step(page, "Bob's screen: publish the offering again with its shop name", async () => {
    await page.getByRole('button', { name: hubMessage('en', 'tab-listings') }).click();
    const row = page.locator('.listing-row', { hasText: listingTitle }).first();
    await row.locator('.publish-directory-did').fill(bob.directoryDid);
    await row.locator('.publish-listing').click();
    await expect(row.locator('.publish-status')).toContainText(
      hubMessage('en', 'listing-published'),
      { timeout: 20_000 },
    );
  });

  const aliceSession = await browser.newContext();
  const alicePage = await aliceSession.newPage();
  try {
    await step(alicePage, "Alice's page: read Bob's storefront through her node", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);

      const link = `roym:${bobDid}/storefront/main`;
      const call = await rpcCall(alicePage, 'directory.shop-call', {
        shop_address: bob.shopAddr,
        method: 'shop.resolve',
        input: { link },
      });
      const answer = call.result as { envelope?: string };
      expect(answer.envelope, 'the shop answered the storefront').toBeTruthy();
      const verdict = await rpcCall(alicePage, 'storefront.verify', {
        envelope: answer.envelope,
      });
      const checked = verdict.result as {
        verified: boolean;
        issuer?: string;
        payload?: { name?: string };
      };
      expect(checked.verified).toBe(true);
      expect(checked.issuer).toBe(bobDid);
      expect(checked.payload?.name).toBe(shopName);
    });

    await step(alicePage, "Alice's screen: find the kurta by the shop name", async () => {
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'tab-directory'), exact: true })
        .click();
      await alicePage.locator('.search-text-input').fill('bob ke kurte');
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'directory-search-button'), exact: true })
        .click();
      const hit = alicePage.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
    });
  } finally {
    await aliceSession.close();
  }
});

test('Roym shop story: Alice filters by size and agrees on size M', async ({ browser }) => {
  test.skip(!listingId, 'the listing test above did not run');
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = { hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY') };

  const aliceSession = await browser.newContext();
  const alicePage = await aliceSession.newPage();
  try {
    await step(alicePage, "Alice's screen: open Bob's shop from her search hit", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'tab-directory'), exact: true })
        .click();
      await alicePage.locator('.search-text-input').fill('bob ke kurte');
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'directory-search-button'), exact: true })
        .click();
      const hit = alicePage.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
      await hit.locator('.hit-open-shop').click();
      await expect(alicePage.locator('.shop-name')).toHaveText(SHOP_NAME, {
        timeout: DELIVERY_WAIT_MS,
      });
      await expect(
        alicePage.locator('.shop-section-toggle', { hasText: 'Summer' }),
      ).toBeVisible();
    });

    await step(alicePage, "Alice's screen: filter by size M and open the kurta", async () => {
      const summer = alicePage.locator('.shop-section-toggle', { hasText: 'Summer' });
      await summer.click();
      const sizeM = alicePage.locator('.shop-facet input[data-code="size"][data-value="m"]');
      await expect(sizeM).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(
        alicePage.locator('.shop-facet label.checkbox-field', { hasText: 'Medium' }),
      ).toContainText('(1)');
      await sizeM.check();
      const card = alicePage.locator('.shop-offerings .shop-result', { hasText: listingTitle });
      await expect(card).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await card.locator('.shop-result-open').click();
      await expect(alicePage.locator('.shop-offering-title')).toContainText(listingTitle, {
        timeout: DELIVERY_WAIT_MS,
      });
      await expect(alicePage.locator('.shop-offering-price')).toContainText('1,200');
    });

    await step(alicePage, "Alice's screen: choose M, agree as listed and send", async () => {
      await alicePage.locator('.shop-offering-agree').click();
      const panel = alicePage.locator('.shop-offering-tap');
      const choices = panel.locator('input[type=radio]');
      await expect(choices).toHaveCount(2, { timeout: DELIVERY_WAIT_MS });
      await panel.locator('input[value="size-m"]').check();
      await expect(panel.locator('.as-listed-price')).toContainText('1,200');
      await panel.locator('button.as-listed-send').click();
      await expect(alicePage.locator('.messages-screen')).toBeVisible({
        timeout: DELIVERY_WAIT_MS,
      });
      const receipt = alicePage.locator('.thread-messages .card-agreement-receipt', {
        hasText: listingTitle,
      });
      await expect(receipt.first()).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await expect(receipt.first()).toContainText('Size M');
    });
  } finally {
    await aliceSession.close();
  }
});

test('Roym shop story: Alice asks about size M', async ({ browser }) => {
  test.skip(!listingId, 'the listing test above did not run');
  const env = readDemoEnv();
  const need = (key: string) => requireEnv(env, key, SCRIPT);
  const alice = { hub: need('ALICE_HUB_URL'), key: need('ALICE_KEY') };

  const aliceSession = await browser.newContext();
  const alicePage = await aliceSession.newPage();
  try {
    await step(alicePage, "Alice's screen: Ask on the filtered card names the size", async () => {
      await alicePage.goto(alice.hub);
      await alicePage.waitForLoadState('networkidle');
      await loginWithDelegatedKey(alicePage, alice.key);
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'tab-directory'), exact: true })
        .click();
      await alicePage.locator('.search-text-input').fill('bob ke kurte');
      await alicePage
        .getByRole('button', { name: hubMessage('en', 'directory-search-button'), exact: true })
        .click();
      const hit = alicePage.locator(`.search-hit[data-listing-id="${listingId}"]`);
      await expect(hit).toHaveCount(1, { timeout: 20_000 });
      await hit.locator('.hit-open-shop').click();
      await expect(alicePage.locator('.shop-name')).toHaveText(SHOP_NAME, {
        timeout: DELIVERY_WAIT_MS,
      });
      await alicePage.locator('.shop-section-toggle', { hasText: 'Summer' }).click();
      const sizeM = alicePage.locator('.shop-facet input[data-code="size"][data-value="m"]');
      await expect(sizeM).toBeVisible({ timeout: DELIVERY_WAIT_MS });
      await sizeM.check();
      const card = alicePage.locator('.shop-offerings .shop-result', { hasText: listingTitle });
      await expect(card).toHaveAttribute('data-variant-ids', 'size-m', {
        timeout: DELIVERY_WAIT_MS,
      });
      await card.locator('.shop-result-ask').click();
      await expect(alicePage.locator('.messages-screen')).toBeVisible({
        timeout: DELIVERY_WAIT_MS,
      });
      const description = alicePage.locator('.request-desc-input');
      await expect
        .poll(async () => description.inputValue(), { timeout: DELIVERY_WAIT_MS })
        .toContain(listingTitle);
      const value = await description.inputValue();
      expect(value).toContain('Size M');
    });
  } finally {
    await aliceSession.close();
  }
});
