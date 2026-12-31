import { expect, test } from 'vitest'
import * as fields from './fields'

const accepts = (field: { safeParse: (typed: unknown) => { success: boolean } }, typed: unknown) => field.safeParse(typed).success
const file = (bytes: number, type = 'image/png') => new File([new Uint8Array(bytes)], 'proof', { type })

test('[FR-4] a name, an email and a mobile number are taken as people type them', () => {
  expect(accepts(fields.personName, 'A')).toBe(false)
  expect(accepts(fields.personName, 'x'.repeat(81))).toBe(false)
  expect(fields.personName.parse('  Ana Reyes ')).toBe('Ana Reyes')
  expect(accepts(fields.email, 'ana@')).toBe(false)
  expect(fields.email.safeParse(' ').error?.issues.map(({ message }) => message)).toEqual(['Type an email address.'])
  expect(fields.email.parse(' ANA@example.com ')).toBe('ANA@example.com')
  expect(accepts(fields.email, `${'a'.repeat(250)}@example.com`)).toBe(false)
  expect(fields.mobile.parse('0917 000-0001')).toBe('09170000001')
  expect(fields.mobile.parse('+63 917 000 0001')).toBe('+639170000001')
  for (const wrong of ['', '0917 000 000', '0817 000 0001', '+1234567', '09170000001x']) expect(accepts(fields.mobile, wrong)).toBe(false)
})

test('[FR-13] [FR-14] ID number, company and TIN keep to their limits', () => {
  expect(accepts(fields.discountId, '')).toBe(false)
  expect(accepts(fields.discountId, 'QC-12345')).toBe(true)
  expect(fields.tin.parse('123-456-789-00001')).toBe('12345678900001')
  expect(fields.tin.safeParse('').error?.issues[0].message).toContain('is needed')
  expect(accepts(fields.companyAddress, 'abcd')).toBe(false)
})

test('[FR-10] the proof has a reference number and a picture of up to 10 MB', () => {
  expect(accepts(fields.referenceNumber, '5021 334 771209')).toBe(true)
  expect(accepts(fields.referenceNumber, '12 3')).toBe(false)
  expect(accepts(fields.picture, file(10 * 1024 * 1024))).toBe(true)
  expect(accepts(fields.picture, file(10 * 1024 * 1024 + 1))).toBe(false)
  expect(accepts(fields.picture, file(5, 'application/pdf'))).toBe(false)
  expect(fields.picture.safeParse(file(0)).error?.issues[0].message).toBe('Add the screenshot of your payment.')
})
