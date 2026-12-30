import { defineConfig, devices } from '@playwright/test'

// A browser against the running program. `ops/test/start-app.sh <program>` starts it first; see program.ts.
export default defineConfig({
  forbidOnly: !!process.env.CI,
  // One program, one database, one clock: the files run one after the other.
  workers: 1,
  reporter: process.env.CI ? [['line'], ['github'], ['junit', { outputFile: '../../results/live.xml' }]] : 'list',
  timeout: 60_000,
  expect: { timeout: 10_000 },
  use: {
    ...devices['Desktop Chrome'],
    viewport: { width: 360, height: 740 },
    baseURL: process.env.PUBLIC_URL ?? 'http://localhost:8080',
    timezoneId: 'America/New_York', // a phone set to another time zone must not change anything
    locale: 'en-US',
    permissions: ['clipboard-read', 'clipboard-write'],
    trace: 'retain-on-failure',
  },
})
