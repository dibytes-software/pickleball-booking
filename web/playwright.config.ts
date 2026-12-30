import { defineConfig, devices } from '@playwright/test'

const port = 4173

export default defineConfig({
  testDir: 'tests',
  forbidOnly: !!process.env.CI,
  fullyParallel: true,
  workers: process.env.CI ? 4 : undefined,
  reporter: process.env.CI ? [['line'], ['github'], ['junit', { outputFile: '../results/screens.xml' }]] : 'list',
  timeout: 20_000,
  expect: { timeout: 5000 },
  use: {
    ...devices['Desktop Chrome'],
    viewport: { width: 360, height: 740 },
    baseURL: `http://localhost:${port}`,
    timezoneId: 'America/New_York', // a phone set to another time zone must not change anything
    locale: 'en-US',
    permissions: ['clipboard-read', 'clipboard-write'],
    serviceWorkers: 'block', // the tests answer for the network; the ones about a reload without it let the worker in
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'pages', testIgnore: /speed\.spec/ },
    // measured alone, after everything else
    { name: 'speed', testMatch: /speed\.spec/, dependencies: ['pages'], workers: 1, fullyParallel: false },
  ],
  webServer: { command: `node tests/serve.ts ${port}`, port, reuseExistingServer: !process.env.CI },
})
