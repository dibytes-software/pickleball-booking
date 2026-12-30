import { expect, test } from 'vitest'
import type { DayView } from './api'
import { momentOf } from './format'
import { byPrice, courtsFor, notOver, priceRanges, tap } from './slots'

const day = '2027-03-03'
const at = (hour: number) => momentOf(day, hour)
/** 3 PM to 11 PM; courts by hour, all five where nothing is said. */
const view = (free: Record<number, number[]> = {}): DayView => ({
  now: at(12),
  day,
  closed: null,
  courts: [1, 2, 3, 4, 5].map((id) => ({ id, name: `Court ${id}` })),
  hours: [15, 16, 17, 18, 19, 20, 21, 22].map((hour) => ({
    starts_at: at(hour),
    price: hour < 16 ? '300.00' : '400.00',
    bookable: true,
    free_courts: free[hour] ?? [1, 2, 3, 4, 5],
  })),
  next_free_day: null,
})

test('[FR-2] hours are chosen in a row: the next one is added, any other starts over', () => {
  expect(tap(view(), [at(19)], at(20)).hours).toEqual([at(19), at(20)])
  expect(tap(view(), [at(19)], at(18)).hours).toEqual([at(18), at(19)])
  expect(tap(view(), [at(19)], at(21)).hours).toEqual([at(21)])
})

test('[FR-2] a fifth hour cannot be chosen, and the page says so', () => {
  const four = [at(17), at(18), at(19), at(20)]
  expect(tap(view(), four, at(21))).toEqual({ hours: four, note: '4 hours is the most for one booking.' })
})

test('an hour at the edge is given back, the last one stays', () => {
  expect(tap(view(), [at(19), at(20)], at(20)).hours).toEqual([at(19)])
  expect(tap(view(), [at(19)], at(19)).hours).toEqual([at(19)])
  expect(tap(view(), [at(18), at(19), at(20)], at(19)).hours).toEqual([at(19)])
})

test('one court has to be free the whole time', () => {
  const evening = view({ 19: [2, 5], 20: [5], 21: [1] })
  expect(courtsFor(evening, [at(19), at(20)]).map((court) => court.id)).toEqual([5])
  expect(tap(evening, [at(20)], at(21))).toMatchObject({ hours: [at(21)], note: expect.stringContaining('No court') })
})

test('[FR-1] hours stand under their price, and hours that are over are gone', () => {
  expect(byPrice(view().hours).map((group) => [group.price, group.hours.length])).toEqual([['300.00', 1], ['400.00', 7]])
  expect(notOver(view(), Date.parse(at(17)) + 60_000)[0].starts_at).toBe(at(17))
  expect(notOver(view(), Date.parse(at(18)))[0].starts_at).toBe(at(18))
})

test('[FR-47] the price list joins hours with one price, and never across a closed hour', () => {
  expect(priceRanges([null, '300.00', '300.00', '400.00', null, '400.00'])).toEqual([
    { from: 1, to: 3, price: '300.00' },
    { from: 3, to: 4, price: '400.00' },
    { from: 5, to: 6, price: '400.00' },
  ])
})
