import { expect, test, type Page } from '@playwright/test'
import { speedTests } from '../tests/speed'
import { bookAddress, hold, someone } from './players'
import { momentIn, outbox, setClock, setPageClock } from './program'

// 9 June 2027, a Wednesday, belongs to this file.
const DAY = '2027-06-09'
const EVENING = `${DAY} 17:15`

test.beforeEach(() => setClock(EVENING))

/** Ana holds any free court at 7 PM and lands on the private page. */
async function held(page: Page) {
  const ana = someone('Ana')
  await setPageClock(page, EVENING)
  await page.goto(bookAddress(`${DAY} 19:00`))
  await hold(page, ana)
  // nothing is left on its way for the test that comes next
  await expect.poll(() => outbox(ana.email)).not.toEqual([])
  return page.url()
}

speedTests({ evening: momentIn(EVENING), book: bookAddress(`${DAY} 20:00`), booking: held })
