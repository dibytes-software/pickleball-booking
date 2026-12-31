import type { Page } from '@playwright/test'
import { buysOnline } from './desk'
import { expect, test } from './players'
import { moveClock, momentIn, newSystem, refusalOf, restart, signals, sql, sqlAsApp } from './program'
import { asOwner, atDesk } from './staff'

// Monday 19 to Wednesday 21 July 2027, on a new system with the test venue.

/** What the nightly check told the watcher so far: true when everything was right. */
const checks = async () => (await signals()).filter(({ name }) => name === 'nightly-check').map(({ ok }) => ok)

/** Night falls, and the program does what it does after 4 AM. It looks once a minute and when it starts, so it starts. */
async function night(day: string) {
  const before = (await checks()).length
  await moveClock(momentIn(`${day} 04:05`))
  await restart()
  await expect.poll(async () => (await checks()).length, { message: `the nightly check of ${day}`, timeout: 30_000 }).toBeGreaterThan(before)
  return { right: (await checks()).at(-1), log: sql(`select result -> 'activity_log' ->> 'wrong' from job_run where name = 'nightly_check' and period = '${day}'`) }
}

const entries = (page: Page) => page.locator('.log li')
const log = () => sql('select count(*), md5(string_agg(l::text, chr(10) order by l.id)) from activity_log l')

test("[FR-55] neither the owner's session nor the app's own database login can change or delete an entry of the log; an entry changed behind the app's back is reported by the nightly check", async ({ visit }) => {
  await newSystem('2027-07-19 17:00')
  const ben = await atDesk(visit)
  const { code } = await buysOnline(visit, ben, 'Ana Reyes', '2027-07-19 19:00', { court: 2 })
  const { page } = await asOwner(visit, '/staff/log')
  const approval = entries(page).filter({ hasText: 'Payment approved' })
  await expect(approval).toContainText('Mon 19 July 2027, 5:')
  for (const part of ['Ben', '₱400.00', code]) await expect(approval).toContainText(part)
  const before = log()
  const id = sql("select id from activity_log where action = 'payment.approved'")

  // The page has no button for it, and the server knows no such request.
  await expect(page.getByRole('main').getByRole('button')).toHaveText(['Filter', 'Print this page'])
  const refused = await page.evaluate(
    async (number) => {
      const answers = []
      for (const path of ['/api/staff/log', `/api/staff/log/${number}`]) {
        for (const method of ['PUT', 'PATCH', 'POST', 'DELETE']) {
          const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID() }
          const answer = await fetch(path, { method, headers, body: '{"who":"Mia"}' })
          answers.push((await answer.json()).message)
        }
      }
      return answers
    },
    id,
  )
  expect(refused).toEqual(Array(8).fill('Not found'))

  // The app's own login reads the log and writes new entries. That is all.
  expect(sqlAsApp(`select who from activity_log where id = ${id}`)).toBe('Ben')
  for (const change of [
    `update activity_log set who = 'Mia' where id = ${id}`,
    `delete from activity_log where id = ${id}`,
    `begin; set local booking.purge = 'on'; delete from activity_log where id = ${id}`,
    'truncate activity_log',
  ]) {
    expect(refusalOf(change), change).toContain('permission denied for table activity_log')
  }
  expect(refusalOf('alter table activity_log disable trigger all')).toContain('must be owner of table activity_log')
  expect(log()).toBe(before)

  // Somebody with the password of the whole database server switches the lock off and writes another name into the entry.
  expect(await night('2027-07-20')).toEqual({ right: true, log: '0' })
  sql(`begin; alter table activity_log disable trigger activity_log_stays; update activity_log set who = 'Mia' where id = ${id};
    alter table activity_log enable trigger activity_log_stays; commit`)
  expect(log()).not.toBe(before)
  expect(await night('2027-07-21')).toEqual({ right: false, log: '1' })
})
