import { test, type Page } from '@playwright/test'
import { speedTests } from '../tests/speed'
import { bookAddress, hold } from './players'
import { momentIn, setClock, setPageClock } from './program'

// 9 June 2027, a Wednesday, belongs to this file.
const EVENING = '2027-06-09 17:15'

test.beforeEach(() => setClock(EVENING))

/** Somebody holds any free court at 7 PM and lands on the private page. */
async function held(page: Page) {
  await setPageClock(page, EVENING)
  await page.goto(bookAddress('2027-06-09 19:00'))
  await hold(page)
  return page.url()
}

speedTests({ evening: momentIn(EVENING), book: bookAddress('2027-06-09 20:00'), booking: held })
