import { readFile } from 'node:fs/promises'
import { problem, me, venue } from './fixtures'
import { expect, refuse, test } from './harness'
import { BACKUP_CODES, carla, LINK, linkInfo, ownerInvited, PASSWORD } from './owner.fixtures'

const NEEDED = refuse(401, problem('code_needed', 'Please type the code from your authenticator app.'))
const WRONG = refuse(401, problem('wrong', 'The email or the password is not right.'))

test('[screen-sign-in] a password manager can fill the form, and the password can be shown', async ({ page, api }) => {
  api.on('GET /api/venue', venue())
  await page.goto('/staff/sign-in')
  const email = page.getByLabel('Email')
  const password = page.getByLabel('Password', { exact: true })
  await expect(email).toHaveAttribute('autocomplete', 'username')
  await expect(password).toHaveAttribute('autocomplete', 'current-password')
  await expect(password).toHaveAttribute('type', 'password')
  expect(await page.evaluate(() => Array.from(document.forms, (form) => Array.from(new FormData(form).keys())))).toEqual([['email', 'password']])
  await password.fill(PASSWORD)
  await page.getByLabel('Show the password').check()
  await expect(password).toHaveAttribute('type', 'text')
  await expect(password).toHaveValue(PASSWORD)
})

test('[screen-sign-in] a wrong entry does not say which part was wrong, and nothing typed is lost', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', () => WRONG)
  await page.goto('/staff/sign-in')
  await page.getByLabel('Email').fill('ben@example.com')
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('alert')).toHaveText('The email or the password is not right.')
  await expect(page.locator('[aria-invalid=true]')).toHaveCount(0)
  await expect(page.getByLabel('Email')).toHaveValue('ben@example.com')
  await expect(page.getByLabel('Password', { exact: true })).toBeFocused()
})

test('[screen-sign-in] the owner pastes the code into the field that appears, and goes on to the page asked for', async ({ page, api }) => {
  let signedIn = false
  api
    .on('GET /api/venue', venue())
    .on('GET /api/staff/me', () => (signedIn ? carla() : refuse(401, problem('sign_in', 'Please sign in.'))))
    .on('POST /api/staff/sign-in', (request) => {
      if (!request.postDataJSON().code) return NEEDED
      signedIn = true
      return carla()
    })
    .on('GET /api/staff/bir', {})
  await page.goto('/staff/bir')
  await expect(page).toHaveURL('/staff/sign-in')
  await page.getByLabel('Email').fill('carla@example.com')
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.keyboard.press('Enter')
  const code = page.getByLabel('Code')
  await expect(code).toBeFocused()
  await expect(code).toHaveAttribute('autocomplete', 'one-time-code')
  await page.evaluate(() => navigator.clipboard.writeText('123 456'))
  await page.keyboard.press('ControlOrMeta+V')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL('/staff/bir')
  expect(api.called('POST /api/staff/sign-in')[1].postDataJSON()).toEqual({ email: 'carla@example.com', password: PASSWORD, code: '123456' })
})

test('[screen-sign-in] a password that is 30 days old is changed before anything else', async ({ page, api }) => {
  const ben = me({ password_due: true })
  api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', ben).on('GET /api/staff/me', ben).on('POST /api/staff/password', {})
  await page.goto('/staff/sign-in')
  await page.getByLabel('Email').fill('ben@example.com')
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL('/staff/password')
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused()
  await page.getByLabel('Password until now').fill(PASSWORD)
  await page.getByLabel('New password').fill(`${PASSWORD} again`)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Your password is saved')
})

test('"I forgot my password" gives the same answer for every address', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('POST /api/staff/password/forgot', {})
  const said: string[] = []
  for (const email of ['ben@example.com', 'nobody@example.com']) {
    await page.goto('/staff/sign-in')
    await page.getByRole('link', { name: 'I forgot my password' }).click()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Get a new password')
    await page.getByLabel('Email').fill(email)
    await page.keyboard.press('Enter')
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Look in your mailbox')
    said.push((await page.locator('main').innerText()).replace(email, 'the address'))
  }
  expect(said[0]).toBe(said[1])
})

test('the link of an email leaves the address bar and goes into the header only', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('GET /api/staff/link', linkInfo()).on('POST /api/staff/link', { backup_codes: [] })
  await page.goto(`/staff/password#${LINK}`)
  await expect(page.getByText('At least 12 characters.')).toBeVisible()
  await expect(page).toHaveURL('/staff/password')
  await page.getByLabel('New password').fill(PASSWORD)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('link', { name: 'Go to sign in' })).toBeVisible()
  const sent = api.calls.filter(({ name }) => name.endsWith('/api/staff/link'))
  expect(sent.map(({ request }) => request.headers().authorization)).toEqual([`Link ${LINK}`, `Link ${LINK}`])
  expect(api.calls.every(({ request }) => !request.url().includes(LINK))).toBe(true)
  expect(await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }, history.state]))).not.toContain(LINK)
})

test('the backup codes are shown once, can be saved, and the way on opens with a clear yes', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('GET /api/staff/link', ownerInvited()).on('POST /api/staff/link', { backup_codes: BACKUP_CODES })
  await page.goto(`/staff/password#${LINK}`)
  await expect(page.getByRole('img', { name: 'QR code for your authenticator app' })).toHaveJSProperty('complete', true)
  await expect(page.getByText('MADE UPKE Y2MA')).toBeVisible()
  await page.getByLabel('New password').fill(PASSWORD)
  await page.getByLabel('Code that the app shows now').fill('123456')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Keep your backup codes')
  await expect(page.getByRole('listitem')).toHaveText(BACKUP_CODES)
  await page.getByRole('button', { name: 'Copy the backup codes' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(BACKUP_CODES.join('\n'))
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download' }).click()])
  expect(download.suggestedFilename()).toBe('backup-codes.txt')
  expect(await readFile(await download.path(), 'utf8')).toContain(BACKUP_CODES.join('\r\n'))
  const on = page.getByRole('button', { name: 'Go to sign in' })
  await expect(on).toBeDisabled()
  await page.getByLabel('Yes, I keep these codes in a safe place').check()
  await on.click()
  await expect(page).toHaveURL('/staff/sign-in')
})
