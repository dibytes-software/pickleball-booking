import { expect, test } from '@playwright/test'
import { forget, outbox } from './program'

test('the stand-in for Resend sends once per key and refuses the key with another email', async () => {
  await forget()
  const send = async (subject: string, key: string) => {
    const headers = { authorization: 'Bearer made-up', 'idempotency-key': key }
    const body = JSON.stringify({ from: 'desk@example.com', to: 'key@example.com', subject, text: 'Hello' })
    const answer = await fetch(`${process.env.RESEND_URL ?? 'http://localhost:8025'}/emails`, { method: 'POST', headers, body })
    return [answer.status, (await answer.json()).name]
  }
  expect(await send('One', 'a')).toEqual([200, undefined])
  expect(await send('One', 'a')).toEqual([200, undefined])
  expect(await send('Two', 'a')).toEqual([409, 'invalid_idempotent_request'])
  expect(await send('Two', 'a/2')).toEqual([200, undefined])
  expect((await outbox('key@example.com')).map((mail) => mail.subject)).toEqual(['One', 'Two'])
  await forget()
})
