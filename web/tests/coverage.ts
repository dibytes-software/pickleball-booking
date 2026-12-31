// Which lines of src/ the browser tests ran. usage: COVERAGE=<folder> node tests/coverage.ts <at least so many percent>
// The harness has filled the folder; dist/ has to be the build with source maps that the tests looked at.
import { globSync, readdirSync, readFileSync } from 'node:fs'
import { CoverageReport } from 'monocart-coverage-reports'

const folder = process.env.COVERAGE ?? ''
const least = Number(process.argv[2])
const read = (name: string) => readFileSync(name, 'utf8')

const report = new CoverageReport({
  logging: 'error',
  outputDir: `${folder}/report`,
  reports: [['console-details', { metrics: ['lines', 'functions'] }]],
  sourceFilter: (name: string) => /^(.*\/)?src\/.+\.tsx?$/.test(name) && !name.includes('node_modules'),
})
for (const test of readdirSync(folder).filter((name) => name.endsWith('.json'))) {
  const ran = JSON.parse(read(`${folder}/${test}`)) as { url: string; functions: [] }[]
  const ours = ran.filter(({ url }) => url.startsWith('/assets/'))
  await report.add(ours.map((one) => ({ ...one, source: read(`dist${one.url}`), sourceMap: JSON.parse(read(`dist${one.url}.map`)) })))
}
const done = await report.generate()

// A file that no test loaded is in no report, so it would count for nothing instead of for zero.
const seen = done?.files.map((file) => file.sourcePath) ?? []
const missing = globSync('src/**/*.{ts,tsx}').map((name) => name.replaceAll('\\', '/')).filter((name) => !name.includes('.test.') && !seen.some((path) => path.endsWith(name)))
console.log(`files that no test loaded: ${missing.join(', ') || 'none'}`)

const lines = Number(done?.summary.lines.pct)
console.log(`lines: ${lines} of 100, at least ${least}`)
if (!(lines >= least)) process.exitCode = 1
