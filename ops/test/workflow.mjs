// The job that moves the branch "test-copy" forward has to wait for every other job of ci.yml. usage: node ops/test/workflow.mjs
import { readFileSync } from 'node:fs';

const text = readFileSync('.github/workflows/ci.yml', 'utf8');
const jobs = [...text.slice(text.indexOf('\njobs:')).matchAll(/^ {2}([\w-]+):\s*$/gm)].map((m) => m[1]);
const last = text.slice(text.indexOf('\n  test-copy:'));
const needs = /^ {4}needs: \[([^\]]*)\]/m.exec(last)?.[1].split(',').map((s) => s.trim()) ?? [];
// A job that starts after it, such as cleaning up, is not a check.
const after = (job) => text.includes(`\n  ${job}:\n    needs: test-copy\n`);
const forgotten = jobs.filter((job) => job !== 'test-copy' && !needs.includes(job) && !after(job));
if (!needs.length || forgotten.length) {
  console.error(`test-copy does not wait for: ${forgotten.join(', ') || 'anything'}. Add it to "needs".`);
  process.exitCode = 1;
}
// "if: always()" or "continue-on-error" would let a red job through.
if (/if:.*(always|failure|cancelled)\(\)/.test(last) || /^ {4}continue-on-error/m.test(text)) {
  console.error('test-copy must not run after a job that failed');
  process.exitCode = 1;
}
// Outside actions are pinned by commit.
for (const [, action] of text.matchAll(/uses:\s*(\S+)/g))
  if (!/@[0-9a-f]{40}$/.test(action)) {
    console.error(`${action} is not pinned by commit`);
    process.exitCode = 1;
  }
