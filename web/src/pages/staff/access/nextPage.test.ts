import { expect, test } from 'vitest'
import { me } from '../../../../tests/fixtures'
import { nextPage } from './nextPage'

test('after signing in the due password comes first, then the setup, then the page that was asked for', () => {
  const carla = me({ role: 'owner', setup_missing: ['prices'] })
  expect(nextPage({ ...carla, password_due: true }, '/staff/log')).toBe('/staff/password')
  expect(nextPage(carla, '/staff/log')).toBe('/staff/setup')
  expect(nextPage(me({ role: 'owner' }), '/staff/log')).toBe('/staff/log')
  expect(nextPage(me({ setup_missing: ['prices'] }))).toBe('/staff')
  const home = { ...carla, home: true }
  expect(nextPage(home)).toBe('/staff/venues')
  expect(nextPage(home, '/staff/setup')).toBe('/staff/setup')
  expect(nextPage({ ...home, setup_missing: [] })).toBe('/staff')
})
