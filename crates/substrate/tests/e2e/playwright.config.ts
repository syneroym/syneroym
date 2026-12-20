import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  testMatch: [
    '**/webrtc.spec.ts',
    '**/wasm-app.spec.ts',
    '**/keepalive-session.spec.ts',
    '**/roym-hub.spec.ts',
    '**/roym-hub-remote.spec.ts',
    '**/roym-trust.spec.ts',
    '**/roym-groups.spec.ts',
    '**/roym-deal.spec.ts',
    '**/roym-want.spec.ts',
  ],
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  workers: 1, // Running sequentially to avoid port conflicts with the substrate daemon
  globalTimeout: 600_000,
  timeout: 60_000,
  reporter: [['list'], ['html', { open: 'never' }]],
  globalSetup: require.resolve('./global-setup.ts'),
  globalTeardown: require.resolve('./global-teardown.ts'),
  use: {
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
  },

  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        launchOptions: {
          args: [
            '--allow-loopback-in-peer-connection',
            '--disable-features=WebRtcHideLocalIpsWithMdns',
          ],
        },
      },
    },
  ],
});
