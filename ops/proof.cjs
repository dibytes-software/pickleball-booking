// Which rows of the spec are proven, read from the results of the tests, never from what someone says.
//
//   node ops/proof.cjs collect <run-dir> <results-dir> <commit> [note]   keeps the results in <run-dir>/evidence/ci, writes
//                                                                       evidence/rows/<id>.json and build-results.tsv
//   node ops/proof.cjs row <run-dir>/evidence/rows/<id>.json   judges one row again from the kept results. Ends with 0 only
//                                                              if it is proven and the files here are those of the tested commit
//
// <results-dir> holds the artifacts of ONE run of CI: `gh run download <id> -D <results-dir>`; their names begin with `tests-`.
// A test belongs to a row by its name: `gv_13_…`, `fr_6_…`, `threat_own_price_…` in Rust, `[FR-9] …` in a browser,
// a line `test configuration_… ... ok` in a text file of a script.
const fs = require('node:fs')
const path = require('node:path')
const { spawnSync } = require('node:child_process')

const ROOT = path.join(__dirname, '..')
const SPEC = 'pickleball-booking'
const CHECKS = path.join(ROOT, 'evals/fullstack/pickleball-booking.checks.json')
const PLAIN = path.join(__dirname, 'proof-rows.json') // { traces, serverToo, waiting, claims }

