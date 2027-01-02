import { expect, test } from 'vitest'
import type { DeskDay, DeskHour, Slot } from '@/lib/api'
import { amount } from '@/lib/fields'
import { momentOf } from '@/lib/format'
import { asDayView, hoursShown, laid } from './lanes'
import { plays, reuse, slotTime, waited } from './words'

const DAY = '2027-03-03'
const NOW = Date.parse('2027-03-03T09:15:00Z') // 5:15 PM
const before = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString()
const slot = (day: string, from: number, to: number): Slot => ({
  court_id: 2, court: 'Court 2', day, hours: [], starts_at: momentOf(day, from), ends_at: momentOf(day, to),
})
const hour = (court_id: number, at: number, changes: Partial<DeskHour> = {}): DeskHour => ({
  starts_at: momentOf(DAY, at), court_id, what: 'confirmed', code: 'KT7-42Q', name: 'Ana', checked_in: false, missed: false,
  hold_ends_at: null, block_id: null, reason: null, ...changes,
})
const day = (taken: DeskHour[], changes: Partial<DeskDay> = {}): DeskDay => ({ day: DAY, opens: 6, closes: 23, courts: [], taken, prices: [], ...changes })

test('waiting time in words', () => {
  expect([0, 6, 60, 65, 25 * 60 + 59, 3 * 1440].map((minutes) => waited(before(minutes), NOW))).toEqual([
    'just now', '6 min', '1 h', '1 h 5 min', '25 h', '3 days',
  ])
})

test('how soon play starts', () => {
  expect(plays(slot(DAY, 18, 19), NOW)).toBe('plays in 45 minutes')
  expect(plays(slot(DAY, 20, 22), NOW)).toBe('plays in 2 h 45 min')
  expect(plays(slot(DAY, 17, 18), NOW)).toBe('play has started')
  expect(plays(slot(DAY, 15, 17), NOW)).toBe('play is over')
  expect(plays(slot('2027-03-06', 19, 20), NOW)).toBe('')
  expect(slotTime(slot(DAY, 18, 19), NOW)).toBe('6\u00a0to\u00a07\u00a0PM')
  expect(slotTime(slot('2027-03-06', 19, 20), NOW)).toBe('Sat 6 Mar, 7\u00a0to\u00a08\u00a0PM')
})

test('a proof that was used before is said once, with each booking and its date', () => {
  expect(reuse([
    { what: 'number', code: 'M4P-9RD', day: '2026-12-03' },
    { what: 'number', code: 'QW3-7TN', day: '2027-03-01' },
  ], NOW)).toEqual([
    { what: 'This reference number was used', bookings: [{ code: 'M4P-9RD', on: '3 Dec' }, { code: 'QW3-7TN', on: '1 Mar' }] },
  ])
  const both = reuse([
    { what: 'number', code: 'M4P-9RD', day: '2025-12-03' },
    { what: 'picture', code: 'M4P-9RD', day: '2025-12-03' },
    { what: 'picture', code: 'QW3-7TN', day: '2027-03-01' },
  ], NOW)
  expect(both).toEqual([
    { what: 'This reference number and this picture were used', bookings: [{ code: 'M4P-9RD', on: '3 Dec 2025' }] },
    { what: 'This picture was used', bookings: [{ code: 'QW3-7TN', on: '1 Mar' }] },
  ])
})

test('hours in a row of one booking are one piece; a neighbour, a gap and another court are not', () => {
  const pieces = laid(day([hour(2, 19), hour(1, 18), hour(2, 18), hour(2, 21), hour(2, 20, { code: 'QW3-7TN' })]))
  expect(pieces.map(({ court_id, from, count }) => [court_id, from, count])).toEqual([[1, 18, 1], [2, 18, 2], [2, 20, 1], [2, 21, 1]])
})

test('the table shows the opening hours, and what was sold outside them', () => {
  expect(hoursShown(day([]))).toHaveLength(17)
  expect(hoursShown(day([hour(1, 5)]))[0]).toBe(5)
  expect(hoursShown(day([], { opens: null, closes: null }))).toEqual([])
})

test('at the counter the running hour is still for sale, and on paper also the hours before it', () => {
  const view = day([hour(1, 17), hour(2, 18)], {
    courts: [1, 2].map((id) => ({ id, name: `Court ${id}` })),
    prices: [16, 17, 18].map((at) => ({ starts_at: momentOf(DAY, at), price: '400.00' })),
  })
  expect(asDayView(view, NOW).hours.map(({ free_courts }) => free_courts)).toEqual([[], [2], [1]])
  expect(asDayView(view, NOW, true).hours.map(({ free_courts }) => free_courts)).toEqual([[1, 2], [2], [1]])
})

test('an amount is read as people type it, and never guessed', () => {
  expect(['400', '400.5', '₱1,200.00', ' 1200000 '].map((typed) => amount.parse(typed))).toEqual(['400.00', '400.50', '1200.00', '1200000.00'])
  for (const typed of ['', '400,00', '4 pesos', '-1', '1.234']) expect(amount.safeParse(typed).success).toBe(false)
})
