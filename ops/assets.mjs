// Stops a picture, font or texture that nobody may use, or that is too heavy. usage: node ops/assets.mjs [project folder]
// What visitors load is in web/public/media: each file stands in web/assets/manifest.json with its fingerprint, creator
// and licence, and in web/assets/CREDITS.md. The fonts of the PDFs are in crates/papers/fonts, credited in the same list.
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const root = process.argv[2] ?? '.'
const MOST_PER_FILE = 128 * 1024
const MOST_TOGETHER = 600 * 1024
const media = join(root, 'web/public/media')
const fonts = join(root, 'crates/papers/fonts')

const { assets } = JSON.parse(readFileSync(join(root, 'web/assets/manifest.json'), 'utf8'))
const credits = readFileSync(join(root, 'web/assets/CREDITS.md'), 'utf8')
const listed = new Map(assets.map((asset) => [asset.path, asset]))

let together = 0
const wrong = []
for (const name of readdirSync(media, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile())) {
  const file = join(name.parentPath, name.name)
  const path = file.slice(join(root, 'web/').length).replaceAll('\\', '/')
  const content = readFileSync(file)
  const { source, sha256 } = listed.get(path) ?? {}
  together += content.length
  if (!source?.creator || !source.license) wrong.push(`${path}: no creator or licence in manifest.json`)
  else if (source.type === 'sourced' && !source.url) wrong.push(`${path}: no source in manifest.json`)
  if (sha256 !== createHash('sha256').update(content).digest('hex')) wrong.push(`${path}: not the file that manifest.json describes`)
  // textures stand in the credits by their short name
  if (!credits.includes(name.name) && !credits.includes(name.name.replace('.webp', ''))) wrong.push(`${path}: not in CREDITS.md`)
  if (content.length > MOST_PER_FILE) wrong.push(`${path}: ${content.length} bytes, at most ${MOST_PER_FILE}`)
  listed.delete(path)
}
for (const path of listed.keys()) wrong.push(`${path}: in manifest.json, but there is no such file`)
if (together > MOST_TOGETHER) wrong.push(`all together ${together} bytes, at most ${MOST_TOGETHER}`)

const inFonts = readdirSync(fonts)
for (const name of inFonts.filter((file) => !file.endsWith('.txt'))) {
  const family = name.split('-')[0]
  if (!inFonts.some((file) => file === `${family}-OFL.txt` || file === `${family}-Apache.txt`)) wrong.push(`${name}: its licence is not beside it`)
  if (!credits.includes(name)) wrong.push(`${name}: not in CREDITS.md`)
}

for (const line of wrong) console.error(line)
if (!wrong.length) console.log(`${assets.length} files for the pages, ${together} bytes, all with source, creator and licence`)
process.exitCode = wrong.length ? 1 : 0
