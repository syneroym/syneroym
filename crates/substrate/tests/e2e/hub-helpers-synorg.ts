import { expect, type Page } from '@playwright/test';
import { hubMessage, pickCategory } from './hub-helpers';

// Hub steps for a membership authority and an exchange on different nodes.

/** Open the SynOrg screen. */
export async function openSynOrg(page: Page, lang = 'en') {
  await page.getByRole('button', { name: hubMessage(lang, 'tab-synorg'), exact: true }).click();
  await expect(page.locator('.synorg-screen')).toBeVisible({ timeout: 15_000 });
}

/**
 * Set up a membership authority and nothing else. Skips the form when the node already has an
 * authority for the category, so a second run starts from the same place.
 */
export async function setUpMembershipOnly(page: Page, name: string, category: string, lang = 'en') {
  await openSynOrg(page, lang);
  const screen = page.locator('.synorg-screen');
  const hasAuthority = (await screen.getAttribute('data-authority')) === 'true';
  const hasCategory =
    (await page.locator(`.synorg-categories .picker-chip[data-code="${category}"]`).count()) > 0;
  if (hasAuthority && hasCategory) return;
  if (!hasAuthority) {
    await page.locator('.synorg-name').fill(name);
    await page.locator('.synorg-rules').fill('Be honest. Cook with care.');
    await page.locator('.synorg-support').fill('help@example.org');
    await page.locator('.synorg-dispute').fill('Email support.');
  }
  await pickCategory(page.locator('.synorg-categories'), category, lang);
  await page.locator('.synorg-save-button').click();
  await expect(page.locator('.synorg-save-status')).toHaveText(hubMessage(lang, 'common-saved'), {
    timeout: 15_000,
  });
  await expect(page.locator('.synorg-screen')).toHaveAttribute('data-authority', 'true');
}

/** The address the Exchange part of the SynOrg screen shows for this node's exchange. */
export async function readExchangeAddress(page: Page): Promise<string> {
  const line = page.locator('.exchange-address');
  await expect(line).toBeVisible({ timeout: 15_000 });
  const address = (await line.innerText()).match(/did:key:\S+/)?.[0];
  expect(address, 'the exchange address is shown').toBeTruthy();
  return address!;
}

/** Add an exchange to the authority's reader list. */
export async function addReader(page: Page, address: string, label = '') {
  await expect(page.locator('.synorg-readers')).toBeVisible({ timeout: 15_000 });
  await page.locator('.reader-address').fill(address);
  if (label) await page.locator('.reader-label').fill(label);
  await page.locator('.add-reader').click();
  await expect(page.locator('.reader-row .reader-did', { hasText: address })).toHaveCount(1, {
    timeout: 15_000,
  });
}

/**
 * List an authority on another node in this node's exchange policy: probe its address, check
 * the name and the full DID the Hub shows, then confirm. Returns the DID the Hub showed.
 */
export async function addAuthority(page: Page, address: string): Promise<string> {
  await page.locator('.authority-address').fill(address);
  await page.locator('.check-authority').click();
  const did = page.locator('.authority-found-did');
  await expect(did).toBeVisible({ timeout: 15_000 });
  const issuer = (await did.innerText()).trim();
  await page.locator('.confirm-authority').click();
  await expect(page.locator(`.exchange-authority-row[data-issuer="${issuer}"]`)).toHaveCount(1, {
    timeout: 15_000,
  });
  return issuer;
}

/**
 * Wait for the exchange to read an authority's feed: the row shows a last-read time. The
 * exchange reads feeds in a drive that runs every 60 s and that adding the authority does not
 * wake, so this waits up to 70 s. The screen does not refresh itself, so it is opened again
 * between looks.
 */
export async function waitForLastRead(page: Page, issuer: string, lang = 'en') {
  const row = page.locator(`.exchange-authority-row[data-issuer="${issuer}"]`);
  const deadline = Date.now() + 70_000;
  for (;;) {
    if ((await row.locator('.authority-last-read time').count()) > 0) return;
    expect(Date.now(), 'the exchange read the authority within 70 s').toBeLessThan(deadline);
    await page.waitForTimeout(5_000);
    await openSynOrg(page, lang);
  }
}
