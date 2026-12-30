// Which rows of the spec are proven, read from the results of the tests, never from what someone says.
//
//   node ops/proof.cjs collect <run-dir> <results-dir> [note]   writes <run-dir>/evidence/rows/<id>.json and build-results.tsv
//   node ops/proof.cjs row <run-dir> <id>                       ends with 0 only if this row is proven
//
// <results-dir> holds the artifacts of ONE run of CI: `gh run download <id> -D <results-dir>`; their names begin with `tests-`.
// A test belongs to a row by its name: `gv_13_…`, `fr_6_…`, `threat_own_price_…` in Rust, `[FR-9] …` in a browser,
// a line `test configuration_… ... ok` in a text file of a script.
const fs = require('node:fs')
const path = require('node:path')

const ROOT = path.join(__dirname, '..')
const SPEC = 'pickleball-booking'
const CHECKS = path.join(ROOT, 'evals/fullstack/pickleball-booking.checks.json')
const PLAIN = path.join(__dirname, 'proof-rows.json') // { traces, serverToo, waiting }

const files = (dir) =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(path.join(dir, e.name)) : [path.join(dir, e.name)]))
const plain = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '').replace(/_0+(?=\d)/g, '_')
const text = (s) => s.replace(/&quot;/g, '"').replace(/&apos;|&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')

/** Every test that ran: { level, name, ok, from }. Skipped tests do not count as run. */
function tests(dir) {
  const found = []
  for (const file of files(dir)) {
    const from = path.relative(dir, file).replaceAll('\\', '/')
    if (/\.xml$/.test(file)) {
      const level = /browser|e2e|playwright/.test(from) ? 'browser' : 'test'
      for (const [, attributes, , body = ''] of fs.readFileSync(file, 'utf8').matchAll(/<testcase\b([^>]*?)(\/>|>([\s\S]*?)<\/testcase>)/g)) {
        if (/<skipped/.test(body)) continue
        const get = (k) => text(attributes.match(new RegExp(`\\b${k}="([^"]*)"`))?.[1] ?? '')
        const suite = get('classname')
        found.push({ level: level === 'browser' ? level : /^(rules|papers|pictures)\b/.test(suite) ? 'pure' : 'server', name: get('name'), ok: !/<(failure|error)\b/.test(body), from })
      }
    } else if (/^tests-.*\.txt$/.test(from)) {
      for (const [, name, end] of fs.readFileSync(file, 'utf8').matchAll(/^test (\S+) \.\.\. (\w+)/gm))
        found.push({ level: 'script', name, ok: end === 'ok', from })
    }
  }
  return found
}

/** Is this test named after the row? GV-1 must not match gv_10. */
function belongs(test, id) {
  const tags = [...test.name.matchAll(/\[([^\]]+)\]/g)].flatMap((m) => m[1].split(/[\s,]+/)).map(plain)
  if (tags.length) return tags.includes(plain(id))
  const name = plain(test.name.split('::').pop())
  return name === plain(id) || name.startsWith(`${plain(id)}_`)
}

function judge(check, all, plan) {
  const mine = all.filter((t) => belongs(t, check.id))
  const levels = new Set(mine.map((t) => t.level))
  const wrong = mine.filter((t) => !t.ok)
  const need = [
    ...(['functional', 'ux'].includes(check.dimension) ? ['browser'] : []),
    ...(plan.serverToo.includes(check.id) ? ['server'] : []),
  ]
  const missing = mine.length ? need.filter((l) => !levels.has(l) && !(l === 'server' && levels.has('browser'))) : ['any test']
  const waiting = plan.waiting[check.id]
  const status = wrong.length ? 'fail' : missing.length ? 'fail' : waiting ? 'blocked' : 'pass'
  return { id: check.id, dimension: check.dimension, status, missing, waiting, tests: mine }
}

function collect(run, results, note = '') {
  const plan = JSON.parse(fs.readFileSync(PLAIN, 'utf8'))
  const { checks } = JSON.parse(fs.readFileSync(CHECKS, 'utf8'))
  const all = tests(results)
  const out = path.join(run, 'evidence/rows')
  fs.mkdirSync(out, { recursive: true })
  const lines = checks.map((c) => {
    const row = judge(c, all, plan)
    fs.writeFileSync(path.join(out, `${c.id}.json`), JSON.stringify({ note, ...row }, null, 1) + '\n')
    const why = row.waiting && row.status === 'blocked' ? ` waits: ${row.waiting}` : row.missing.length ? ` no ${row.missing.join(', ')}` : ''
    return [SPEC, c.dimension, c.id, c.weight, row.status, `evidence:evidence/rows/${c.id}.json${why}`, plan.traces[c.id]].join('\t')
  })
  fs.writeFileSync(path.join(run, 'build-results.tsv'), lines.join('\n') + '\n')
  const count = (s) => lines.filter((l) => l.split('\t')[4] === s).length
  console.log(`rows=${lines.length} pass=${count('pass')} blocked=${count('blocked')} fail=${count('fail')} tests=${all.length} red_tests=${all.filter((t) => !t.ok).length}`)
  const known = checks.map((c) => c.id)
  const lost = all.filter((t) => /\[[A-Za-z]+-\d+/.test(t.name) && !known.some((id) => belongs(t, id)))
  if (lost.length) console.log(`tests whose tag is no row: ${lost.map((t) => t.name).join(' | ')}`)
}

function row(run, id) {
  const r = JSON.parse(fs.readFileSync(path.join(run, 'evidence/rows', `${id}.json`), 'utf8'))
  console.log(`${id} ${r.status} (${r.note})`)
  for (const t of r.tests) console.log(`${t.ok ? 'ok ' : 'RED'} ${t.level} ${t.name}`)
  process.exitCode = r.status === 'pass' ? 0 : 1
}

const [action, ...args] = process.argv.slice(2)
if (action === 'collect' && args.length >= 2) collect(...args)
else if (action === 'row' && args.length === 2) row(...args)
else {
  console.error('collect <run-dir> <results-dir> [note] | row <run-dir> <id>')
  process.exitCode = 2
}
