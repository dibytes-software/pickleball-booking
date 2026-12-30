// Stops a database change that would break the version before it, or lock a table people are using.
// A line "-- contract-step: <release that stopped using it>" right before the statement lets it through on purpose.
// usage: node ops/migration-check.mjs migrations
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const rules = {
  'drop-table': /^drop table\b/,
  truncate: /^truncate\b/,
  'delete-everything': /^delete from (?!.*\bwhere\b)/,
  'index-blocks-writes': /^(create (unique )?index|drop index) (?!concurrently\b)/,
  'drop-column': /^alter table .*\bdrop (?!constraint\b|default\b|not null\b|identity\b|expression\b)/,
  rename: /^alter (table|view|function|type) .*\brename (?!constraint\b)/,
  'change-type': /^alter table .*\balter (column )?\S+ (set data )?type\b/,
  'not-null-on-old-rows': /^alter table .*\badd (?!constraint\b|check\b)(?!.*\bdefault\b)(?!.*\bgenerated\b).*\bnot null\b/,
  'set-not-null': /^alter table .*\bset not null\b/,
  'constraint-checked-under-lock': /^alter table .*\badd (constraint \S+ )?(check|foreign key)\b(?!.*\bnot valid\b)/,
  'unique-built-under-lock': /^alter table .*\badd (constraint \S+ )?(unique|primary key) ?\(/,
};

// Bodies of functions and texts are blanked first, so that a ";" or a word inside them counts for nothing.
const statements = (sql) =>
  sql
    .replace(/(\$\w*\$)[\s\S]*?\1/g, "''")
    .split('\n')
    .map((line) => (/^\s*--\s*contract-step:\s*\S/.test(line) ? '\u0001' : line.replace(/--.*$/, '')))
    .join('\n')
    .replace(/'(?:[^']|'')*'/g, "''")
    .split(';')
    .map((s) => s.replace(/\s+/g, ' ').trim().toLowerCase())
    .filter((s) => s.replace('\u0001', ''));

let unsafe = 0;
const dir = process.argv[2];
for (const file of readdirSync(dir).filter((f) => f.endsWith('.sql')).sort())
  for (const statement of statements(readFileSync(join(dir, file), 'utf8'))) {
    if (statement.startsWith('\u0001')) continue;
    for (const [name, pattern] of Object.entries(rules))
      if (pattern.test(statement)) {
        unsafe += 1;
        console.error(`${file} [${name}]: ${statement.slice(0, 120)}`);
      }
  }
console.log(`${unsafe} unsafe`);
process.exitCode = unsafe ? 1 : 0;
