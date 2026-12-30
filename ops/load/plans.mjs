// NFR-3: every question of DATA.md uses its index, and a list of 100 rows takes as many questions as a list of 1.
// The app itself is asked, and PostgreSQL writes down the plan of every question the app sends (auto_explain).
// usage, after start.sh: node ops/load/plans.mjs <container of PostgreSQL>
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { setTimeout as wait } from 'node:timers/promises';
import { dayAfter, freeOf, headers, wish } from './players.mjs';

const base = 'http://localhost:8080';
const db = process.env.DATABASE_OWNER_URL ?? process.env.DATABASE_URL;
const container = process.argv[2];
const LARGE = 1000; // rows that a sequential scan may read
const TIMES = 12; // from the sixth time on PostgreSQL may use one plan for all values
const lines = [];
const test = (ok, ...names) => {
  names.forEach((name) => lines.push(`test ${name} ... ${ok ? 'ok' : 'FAILED'}`));
  if (!ok) process.exitCode = 1;
};
const sql = (text) => execFileSync('psql', [db, '-qAtX', '-v', 'ON_ERROR_STOP=1', '-c', text], { encoding: 'utf8' }).trim();

// The owner is signed in with a made-up cookie. The clock of the app stands at 5 PM on the first day of the coming ones.
const cookie = '__Host-session=made-up-for-the-load';
const today = sql('select max(play_day) - 30 from booking');
sql(`insert into session (staff_id, token_hash, signed_in_at, last_used_at)
  select id, sha256('made-up-for-the-load'), '${today} 17:00+08', '${today} 17:00+08' from staff where role = 'owner'`);

async function ask(path, body) {
  const more = { cookie, 'idempotency-key': crypto.randomUUID() };
  const answer = await fetch(base + path, { method: body ? 'POST' : 'GET', headers: { ...headers(base, 1), ...more }, body: body && JSON.stringify(body) });
  const text = await answer.text();
  if (!answer.ok) throw Object.assign(new Error(`${path}: ${answer.status} ${text.slice(0, 200)}`), { status: answer.status });
  return text.startsWith('{') ? JSON.parse(text) : text;
}

// ---- search answers within a second (the server's part of FR-27), before every plan is written down

const one = sql(`select b.code || '|' || b.mobile || '|' || p.reference_number || '|' || p.id from booking b join payment p on p.booking_id = b.id
  where b.play_day = date '${today}' - 30 and b.mobile is not null and p.reference_number is not null order by b.code limit 1`);
const [code, mobile, reference, payment] = one.split('|');
const often = sql('select name from booking group by name having count(*) > 200 order by name limit 1');
const rare = sql(`select name from booking group by name having count(*) = 1 order by name limit 1`);
const find = (q) => ask(`/api/staff/bookings?q=${encodeURIComponent(q)}`);
const needles = { code, mobile, reference, often, rare, 'part of a name': often.slice(-4), 'two letters': 'mi', 'one letter': 'A', 'last digits': mobile.slice(-4), nothing: 'Zzyzx' };
let slowest = 0;
for (const [what, q] of Object.entries(needles)) {
  const times = [];
  for (let n = 0; n < 5; n++) {
    const start = performance.now();
    await find(q);
    times.push(performance.now() - start);
  }
  slowest = Math.max(slowest, ...times);
  lines.push(`search by ${what}: ${times.map((t) => Math.round(t)).join(' ')} ms`);
}
lines.push(`searched ${sql('select count(*) from booking')} bookings, slowest answer ${Math.round(slowest)} ms`);
test(slowest <= 1000, 'nfr_3_search_within_a_second');

// ---- from here on the plan of every question of the app goes to the log of PostgreSQL

sql(`load 'auto_explain'`);
for (const [name, value] of Object.entries({ 'session_preload_libraries': 'auto_explain', 'auto_explain.log_min_duration': '0', 'auto_explain.log_analyze': 'on',
  'auto_explain.log_timing': 'off', 'auto_explain.log_format': 'json' }))
  sql(`load 'auto_explain'; alter role booking_app set ${name} = '${value}'`);
