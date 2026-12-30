import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n')
const original = '../../../forge/requirements-261230-1357/design-system/'

test('[design-conformance] the tokens are the ones of Baize, word for word', () => {
  const lines = read(`${original}tokens.css`).split('\n')
  const withoutFonts = lines.filter((line) => !line.startsWith('@font-face') && !line.startsWith('/* the peso sign'))
  expect(read('./tokens.css')).toBe(withoutFonts.join('\n'))
})

test('[design-conformance] the pieces are the ones of Baize, word for word, without the pictures inside', () => {
  const [rules] = read(`${original}components/bundle.css`).split('/* baked by build.py')
  expect(read('./bundle.css')).toBe(rules)
})
