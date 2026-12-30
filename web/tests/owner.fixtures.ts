import type { LinkInfo, Me } from '../src/lib/api'
import { me } from './fixtures'

// Answers for the pages of signing in, money and the owner. Passwords, codes and links are made up on purpose.

export const LINK = 'made-up-link-of-carla'
export const PASSWORD = 'made-up wet paddles'

export const carla = (changes: Partial<Me> = {}): Me => me({ id: 1, name: 'Carla', role: 'owner', ...changes })

export const linkInfo = (changes: Partial<LinkInfo> = {}): LinkInfo => ({
  purpose: 'invite', name: 'Ben', role: 'clerk', authenticator: null, needs_code: false, ...changes,
})
export const ownerInvited = () =>
  linkInfo({ name: 'Carla', role: 'owner', authenticator: { uri: 'otpauth://totp/Sample%20Venue:carla?issuer=made-up', key: 'MADEUPKEY2'.repeat(3) } })

export const BACKUP_CODES = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'J', 'K'].map((letter) => `MADE-UPUP-CODE-${letter.repeat(4)}`)
