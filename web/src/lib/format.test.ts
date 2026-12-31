import { expect, test } from 'vitest'
import * as f from './format'

test('[NFR-15] pesos have two decimals and are added without floats', () => {
  expect(f.peso('400.00')).toBe('₱400.00')
  expect(f.peso('1000000.00')).toBe('₱1,000,000.00')
  expect(f.shortPeso('1200.00')).toBe('₱1,200')
  expect(f.shortPeso('285.71')).toBe('₱285.71')
  expect(f.add(['300.00', '400.00'])).toBe('700.00')
  expect(f.add(['0.10', '0.20', '1.05'])).toBe('1.35')
  expect([f.minus('685.71', '400.00'), f.minus('0.10', '0.15'), f.minus('0.00', '1200.00')]).toEqual(['285.71', '-0.05', '-1200.00'])
  expect(f.peso('-1200.00')).toBe('-₱1,200.00')
})

test('[NFR-15] days and hours read like "Sat 6 Mar, 7 to 8 PM", in Manila time', () => {
  expect(f.when('2027-03-06T11:00:00Z', '2027-03-06T12:00:00Z')).toBe('Sat 6 Mar, 7 to 8 PM')
  expect(f.hoursLabel('2027-03-06T03:00:00Z', '2027-03-06T05:00:00Z')).toBe('11 AM to 1 PM')
  expect(f.hoursLabel('2027-03-06T15:00:00Z', '2027-03-06T16:00:00Z')).toBe('11 PM to 12 midnight')
  expect(f.hoursLabel('2027-03-06T03:00:00Z', '2027-03-06T04:00:00Z')).toBe('11 AM to 12 PM')
  expect(f.time('2027-03-03T09:12:59Z')).toBe('5:12 PM')
  expect(f.time('2027-03-02T16:05:00Z')).toBe('12:05 AM')
})

test('the day changes at midnight in Manila, not in London', () => {
  expect(f.dayOf('2027-03-03T15:59:59Z')).toBe('2027-03-03')
  expect(f.dayOf('2027-03-03T16:00:00Z')).toBe('2027-03-04')
  expect(f.momentOf('2027-03-03', 19)).toBe('2027-03-03T11:00:00Z')
  expect(f.momentOf('2027-03-03', 6)).toBe('2027-03-02T22:00:00Z')
  expect(f.addDays('2027-03-01', 30)).toBe('2027-03-31')
  expect(f.weekday('2027-03-07')).toBe(7)
  for (const typed of ['2027-03-1x', '2027-02-31', '2027-3-1', '1', '']) expect(f.isDay(typed)).toBe(false)
  expect(f.isDay('2028-02-29')).toBe(true)
})

test('a day is called by the word people use', () => {
  const now = Date.parse('2027-03-03T09:15:00Z')
  expect(f.dayWord('2027-03-03T11:00:00Z', now)).toBe('Tonight')
  expect(f.dayWord('2027-03-03T06:00:00Z', now)).toBe('Today')
  expect(f.dayWord('2027-03-04T11:00:00Z', now)).toBe('Tomorrow')
  expect(f.dayWord('2027-03-06T01:00:00Z', now)).toBe('Sat 6 Mar')
})

test('a mobile number stands in groups, and one that we do not know stays as it is', () => {
  expect(f.grouped('09171234567')).toBe('0917 123 4567')
  expect(f.grouped('+639171234567')).toBe('+63 917 123 4567')
  for (const other of ['0917 000 0000', '+6591234567', '+14155550123', '(02) 8123 4567']) expect(f.grouped(other)).toBe(other)
})

test('the last word of a court or of the hours never stands alone on the next line', () => {
  expect(f.tied('Center Court 2')).toBe('Center Court\u00a02')
  expect(f.tied('7 to 8 PM')).toBe('7 to 8\u00a0PM')
  expect(f.tied('Annex')).toBe('Annex')
})

test('the countdown shows whole seconds and never less than nothing', () => {
  expect(f.minutesLeft(15 * 60_000)).toBe('15:00')
  expect(f.minutesLeft(872_000)).toBe('14:32')
  expect(f.minutesLeft(-5)).toBe('0:00')
})
