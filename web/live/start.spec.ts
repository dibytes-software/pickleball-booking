import { expect, test } from '@playwright/test'
import { forget, outbox, setClock, setPageClock, signals } from './program'

test('the program serves its pages, its clock can be set, and no email leaves the runner', async ({ page }) => {
  await forget()
  await setClock('2027-03-03 19:00')
  await setPageClock(page, '2027-03-03 19:00')
  await page.goto('/')
  await expect(page.locator('#root')).not.toBeEmpty()
  expect(await outbox()).toEqual([])
  expect(await signals()).toEqual([])
})
