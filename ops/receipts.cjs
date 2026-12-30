// The receipts for the final verdict: node ops/receipts.cjs <run-dir> <folder of forge's scripts>
// Run it after `proof.cjs collect`, on the commit that CI tested. It pins the approved checks together with the command that
// proves each, points build-results.tsv at the receipts and lets forge run that command for every proven row.
const fs = require('node:fs')
const path = require('node:path')
const execFile = require('node:util').promisify(require('node:child_process').execFile)

const ROOT = path.join(__dirname, '..')
const [run, scripts] = process.argv.slice(2)
const acceptance = require(path.join(scripts, 'acceptance.cjs'))
const at = (...parts) => path.join(ROOT, run, ...parts)

const approved = JSON.parse(fs.readFileSync(path.join(ROOT, 'forge/requirements-261230-1357/acceptance-plan.json'), 'utf8'))
const results = fs.readdirSync(at('evidence/ci'), { recursive: true, withFileTypes: true }).filter((e) => e.isFile())
const inputs = [
  'ops/proof.cjs',
  'ops/proof-rows.json',
  'Cargo.lock',
  'web/package-lock.json',
  approved.definition,
  ...results.map((e) => path.relative(ROOT, path.join(e.parentPath, e.name)).replaceAll('\\', '/')),
]
const checks = approved.checks.map((c) => ({
  ...c,
  execution: {
    argv: ['node', 'ops/proof.cjs', 'row', `${run}/evidence/rows/${c.id}.json`],
    inputs,
    environment: [],
    secret_env: {},
    timeout_ms: 60_000,
    output_limit: 1_000_000,
    max_age_ms: 86_400_000,
  },
}))
const plan = `${run}/acceptance-plan.json`
fs.rmSync(at('acceptance-plan.json'), { force: true })
fs.writeFileSync(at('checks.json'), JSON.stringify({ checks, hosting: approved.hosting }) + '\n')
acceptance.snapshot(ROOT, `${run}/checks.json`, plan, Object.keys(approved.inputs))

// A receipt holds for one state of the files that git knows. So the table points at the receipts before the first one is
// made, and nothing may change afterwards.
const table = at('build-results.tsv')
const rows = fs.readFileSync(table, 'utf8').trim().split('\n').map((l) => l.split('\t'))
const proven = rows.filter((r) => r[4] === 'pass')
for (const r of proven) r[5] = `evidence:evidence/receipts/${r[2]}.json`
fs.writeFileSync(table, rows.map((r) => r.join('\t')).join('\n') + '\n')
fs.rmSync(at('evidence/receipts'), { recursive: true, force: true })
fs.mkdirSync(at('evidence/receipts'), { recursive: true })

const open = [...proven]
const refused = []
const work = async () => {
  for (let r = open.shift(); r; r = open.shift()) {
    const args = ['run', ROOT, plan, r[0], r[2], `${run}/evidence/receipts/${r[2]}.json`]
    await execFile(process.execPath, [path.join(scripts, 'verification.cjs'), ...args]).catch((e) => refused.push(`${r[2]}: ${e.stdout}${e.stderr}`))
  }
}
Promise.all(Array.from({ length: 6 }, work)).then(() => {
  console.log(`receipts: ${proven.length - refused.length} of ${proven.length} proven rows, ${rows.length} rows in all`)
  for (const line of refused) console.log(line)
  process.exitCode = refused.length ? 1 : 0
})
