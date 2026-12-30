import { expect, test } from '@playwright/test'
import { outbox } from './program'

const send = async (subject: string, key: string) => {
  const headers = { authorization: 'Bearer made-up', 'idempotency-key': key }
  const body = JSON.stringify({ from: 'desk@example.com', to: 'key@example.com', subject, text: 'Hello' })
  const answer = await fetch(`${process.env.RESEND_URL ?? 'http://localhost:8025'}/emails`, { method: 'POST', headers, body })
  return [answer.status, (await answer.json()).name]
}

// Does not call `forget`: player-start.spec.ts waits for a signal that the program sends when it starts.
test('the stand-in for Resend sends once per key and refuses the key with another email', async () => {
  const key = crypto.randomUUID()
  expect(await send('One', key)).toEqual([200, undefined])
  expect(await send('One', key)).toEqual([200, undefined])
  expect(await send('Two', key)).toEqual([409, 'invalid_idempotent_request'])
  expect(await send('Two', `${key}/2`)).toEqual([200, undefined])
  expect((await outbox('key@example.com')).map((mail) => mail.subject)).toEqual(['One', 'Two'])
})
