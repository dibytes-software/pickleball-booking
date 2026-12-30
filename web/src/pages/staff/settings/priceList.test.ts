import { expect, test } from 'vitest'
import type { Money } from '@/lib/api'
import { HOURS } from './OpeningHours'
import { pricedHours, pricesSchema } from './priceList'

const none = Array<Money | null>(24).fill(null)
const NEEDED = pricedHours([
  { weekday: 1, opens: 8, closes: 10 },
  { weekday: 6, opens: 7, closes: 9 },
])

test('every open hour needs a weekend price, and a weekday price only when it is open from Monday to Friday', () => {
  expect(NEEDED.filter(({ weekend }) => weekend)).toEqual([
    { hour: 7, weekday: false, weekend: true },
    { hour: 8, weekday: true, weekend: true },
    { hour: 9, weekday: true, weekend: true },
  ])
  expect(pricedHours([]).some(({ weekend }) => weekend)).toBe(false)
})

test('typed prices land on their hour, and hours without a field keep their price', () => {
  const now = { weekday: none.with(5, '250.00'), weekend: none.with(23, '500.00') }
  const read = pricesSchema(now, NEEDED).parse({ 'weekday.8': '300', 'weekend.7': '₱1,450.5', 'weekend.23': '', 'fill.price': '' })
  expect(read.weekday).toEqual(none.with(5, '250.00').with(8, '300.00'))
  expect(read.weekend).toEqual(none.with(7, '1450.50'))
})

test('each wrong price is named by its own field', () => {
  const read = pricesSchema({ weekday: none, weekend: none }, NEEDED).safeParse({ 'weekday.8': '', 'weekday.9': '0.50', 'weekend.7': '100000' })
  expect(read.error?.issues.map(({ path, message }) => [path.join('.'), message])).toEqual([
    ['weekday.8', 'Type an amount such as 400.00.'],
    ['weekday.9', 'A price is ₱1.00 to ₱100,000.00.'],
  ])
})

test('opening hours: closed days are left out, and a day closes after it opens', () => {
  const typed = { 'open.1': 'on', 'opens.1': '6', 'closes.1': '24', 'opens.2': '6', 'closes.2': '23' }
  expect(HOURS.parse(typed)).toEqual([{ weekday: 1, opens: 6, closes: 24 }])
  const wrong = HOURS.safeParse({ ...typed, 'open.2': 'on', 'opens.2': '23' })
  expect(wrong.error?.issues.map(({ path, message }) => [path.join('.'), message])).toEqual([['closes.2', 'Tuesday has to close after it opens.']])
  expect(HOURS.safeParse({}).error?.issues[0].message).toBe('At least one day needs opening hours.')
})
