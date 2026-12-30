// Stops a package with a licence outside the list. usage: node ops/npm-licences.mjs package-lock.json
import { readFileSync } from 'node:fs';

// None of these ever forces the owner to publish code (A-80).
const allowed = new Set([
  '0BSD', 'Apache-2.0', 'BlueOak-1.0.0', 'BSD-2-Clause', 'BSD-3-Clause', 'CC0-1.0', 'ISC', 'MIT', 'MIT-0',
  'OFL-1.1', 'Python-2.0', 'Unlicense', 'Zlib',
]);
// Only used while building, never sent to a visitor. MPL-2.0 asks for changes to its own files, and we change none.
const allowedWhileBuilding = new Set([...allowed, 'MPL-2.0', 'CC-BY-4.0']);

// "(MIT OR GPL-3.0)" is fine if one side is, "MIT AND ISC" only if both are.
const fits = (licence, list) =>
  licence.replace(/[()]/g, '').split(' OR ').some((side) => side.split(' AND ').every((one) => list.has(one.trim())));

const bad = Object.entries(JSON.parse(readFileSync(process.argv[2], 'utf8')).packages)
  .filter(([path, p]) => path.includes('node_modules/') && !p.link)
  .filter(([, p]) => !fits(String(p.license ?? 'unknown'), p.dev || p.devOptional ? allowedWhileBuilding : allowed));
for (const [path, p] of bad) console.error(`${path.split('node_modules/').pop()} ${p.version}: ${p.license ?? 'no licence given'}`);
process.exitCode = bad.length ? 1 : 0;