sql(`select pg_terminate_backend(pid) from pg_stat_activity where usename = 'booking_app'`);
await wait(1000);

const waiting = new Set(); // questions whose address another part of the app does not have yet
async function section(name, request) {
  for (let n = 0; n < TIMES; n++) {
    sql(`do $$ begin raise log 'SECTION ${name} ${n}'; end $$`);
    try {
      await request(n);
    } catch (e) {
      if (e.status !== 404) throw e;
      waiting.add(name);
      break;
    }
  }
  sql(`do $$ begin raise log 'SECTION between 0'; end $$`);
}
sql(`do $$ begin raise log 'SECTION jobs 0'; end $$`); // what the app asks while nobody does anything
await wait(5000);

const tomorrow = dayAfter(today, 1);
const free = freeOf(await ask(`/api/days/${dayAfter(today, 28)}`));
await section('day_one', () => ask(`/api/days/${dayAfter(today, 30)}`));
await section('day_many', () => ask(`/api/days/${tomorrow}`));
await section('day_full', () => ask(`/api/days/${today}`));
await section('hold', (n) => ask('/api/bookings', wish(n, free[n].court, [free[n].starts_at])));
await section('find_one', () => find(rare));
await section('find_many', () => find(often));
await section('find_code', () => find(code));
await section('find_mobile', () => find(mobile));
await section('find_reference', () => find(reference));
await section('find_day', () => ask(`/api/staff/bookings?day=${today}`));
await section('record', () => ask(`/api/staff/bookings/${code}`));
await section('payment', () => ask(`/api/staff/payments/${payment}`));
await section('desk_many', () => ask(`/api/staff/desk?day=${today}`));
await section('to_settle_many', () => ask('/api/staff/to-settle'));
await section('money', () => ask(`/api/staff/money/${dayAfter(today, -1)}`));

// The same lists with a single row left. Which rows go does not matter to the plans.
const rows = { many: { queue: sql(`select count(*) from booking where state = 'to_check'`), to_settle: sql('select count(*) from to_settle where closed_at is null') } };
sql(`update to_settle set closed_at = created_at, closed_by = 1, closed_how = 'other' where closed_at is null
  and id <> (select id from to_settle where closed_at is null order by created_at limit 1)`);
sql(`update booking set state = 'confirmed' where state = 'to_check' and id <> (select id from booking where state = 'to_check' order by proof_at limit 1)`);
await section('desk_one', () => ask(`/api/staff/desk?day=${today}`));
await section('to_settle_one', () => ask('/api/staff/to-settle'));
await wait(1000);

// ---- what PostgreSQL wrote down

const log = execFileSync('sh', ['-c', 'docker logs "$1" 2>&1', 'sh', container], { encoding: 'utf8', maxBuffer: 2 ** 30 });
const asked = []; // { section, n, query, plan }
let now = { section: 'before', n: '0' };
for (const [, name, n, plan] of log.matchAll(/LOG: {2}SECTION (\w+) (\d+)|LOG: {2}duration: [\d.]+ ms {2}plan:\n((?:\t.*\n)+)/g)) {
  if (name) now = { section: name, n };
  else {
    const { 'Query Text': query, Plan } = JSON.parse(plan);
    asked.push({ ...now, query, plan: Plan });
  }
}
const nodes = (plan) => [plan, ...(plan.Plans ?? []).flatMap(nodes)];
const readAll = (n) => /Seq Scan/.test(n['Node Type']) && (n['Actual Rows'] + (n['Rows Removed by Filter'] ?? 0)) * n['Actual Loops'] >= LARGE;
const jobs = new Set(asked.filter((a) => a.section === 'jobs').map((a) => a.query));
const of = (name) => asked.filter((a) => a.section === name && !jobs.has(a.query));

