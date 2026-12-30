// The receipts for the final verdict: node ops/receipts.cjs <run-dir> <folder of forge's scripts>
// Run it after `proof.cjs collect`, on the commit that CI tested. It pins the approved checks together with the command that
// proves each, lets forge run that command for every proven row and points build-results.tsv at the receipts.
const fs = require('node:fs')
const path = require('node:path')

const ROOT = path.join(__dirname, '..')
const [run, scripts] = process.argv.slice(2)
const acceptance = require(path.join(scripts, 'acceptance.cjs'))
const verification = require(path.join(scripts, 'verification.cjs'))
const at = (...parts) => path.join(ROOT, run, ...parts)
const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'))

const approved = read(path.join(ROOT, 'forge/requirements-261230-1357/acceptance-plan.json'))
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

const rows = fs.readFileSync(at('build-results.tsv'), 'utf8').trim().split('\n').map((l) => l.split('\t'))
fs.rmSync(at('evidence/receipts'), { recursive: true, force: true })
fs.mkdirSync(at('evidence/receipts'), { recursive: true })
const open = rows.filter((r) => r[4] === 'pass')
const work = async () => {
  for (let r = open.shift(); r; r = open.shift()) {
    const receipt = `evidence/receipts/${r[2]}.json`
    r[4] = (await verification.execute(ROOT, plan, r[0], r[2], `${run}/${receipt}`)).status
    r[5] = `evidence:${receipt}`
  }
}
Promise.all(Array.from({ length: 6 }, work)).then(() => {
  fs.writeFileSync(at('build-results.tsv'), rows.map((r) => r.join('\t')).join('\n') + '\n')
  const count = (s) => rows.filter((r) => r[4] === s).length
  console.log(`receipts: pass=${count('pass')} fail=${count('fail')} blocked=${count('blocked')} of ${rows.length}`)
})
