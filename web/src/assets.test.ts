import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

const at = (path: string) => new URL(path, import.meta.url)
type Asset = { path: string; bytes: number; sha256: string; source: { creator: string; license: string } }
const { assets } = JSON.parse(readFileSync(at('../assets/manifest.json'), 'utf8')) as { assets: Asset[] }

test('[licences-and-credits] every file has a source, a creator and a licence, and none is too large', () => {
  const files = readdirSync(at('../public/media')).map((name) => `public/media/${name}`)
  expect(assets.map((asset) => asset.path).toSorted()).toEqual(files.toSorted())
  for (const { path, bytes, sha256, source } of assets) {
    const content = readFileSync(at(`../${path}`))
    expect(createHash('sha256').update(content).digest('hex'), path).toBe(sha256)
    expect(content.length, path).toBe(bytes)
    expect(bytes, path).toBeLessThanOrEqual(128 * 1024)
    expect(source.creator && source.license, path).toBeTruthy()
  }
  expect(assets.reduce((sum, asset) => sum + asset.bytes, 0)).toBeLessThanOrEqual(600 * 1024)
})
