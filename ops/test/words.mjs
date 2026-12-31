// Every button, page and field that the owner's documents name in bold has to be in the app under exactly that name.
// usage: node ops/test/words.mjs
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

// Bold for other reasons, or a place at Railway. Everything else in bold is something to press or to look for.
const NOT_IN_THE_APP = [
  'Logs', 'Replace the secrets', 'Tell the commission', 'Tell the people', 'not', 'paper invoice',
  'First time:', 'Every day:', 'When the app is back:', 'When the permit is there,', 'Until the BIR permit is there',
  'One week before', 'The evening before', 'The first two weeks', 'If it asks for a card',
  'test copy', 'live site', 'before', 'Put live', 'acknowledgement certificate', 'permit to issue', '"File with the BIR first"',
  'If the papers come back:', "If the BIR's permit site is not open yet",
]
const files = execFileSync('git', ['ls-files', 'web/src'], { encoding: 'utf8' }).split('\n').filter((f) => /\.tsx?$/.test(f))
const app = files.map((f) => readFileSync(f, 'utf8')).join('\n').replace(/\s+/g, ' ')

let failed = false
for (const file of ['docs/PRIVACY-STEPS.md', 'docs/USER-GUIDE.md', 'docs/BIR-FILING.md']) {
  const text = readFileSync(file, 'utf8')
  const bold = new Set([...text.matchAll(/\*\*([^*]+)\*\*/g)].map((m) => m[1]))
  // A whole sentence in bold is a warning, not a name.
  const names = [...bold].filter((b) => !NOT_IN_THE_APP.includes(b) && !/^\S+ .*[.?]$|\]\(/.test(b))
  const missing = names.filter((name) => !app.includes(name.replace(/\.$/, '')))
  console.log(`${file}: ${names.length} names`)
  if (missing.length || !names.length) failed = true
  for (const name of missing) console.log(`  not in the app: ${name}`)
}
if (!/^For the owner, who is the named person/m.test(readFileSync('docs/PRIVACY-STEPS.md', 'utf8'))) {
  console.log('The privacy steps do not say who does them')
  failed = true
}
process.exitCode = failed ? 1 : 0
