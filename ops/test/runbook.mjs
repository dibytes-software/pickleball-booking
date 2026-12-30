// Prints the commands that docs/RUNBOOK.md shows under one heading, with this test's names in place of the examples, so
// that a drill runs what the owner will type. Stops when an example is no longer in the text.
// usage: node ops/test/runbook.mjs <heading> <bash|sql> [<example in the text> <in its place>]…
import { readFileSync } from 'node:fs'

const [heading, language, ...pairs] = process.argv.slice(2)
const text = readFileSync('docs/RUNBOOK.md', 'utf8').replaceAll('\r', '')
const from = text.search(new RegExp(`^#+ ${heading.replace(/[.*+?()]/g, '\\$&')}$`, 'm'))
if (from < 0) throw new Error(`RUNBOOK.md has no heading "${heading}"`)
const rest = text.slice(text.indexOf('\n', from))
const next = rest.search(/^#+ \S/m)
const part = next < 0 ? rest : rest.slice(0, next)
let commands = [...part.matchAll(new RegExp(`^ *\`\`\`${language}\\n([\\s\\S]*?)^ *\`\`\``, 'gm'))].map((m) => m[1]).join('')
if (!commands) throw new Error(`no ${language} commands under "${heading}"`)
for (let i = 0; i < pairs.length; i += 2) {
  if (!commands.includes(pairs[i])) throw new Error(`"${pairs[i]}" is no longer under "${heading}"`)
  commands = commands.replaceAll(pairs[i], pairs[i + 1])
}
console.log(commands)
