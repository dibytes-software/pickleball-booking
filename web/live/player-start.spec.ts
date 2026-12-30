import { expect, test } from '@playwright/test'
import { forget, outbox, setClock, setPageClock, signals } from './program'

test('the program serves its pages, its clock can be set, and no email leaves the runner', async ({ page }) => {
  // before 5 AM: the list of today's bookings would leave at any moment after that
  await setClock('2027-03-03 03:00')
  await setPageClock(page, '2027-03-03 03:00')
  // It tells the watcher that no email is stuck as soon as it runs.
  await expect.poll(async () => (await signals()).map((s) => `${s.name} ${s.ok}`)).toContain('emails true')
  await forget()
  await page.goto('/')
  await expect(page.locator('#root')).not.toBeEmpty()
  expect(await outbox()).toEqual([])
})