const files = (dir) =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(path.join(dir, e.name)) : [path.join(dir, e.name)]))
const plain = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '').replace(/_0+(?=\d)/g, '_')
const text = (s) => s.replace(/&quot;/g, '"').replace(/&apos;|&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')

// What a kind of test can prove. Pages opened with typed-in answers show how a page looks, not that a feature works.
//   pure: a crate without a database   server: requests against a real database   script: checks of parts and files
//   live: a browser against the running app   screens: a browser with typed-in answers   unit: a function of the pages
const PROVES = {
  logic: ['pure', 'server', 'live'],
  functional: ['live'],
  ux: ['live', 'screens'],
  other: ['pure', 'server', 'script', 'live'],
}

function levelOf(from, suite) {
  if (/^tests-[^/]*live/.test(from)) return 'live'
  if (/^tests-screens/.test(from)) return 'screens'
  if (/^tests-rust/.test(from)) return /^(rules|papers|pictures)\b/.test(suite) ? 'pure' : 'server'
  return /\.txt$/.test(from) ? 'script' : 'unit'
}

/** Every test that ran: { level, name, ok, from }. Skipped tests do not count as run. */
function tests(dir) {
  const found = []
  for (const file of files(dir)) {
    const from = path.relative(dir, file).replaceAll('\\', '/')
    if (/\.xml$/.test(file)) {
      for (const [, attributes, , body = ''] of fs.readFileSync(file, 'utf8').matchAll(/<testcase\b([^>]*?)(\/>|>([\s\S]*?)<\/testcase>)/g)) {
        if (/<skipped/.test(body)) continue
        const get = (k) => text(attributes.match(new RegExp(`\\b${k}="([^"]*)"`))?.[1] ?? '')
        found.push({ level: levelOf(from, get('classname')), name: get('name'), ok: !/<(failure|error)\b/.test(body), from })
      }
    } else if (/^tests-.*\.txt$/.test(from)) {
      for (const [, name, end] of fs.readFileSync(file, 'utf8').matchAll(/^test (\S+) \.\.\. (\w+)/gm))
        found.push({ level: levelOf(from), name, ok: end === 'ok', from })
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
  // A Rust test carries one row's name. "any:<pattern>" borrows such a test for a second row: missing or red, it counts here too.
  const claims = (plan.claims[check.id] ?? []).map((c) => ({ any: c.startsWith('any:'), pattern: new RegExp(c.replace(/^any:/, '')) }))
  const mine = all.filter((t) => belongs(t, check.id) || claims.some((c) => c.any && c.pattern.test(t.name)))
  const has = (levels) => mine.some((t) => levels.includes(t.level))
  const wrong = mine.filter((t) => !t.ok)
  const proves = PROVES[check.dimension] ?? PROVES.other
  const missing = [
    ...(has(proves) ? [] : [proves.join(' or ')]),
    // A row that speaks of several pages or things needs a test for each, found by a pattern in its name.
    ...claims.filter((c) => !mine.some((t) => t.ok && c.pattern.test(t.name))).map((c) => `a test named ${c.pattern}`),
    ...(plan.serverToo.includes(check.id) && !has(['server', 'live']) ? ['server or live'] : []),
  ]
  const waiting = plan.waiting[check.id]
  const status = wrong.length ? 'fail' : missing.length ? 'fail' : waiting ? 'blocked' : 'pass'
  return { id: check.id, dimension: check.dimension, status, missing, waiting, tests: mine }
}

const lists = () => ({ plan: JSON.parse(fs.readFileSync(PLAIN, 'utf8')), checks: JSON.parse(fs.readFileSync(CHECKS, 'utf8')).checks })

function collect(run, results, commit, note = '') {
  const { plan, checks } = lists()
  const out = path.join(run, 'evidence/rows')
  const kept = path.join(run, 'evidence/ci')
  for (const dir of [out, kept]) fs.rmSync(dir, { recursive: true, force: true })
  fs.mkdirSync(out, { recursive: true })
  for (const file of files(results).filter((f) => /\.(xml|txt)$/.test(f))) {
    const to = path.join(kept, path.relative(results, file))
    fs.mkdirSync(path.dirname(to), { recursive: true })
    fs.copyFileSync(file, to)
  }
  fs.writeFileSync(path.join(kept, 'commit'), commit + '\n')
  const all = tests(kept)
  const lines = checks.map((c) => {
    const row = judge(c, all, plan)
    fs.writeFileSync(path.join(out, `${c.id}.json`), JSON.stringify({ note, ...row }, null, 1) + '\n')
    const why = row.waiting && row.status === 'blocked' ? ` waits: ${row.waiting}` : row.missing.length ? ` missing: ${row.missing.join(', ')}` : ''
    return [SPEC, c.dimension, c.id, c.weight, row.status, `evidence:evidence/rows/${c.id}.json${why}`, plan.traces[c.id]].join('\t')
  })
  fs.writeFileSync(path.join(run, 'build-results.tsv'), lines.join('\n') + '\n')
  const count = (s) => lines.filter((l) => l.split('\t')[4] === s).length
  console.log(`rows=${lines.length} pass=${count('pass')} blocked=${count('blocked')} fail=${count('fail')} tests=${all.length} red_tests=${all.filter((t) => !t.ok).length}`)
  const known = checks.map((c) => c.id)
  const lost = all.filter((t) => /\[[A-Za-z]+-\d+/.test(t.name) && !known.some((id) => belongs(t, id)))
  if (lost.length) console.log(`tests whose tag is no row: ${lost.map((t) => t.name).join(' | ')}`)
}

function row(file) {
  const { plan, checks } = lists()
  const id = path.basename(file, '.json')
  const kept = path.join(path.dirname(file), '../ci')
  const commit = fs.readFileSync(path.join(kept, 'commit'), 'utf8').trim()
  // forge/ holds the records themselves; everything else has to be what CI tested.
  const same = spawnSync('git', ['diff', '--quiet', commit, '--', '.', ':!forge'], { cwd: ROOT }).status === 0
  const r = judge(checks.find((c) => c.id === id), tests(kept), plan)
  console.log(`${id} ${r.status}, tested ${commit}${same ? '' : ', but the files here are different'}`)
  for (const t of r.tests) console.log(`${t.ok ? 'ok ' : 'RED'} ${t.level} ${t.name}`)
  process.exitCode = r.status === 'pass' && same ? 0 : 1
}

/** node ops/proof.cjs check: the few things that would make this list lie. */
function check() {
  const assert = require('node:assert')
  const plan = { serverToo: ['GV-13'], waiting: { 'NFR-28': 'the owner' }, claims: { 'NFR-17': ['any:threat_reset_link_'], 'NFR-12': ['\\] home(-|$)', '\\] book(-|$)'] } }
  const t = (level, name, ok = true) => ({ level, name, ok })
  const status = (id, dimension, ...all) => judge({ id, dimension }, all, plan).status
  assert.equal(status('GV-1', 'logic', t('pure', 'gv_10_other')), 'fail', 'GV-1 is not GV-10')
  assert.equal(status('GV-1', 'logic', t('pure', 'golden::gv_01_two_prices')), 'pass')
  assert.equal(status('GV-13', 'logic', t('pure', 'gv_13_hold')), 'fail', 'needs the server too')
  assert.equal(status('GV-13', 'logic', t('pure', 'gv_13_hold'), t('server', 'gv_13_hold')), 'pass')
  assert.equal(status('FR-9', 'functional', t('screens', '[FR-9] copies')), 'fail', 'typed-in answers prove no feature')
  assert.equal(status('FR-9', 'functional', t('live', '[FR-9] copies')), 'pass')
  assert.equal(status('FR-9', 'functional', t('live', '[FR-9] copies'), t('server', 'fr_9_x', false)), 'fail', 'one red test is enough')
  assert.equal(status('NFR-13', 'ux', t('screens', '[NFR-12, NFR-13] fits')), 'pass')
  assert.equal(status('NFR-12', 'ux', t('screens', '[NFR-12] home'), t('screens', '[NFR-12] booking-late')), 'fail', 'one page is not every page')
  assert.equal(status('NFR-12', 'ux', t('screens', '[NFR-12] home-late'), t('screens', '[NFR-12] book')), 'pass')
  const link = t('server', 'nfr_17_forged_codes')
  assert.equal(status('NFR-17', 'hardening', link), 'fail', 'the borrowed test is missing')
  assert.equal(status('NFR-17', 'hardening', link, t('server', 'a::threat_reset_link_once')), 'pass')
  assert.equal(status('NFR-17', 'hardening', link, t('server', 'a::threat_reset_link_once', false)), 'fail', 'a red borrowed test is red here too')
  assert.equal(status('NFR-21', 'hardening', t('unit', '[NFR-21] x')), 'fail')
  assert.equal(status('NFR-28', 'devops', t('script', 'nfr_28_x')), 'blocked', 'waiting is never passed')
  assert.equal(levelOf('tests-live-1/results.xml', ''), 'live')
  assert.equal(levelOf('tests-pages/unit.xml', ''), 'unit')
  console.log('ok')
}

const [action, ...args] = process.argv.slice(2)
if (action === 'collect' && args.length >= 3) collect(...args)
else if (action === 'row' && args.length === 1) row(...args)
else if (action === 'check') check()
else {
  console.error('collect <run-dir> <results-dir> <commit> [note] | row <run-dir>/evidence/rows/<id>.json | check')
  process.exitCode = 2
}