mkdirSync('results/plans', { recursive: true });
for (const name of new Set(asked.map((a) => a.section))) {
  // One plan of each kind is enough to look at.
  const kinds = new Map(asked.filter((a) => a.section === name).map((a) => [a.query + nodes(a.plan).map((n) => n['Node Type'] + n['Index Name']), a]));
  writeFileSync(`results/plans/${name}.json`, JSON.stringify([...kinds.values()].map((a) => ({ Query: a.query, Plan: a.plan })), null, 1));
}

// Which request asks the question that DATA.md names beside each index.
// ponytail: number and day of a document, emails, the log and deletion follow when their addresses are merged
const PROOF = {
  court_hour_pk: ['day_many', 'day_full', 'hold'],
  booking_to_check: ['desk_many'],
  booking_held: ['hold'],
  booking_code_key: ['find_code', 'record'],
  booking_mobile: ['find_mobile'],
  booking_name: ['find_many', 'find_one'],
  booking_play_day: ['find_day'],
  payment_reference: ['find_reference', 'payment'],
  payment_picture: ['payment'],
  payment_similar: ['payment'],
  payment_day: ['money'],
  to_settle_open: ['to_settle_many'],
  log_booking: ['record'],
};
for (const [index, sections] of Object.entries(PROOF)) {
  const row = index.replace(/_key$/, '');
  for (const name of sections) {
    if (waiting.has(name)) {
      lines.push(`waits: ${row} in ${name}, its address is not there yet`);
      continue;
    }
    const all = of(name);
    const uses = all.some((a) => nodes(a.plan).some((n) => (n['Index Name'] ?? '').startsWith(index)));
    const scans = all.filter((a) => nodes(a.plan).some(readAll));
    if (!uses) lines.push(`${name} does not use ${index}`);
    scans.forEach((a) => lines.push(`${name} reads a whole table: ${a.query.replace(/\s+/g, ' ').slice(0, 300)}`));
    test(uses && !scans.length, `data_hot_paths_indexed_${row}_in_${name}`, `nfr_3_index_${row}_in_${name}`);
  }
}
const inDataMd = [...readFileSync('DATA.md', 'utf8').matchAll(/^ {4}(\w+): \{ columns: /gm)].map((m) => m[1]);
lines.push(`without a question so far: ${inDataMd.filter((i) => !PROOF[i] && !PROOF[`${i}_key`]).join(', ') || 'none'}`);

// A job of the worker may fall into one of the twelve, so the smallest number counts.
const count = (name) => Math.min(...Array.from({ length: TIMES }, (_, n) => of(name).filter((a) => a.n === String(n)).length));
for (const [list, few, many, size] of [
  ['day_view', 'day_one', 'day_many', `1 and ${sql(`select count(*) from court_hour where starts_at >= '${tomorrow} 00:00+08' and starts_at < '${tomorrow} 24:00+08'`)} hours`],
  ['queue', 'desk_one', 'desk_many', `1 and ${rows.many.queue} payments`],
  ['search', 'find_one', 'find_many', `1 and ${sql(`select count(*) from booking where name = '${often}'`)} bookings`],
  ['to_settle', 'to_settle_one', 'to_settle_many', `1 and ${rows.many.to_settle} entries`],
]) {
  if (waiting.has(many)) lines.push(`waits: ${list}, its address is not there yet`);
  else {
    lines.push(`${list}: ${count(few)} and ${count(many)} questions for ${size}`);
    test(count(few) > 0 && count(few) === count(many), `data_hot_paths_indexed_same_questions_${list}`, `nfr_3_same_questions_${list}`);
  }
}
lines.push(`day view without a free hour: ${count('day_full')} questions, one more for all the days after it`);
for (const query of jobs) {
  const worst = asked.filter((a) => a.query === query && nodes(a.plan).some(readAll));
  if (worst.length) lines.push(`a job reads a whole table: ${query.replace(/\s+/g, ' ').slice(0, 200)}`);
}
writeFileSync('results/plans.txt', `${lines.join('\n')}\n`);
console.log(lines.join('\n'));
