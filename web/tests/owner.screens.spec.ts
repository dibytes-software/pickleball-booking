import type { Page } from '@playwright/test'
import { problem, venue } from './fixtures'
import { type Api, never, noConnection, refuse } from './harness'
import { screens, type State } from './look'
import { BACKUP_CODES, carla, LINK, linkInfo, ownerInvited, PASSWORD } from './owner.fixtures'

// ---------------------------------------------------------------- signing in

const signIn = async (page: Page) => {
  await page.getByLabel('Email').fill('carla@example.com')
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.getByRole('button', { name: 'Sign in' }).click()
}
const refused = (status: number, code: string, message: string) => (api: Api) =>
  api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', () => refuse(status, problem(code, message)))

const signingIn: State[] = [
  { name: 'sign-in', path: '/staff/sign-in', prepare: (api) => api.on('GET /api/venue', venue({ test_copy: true })), says: 'Show the password' },
  {
    name: 'sign-in-empty-fields',
    path: '/staff/sign-in',
    prepare: (api) => api.on('GET /api/venue', venue()),
    open: (page) => page.getByRole('button', { name: 'Sign in' }).click(),
    says: 'Type your password.',
  },
  { name: 'sign-in-sending', path: '/staff/sign-in', prepare: (api) => api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', never), open: signIn, says: 'Signing in' },
  { name: 'sign-in-wrong', path: '/staff/sign-in', prepare: refused(401, 'wrong', 'The email or the password is not right.'), open: signIn, says: 'The email or the password is not right.' },
  { name: 'sign-in-code', path: '/staff/sign-in', prepare: refused(401, 'code_needed', 'Please type the code from your authenticator app.'), open: signIn, says: 'or one of your backup codes' },
  {
    name: 'sign-in-code-wrong',
    path: '/staff/sign-in',
    prepare: (api) =>
      api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', (request) =>
        request.postDataJSON().code
          ? refuse(401, problem('code_wrong', 'This code is not right, or it was used already. Please wait for the next one.'))
          : refuse(401, problem('code_needed', 'Please type the code from your authenticator app.')),
      ),
    open: async (page) => {
      await signIn(page)
      await page.getByLabel('Code').fill('123 456')
      await page.getByRole('button', { name: 'Sign in' }).click()
    },
    says: 'This code is not right',
  },
  {
    name: 'sign-in-locked',
    path: '/staff/sign-in',
    prepare: refused(423, 'locked', 'Five wrong tries. Signing in is locked for 15 minutes. Then try again, or set a new password by email.'),
    open: signIn,
    says: 'locked for 15 minutes',
  },
  { name: 'sign-in-no-connection', path: '/staff/sign-in', prepare: (api) => api.on('GET /api/venue', venue()).on('POST /api/staff/sign-in', noConnection), open: signIn, says: 'No connection. Check it and try again.' },
  { name: 'sign-in-forgot', path: '/staff/sign-in?forgot', prepare: (api) => api.on('GET /api/venue', venue()), says: 'Send me a link' },
  {
    name: 'sign-in-forgot-sent',
    path: '/staff/sign-in?forgot',
    prepare: (api) => api.on('GET /api/venue', venue()).on('POST /api/staff/password/forgot', {}),
    open: async (page) => {
      await page.getByLabel('Email').fill('ben@example.com')
      await page.getByRole('button', { name: 'Send me a link' }).click()
    },
    says: 'It works once, for 1 hour.',
  },
]

// ---------------------------------------------------------------- setting a password

const link = `/staff/password#${LINK}`
const withLink = (answer: object) => (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/staff/link', answer)
const choose = async (page: Page, code?: string) => {
  await page.getByLabel('New password').fill(PASSWORD)
  if (code) await page.getByLabel(/^Code/).fill(code)
  await page.getByRole('button', { name: 'Save password' }).click()
}

const password: State[] = [
  { name: 'password-invited-clerk', path: link, prepare: withLink(linkInfo()), says: 'Hello Ben.' },
  { name: 'password-loading', path: link, prepare: withLink(never), says: 'Choose a password' },
  { name: 'password-no-connection', path: link, prepare: withLink(noConnection), open: (page) => page.clock.runFor(2000), says: 'We could not load this' },
  { name: 'password-too-short', path: link, prepare: withLink(linkInfo()), open: (page) => page.getByRole('button', { name: 'Save password' }).click(), says: 'Choose a password with at least 12 characters.' },
  {
    name: 'password-too-common',
    path: link,
    prepare: (api) =>
      withLink(linkInfo())(api).on('POST /api/staff/link', () =>
        refuse(400, problem('check_fields', 'Please check the marked fields.', { fields: { password: 'Many people use this password, or it is a name. Choose another one' } })),
      ),
    open: (page) => choose(page),
    says: 'Many people use this password',
  },
  { name: 'password-saved', path: link, prepare: (api) => withLink(linkInfo())(api).on('POST /api/staff/link', { backup_codes: [] }), open: (page) => choose(page), says: 'Your password is saved' },
  {
    name: 'password-link-ended',
    path: link,
    prepare: withLink(() => refuse(404, problem('not_found', 'This link was used already or is too old. Please ask for a new one.'))),
    says: 'This link was used already',
  },
  { name: 'password-reset-owner', path: link, prepare: withLink(linkInfo({ purpose: 'reset', name: 'Carla', role: 'owner', needs_code: true })), says: 'or one of your backup codes' },
  { name: 'password-invited-owner', path: link, prepare: withLink(ownerInvited()), says: 'Connect your phone' },
  {
    name: 'password-backup-codes',
    path: link,
    prepare: (api) => withLink(ownerInvited())(api).on('POST /api/staff/link', { backup_codes: BACKUP_CODES }),
    open: (page) => choose(page, '123456'),
    says: 'Keep your backup codes',
  },
  {
    name: 'password-backup-codes-leaving',
    path: link,
    prepare: (api) => withLink(ownerInvited())(api).on('POST /api/staff/link', { backup_codes: BACKUP_CODES }),
    open: async (page) => {
      await page.goto('/staff/sign-in')
      await page.goto(link)
      await choose(page, '123456')
      await page.getByText('Keep your backup codes').waitFor()
      await page.evaluate(() => history.back())
    },
    says: 'Leave without the codes?',
  },
  {
    name: 'password-backup-codes-lost',
    path: link,
    prepare: (api) => withLink(ownerInvited())(api).on('POST /api/staff/link', { backup_codes: [] }),
    open: (page) => choose(page, '123456'),
    says: 'Your backup codes did not arrive',
  },
  { name: 'password-30-days-old', path: '/staff/password', prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', carla({ password_due: true })), says: 'Your password is 30 days old.' },
  {
    name: 'password-second-step',
    path: '/staff/password',
    prepare: (api) =>
      api
        .on('GET /api/venue', venue())
        .on('GET /api/staff/me', carla())
        .on('POST /api/staff/password', () => refuse(403, problem('code_needed', 'Please type the code from your authenticator app.'))),
    open: async (page) => {
      await page.getByLabel('Password until now').fill(PASSWORD)
      await choose(page)
    },
    says: 'This change needs your second step',
  },
  {
    name: 'password-not-signed-in',
    path: '/staff/password',
    prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', () => refuse(401, problem('sign_in', 'Please sign in.'))),
    says: 'Send me a new link',
  },
]

screens([...signingIn, ...password])
