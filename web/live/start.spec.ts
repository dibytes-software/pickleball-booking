import { expect, test } from '@playwright/test'
import { forget, outbox, setClock, setPageClock, signals } from './program'

test('the program serves its pages, its clock can be set, and no email leaves the runner', async ({ page }) => {
  // before 5 AM: the list of today's bookings would leave at any moment after that
  await setClock('2027-03-03 03:00')
  await setPageClock(page, '2027-03-03 03:00')
  await forget()
  await page.goto('/')
  await expect(page.locator('#root')).not.toBeEmpty()
  expect(await outbox()).toEqual([])
  expect(await signals()).toEqual([])
})
