// ci.yml runs on every change and every week. Its job "green" waits for every other job, and the rules of main and the job
// that moves the branch "test-copy" forward wait for "green".
// usage: node ops/test/workflow.mjs [another file than ci.yml]
import { readdirSync, readFileSync } from 'node:fs';

const text = readFileSync(process.argv[2] ?? '.github/workflows/ci.yml', 'utf8');
const jobs = [...text.slice(text.indexOf('\njobs:')).matchAll(/^ {2}([\w-]+):\s*$/gm)].map((m) => m[1]);
const last = text.slice(text.indexOf('\n  test-copy:'));
const green = text.slice(text.indexOf('\n  green:'), text.indexOf('\n  test-copy:'));
const needs = /^ {4}needs: \[([^\]]*)\]/m.exec(green)?.[1].split(',').map((s) => s.trim()) ?? [];
// A job that starts after it, such as cleaning up, is not a check.
const after = (job) => /^ {4}needs: (green|test-copy)$/m.test(text.slice(text.indexOf(`\n  ${job}:\n`)).split('\n', 3)[2]);
const forgotten = jobs.filter((job) => job !== 'green' && !needs.includes(job) && !after(job));
if (!needs.length || forgotten.length || !after('test-copy')) {
  console.error(`"green" does not wait for: ${forgotten.join(', ') || 'anything'}. Add it to "needs".`);
  process.exitCode = 1;
}
// GitHub takes a required check that was left out for a green one.
if (!/^ {4}if: always\(\)$/m.test(green)) {
  console.error('"green" has to run also when a job before it has failed');
  process.exitCode = 1;
}
// Every branch and every path, and once a week for flaws that became known since.
const start = text.slice(text.indexOf('\non:'), text.indexOf('\njobs:'));
if (!/^ {2}push:\s*$/m.test(start) || !/^ {2}schedule: \[\{ cron: '\d+ \d+ \* \* \d' \}\]/m.test(start) || /paths|branches/.test(start)) {
  console.error('ci.yml has to run on every push and once a week');
  process.exitCode = 1;
}
// "if: always()" at the end, or "continue-on-error" at any job or step, would let something red through.
if (/if:.*(always|failure|cancelled)\(\)/.test(last) || /^\s*(- )?continue-on-error/m.test(text)) {
  console.error('test-copy must not run after a job that failed');
  process.exitCode = 1;
}
// GitHub checks no commit that a workflow pushed. So release.yml starts ci.yml for the commit of a version, and "Put live"
// takes the version only when that run also brings it to the test copy.
if (!last.includes("github.event_name != 'schedule'")) {
  console.error('a version would never reach the test copy');
  process.exitCode = 1;
}
// Outside actions are pinned by commit, in every workflow.
const others = readdirSync('.github/workflows').map((file) => readFileSync(`.github/workflows/${file}`, 'utf8'));
for (const [, action] of [text, ...others].join('\n').matchAll(/uses:\s*(\S+)/g))
  if (!/@[0-9a-f]{40}$/.test(action)) {
    console.error(`${action} is not pinned by commit`);
    process.exitCode = 1;
  }
