import { execFileSync } from 'child_process';
import * as path from 'path';
import { test, type Browser, type BrowserContext, type Page, type TestInfo } from '@playwright/test';

// Helpers shared by the demo story specs.

const PACE_MS = Number(process.env.DEMO_PACE_MS ?? 600);
const present = process.env.DEMO_MODE === 'present';

/**
 * Run a shell story script. Skipped with DEMO_ATTACH=1: the presenter has
 * already run the scripts by hand, and running one twice would fail or deploy
 * twice.
 */
export function runScript(name: string): void {
  if (process.env.DEMO_ATTACH === '1') {
    console.log(`DEMO_ATTACH=1: not running ${name}.`);
    return;
  }
  execFileSync('bash', [path.join(__dirname, name)], { stdio: 'inherit' });
}

/** A value a script wrote to the env file. Stops with the script's name when it is missing. */
export function requireEnv(env: Record<string, string>, key: string, script: string): string {
  const value = env[key];
  if (!value) throw new Error(`${key} is not in the demo env file. Run ${script} first.`);
  return value;
}

const lastCaption = new WeakMap<Page, string>();

async function paintCaption(page: Page, text: string) {
  await page.evaluate((caption) => {
    let bar = document.getElementById('demo-caption');
    if (!bar) {
      bar = document.createElement('div');
      bar.id = 'demo-caption';
      // Set through the CSSOM: a page with a strict style CSP rejects a style attribute.
      bar.style.cssText =
        'position:fixed;left:0;right:0;bottom:0;z-index:2147483647;padding:10px 16px;' +
        'background:#1d2433;color:#fff;font:600 18px system-ui,sans-serif;text-align:center;' +
        'pointer-events:none';
      document.documentElement.appendChild(bar);
    }
    bar.textContent = caption;
  }, text);
}

/**
 * Show a caption in the page and print it. A new page load wipes the bar, so
 * it is painted again after every navigation.
 */
export async function caption(page: Page, text: string): Promise<void> {
  console.log(`\n== ${text} ==`);
  if (!lastCaption.has(page)) {
    // A screen that stays wrong often follows a warning, and nothing else records it.
    page.on('console', (message) => {
      if (message.type() === 'warning' || message.type() === 'error') {
        console.log(`BROWSER ${message.type()}: ${message.text()}`);
      }
    });
    page.on('domcontentloaded', () => {
      const current = lastCaption.get(page);
      if (current) paintCaption(page, current).catch(() => undefined);
    });
  }
  lastCaption.set(page, text);
  await paintCaption(page, text);
  if (present) await page.waitForTimeout(PACE_MS);
}

/**
 * Run `roymctl` against one demo node as its owner, and answer its output.
 * `args` names the whole command, including any gateway flag the command
 * needs. The owner session was made by the setup story.
 */
export function roymctlAs(
  env: Record<string, string>,
  node: 'S1' | 'S2',
  args: string[],
): string {
  const dir = env[`${node}_DIR`];
  const did = env[`${node}_DID`];
  return execFileSync(
    path.join(env.BIN, 'roymctl'),
    ['--dir', dir, '--api-url', env.REGISTRY, '--substrate', did, '--as', 'owner', ...args],
    { encoding: 'utf8' },
  );
}

/** The host name of a Hub URL, without its scheme or port. */
export function hubHost(hubUrl: string): string {
  return new URL(hubUrl).hostname;
}

/** One named story step: a caption, then the work, shown as a step in the report. */
export async function step(page: Page, title: string, body: () => Promise<void>): Promise<void> {
  await test.step(title, async () => {
    await caption(page, title);
    await body();
  });
}

/**
 * A second, separate browser session. Playwright records video only for the
 * built-in `page`, so a context made here has to ask for it.
 */
export function newSession(browser: Browser, testInfo: TestInfo): Promise<BrowserContext> {
  const recordVideo = process.env.DEMO_VIDEO === '1' ? { dir: testInfo.outputDir } : undefined;
  return browser.newContext({ recordVideo });
}

/**
 * How long a story waits for a message to cross from one node to the other. Obligation and
 * exchange drives wake every 60 seconds, so a queued item can wait a full interval; leave room
 * for one wake plus delivery and a slow machine.
 */
export const DELIVERY_WAIT_MS = 120_000;
