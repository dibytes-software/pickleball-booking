// NFR-3: every question of DATA.md uses its index, and a list of 100 rows takes as many questions as a list of 1.
// NFR-9: the emails and invoice files of the payments that are approved here are ready within a minute.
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
process.on('exit', () => {
  mkdirSync('results', { recursive: true });
  const once = [...new Set(lines)].join('\n');
  writeFileSync('results/plans.txt', `${once}\n`);
  console.log(once);
});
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
  if (!answer.ok) throw new Error(`${path}: ${answer.status} ${text.slice(0, 200)}`);
  return text.startsWith('{') ? JSON.parse(text) : text;
}

// ---- search answers within a second (the server's part of FR-27), before every plan is written down

const one = sql(`select b.code || '|' || b.mobile || '|' || p.reference_number || '|' || p.id from booking b join payment p on p.booking_id = b.id
  where b.play_day = date '${today}' - 30 and b.mobile is not null and p.reference_number is not null order by b.code limit 1`);
const [code, mobile, reference, payment] = one.split('|');
const often = sql('select name from booking group by name having count(*) > 200 order by name limit 1');
const rare = 'Leo Zyxwvu'; // a name that nobody else has
sql(`update booking set name = '${rare}' where code = '${code}'`);
const find = (q) => ask('/api/staff/bookings/find', { q });
const needles = { code, mobile, reference, often, rare, 'part of a name': often.slice(-4), 'two letters': 'mi', 'one letter': 'A', 'last digits': mobile.slice(-4), nothing: 'Zzyzx' };
async function timed(what, request) {
  const times = [];
  for (let n = 0; n < 5; n++) {
    const start = performance.now();
    await request();
    times.push(performance.now() - start);
  }
  lines.push(`${what}: ${times.map((t) => Math.round(t)).join(' ')} ms`);
  return Math.max(...times);
}
let slowest = 0;
for (const [what, q] of Object.entries(needles)) slowest = Math.max(slowest, await timed(`search by ${what}`, () => find(q)));
// The picture is compared with every one of the same method and amount, so the most common amount takes longest.
const [common, pictures] = sql(`select max(id::text) || '|' || count(*) - 1 from payment where picture_print is not null
  group by method, amount_due order by count(*) desc limit 1`).split('|');
await timed(`one payment, its picture compared with ${pictures} others`, () => ask(`/api/staff/payments/${common}`));
const queue = sql(`select p.id || '|' || p.amount_due from booking b join payment p on p.booking_id = b.id where b.state = 'to_check'
  and p.purpose = 'booking' order by b.proof_at limit ${TIMES + 5}`).split('\n').map((line) => line.split('|'));
const approve = () => {
  const [id, due] = queue.pop();
  return ask(`/api/staff/payments/${id}/approve`, { amount_arrived: due });
};
await timed('approving a payment', approve);
const regular = sql(`select email from booking where code = '${code}'`);
await timed(`everything about a player with ${sql(`select count(*) from booking where mobile = '${mobile}'`)} bookings`, () => ask('/api/staff/privacy/find', { email: regular, mobile }));
lines.push(`searched ${sql('select count(*) from booking')} bookings, slowest answer ${Math.round(slowest)} ms`);
test(slowest <= 1000, 'nfr_3_search_within_a_second');

// ---- from here on the plan of every question of the app goes to the log of PostgreSQL

const before = sql(`select max(issued_at) + interval '1 second' from sales_document`); // the restart below may hold up what belongs to these

sql(`load 'auto_explain'`);
for (const [name, value] of Object.entries({ 'session_preload_libraries': 'auto_explain', 'auto_explain.log_min_duration': '0', 'auto_explain.log_analyze': 'on',
  // Without the last one a new invoice file stands in the log as text, and Docker cuts an entry above 64 KB into pieces.
  'auto_explain.log_timing': 'off', 'auto_explain.log_format': 'json', 'auto_explain.log_parameter_max_length': '100' }))
  sql(`load 'auto_explain'; alter role booking_app set ${name} = '${value}'`);
// The collector keeps the messages of several connections apart. Without it PostgreSQL writes one above 64 KB, such as
// the question that saves a PDF, in two pieces, and the message of another connection can land in between.
sql('alter system set logging_collector = on');
sql(`alter system set log_destination = 'jsonlog'`);
execFileSync('docker', ['restart', container]);
for (let tries = 1; ; tries++) {
  await wait(500);
  try {
    sql('select 1');
    break;
  } catch (e) {
    if (tries === 60) throw e;
  }
}

async function section(name, request) {
  for (let n = 0; n < TIMES; n++) {
    sql(`do $$ begin raise log 'SECTION ${name} ${n}'; end $$`);
    await request(n);
  }
  sql(`do $$ begin raise log 'SECTION between 0'; end $$`);
}
const tomorrow = dayAfter(today, 1);
const free = freeOf(await ask(`/api/days/${dayAfter(today, 28)}`));
await section('jobs', () => wait(500)); // what the app asks while nobody does anything: 6 seconds
await section('day_one', () => ask(`/api/days/${dayAfter(today, 30)}`));
await section('day_many', () => ask(`/api/days/${tomorrow}`));
await section('day_full', () => ask(`/api/days/${today}`));
await section('hold', (n) => ask('/api/bookings', wish(n, free[n].court, [free[n].starts_at])));
await section('find_one', () => find(rare));
await section('find_many', () => find(often));
await section('find_code', () => find(code));
await section('find_mobile', () => find(mobile));
await section('find_reference', () => find(reference));
await section('find_day', () => ask('/api/staff/bookings/find', { day: today }));
await section('record', () => ask(`/api/staff/bookings/${code}`));
await section('payment', () => ask(`/api/staff/payments/${payment}`));
await section('approve', approve);
await section('emails', () => wait(500)); // those of the approvals leave: 6 seconds
await section('desk_many', () => ask(`/api/staff/desk?day=${today}`));
await section('to_settle_many', () => ask('/api/staff/to-settle'));
await section('money', () => ask(`/api/staff/money/${dayAfter(today, -1)}`));
// Two days before the first sale get 1 and 100 copies of an invoice, so that only the length of the list differs.
const first = sql('select min(issued_on) from sales_document');
const [dayOfOne, dayOfMany] = [dayAfter(first, -2), dayAfter(first, -1)];
sql(`insert into sales_document select (jsonb_populate_record(d, jsonb_build_object('id', gen_random_uuid(), 'number', 900000 + n,
    'issued_on', date '${first}' - case n when 0 then 2 else 1 end))).*
    from sales_document d, generate_series(0, 100) n where d.number = 1 and d.kind = 'invoice';
  insert into document_file select id, 'x', sha256('x'), issued_at from sales_document where number >= 900000`);
await section('sales_one', () => ask(`/api/staff/downloads/sales.csv?from=${dayOfOne}&to=${dayOfOne}`));
await section('sales_many', () => ask(`/api/staff/downloads/sales.csv?from=${dayOfMany}&to=${dayOfMany}`));
await section('log', () => ask(`/api/staff/log?from=${dayAfter(today, -900)}&to=${dayAfter(today, -900)}`));
await section('person', () => ask('/api/staff/privacy/find', { email: regular, mobile }));

// The same lists with a single row left. Which rows go does not matter to the plans.
const long = { queue: sql(`select count(*) from booking where state = 'to_check'`), to_settle: sql('select count(*) from to_settle where closed_at is null') };
sql(`update to_settle set closed_at = created_at, closed_by = 1, closed_how = 'other', note = 'settled by hand' where closed_at is null
  and id <> (select id from to_settle where closed_at is null order by created_at limit 1)`);
sql(`update booking set state = 'confirmed' where state = 'to_check' and id <> (select id from booking where state = 'to_check' order by proof_at limit 1)`);
await section('desk_one', () => ask(`/api/staff/desk?day=${today}`));
await section('to_settle_one', () => ask('/api/staff/to-settle'));
await wait(1000);

// How far the emails and files of the approvals above were behind. One that is still missing is behind for ever.
const [made, behind, late] = sql(`select count(*) || '|' || extract(epoch from max(behind)) || '|' ||
    coalesce(string_agg(what, ', ') filter (where behind > interval '1 minute'), 'none') from (
    select 'email ' || kind || ' ' || state as what, coalesce(sent_at, 'infinity') - created_at as behind from email where created_at > '${before}'
    union all select 'file', coalesce(f.made_at, 'infinity') - d.issued_at from sales_document d
      left join document_file f on f.document_id = d.id where d.issued_at > '${before}') made`).split('|');
lines.push(`${made} emails and invoice files, the slowest was there after ${behind} s, later than a minute: ${late}`);
test(Number(made) >= 2 * TIMES && Number(behind) <= 60, 'data_derived_reconciles_emails_and_files_within_60_seconds');

// ---- what PostgreSQL wrote down

// One message a line, as JSON. A line that cannot be read stops everything here, so no plan is missing without a word.
const log = execFileSync('docker', ['exec', container, 'sh', '-c', 'cat "$PGDATA"/log/*.json'], { encoding: 'utf8', maxBuffer: 2 ** 30 });
const asked = []; // { section, n, query, plan }
let now = { section: 'before', n: '0' };
for (const line of log.trim().split('\n')) {
  const { message = '' } = JSON.parse(line);
  const [, name, n] = /^SECTION (\w+) (\d+)$/.exec(message) ?? [];
  if (name) now = { section: name, n };
  else if (message.startsWith('duration:')) {
    const { 'Query Text': query, Plan } = JSON.parse(message.slice(message.indexOf('\n')));
    asked.push({ ...now, query, plan: Plan });
  }
}
const nodes = (plan) => [plan, ...(plan.Plans ?? []).flatMap(nodes)];
const readAll = (n) => /Seq Scan/.test(n['Node Type']) && (n['Actual Rows'] + (n['Rows Removed by Filter'] ?? 0)) * n['Actual Loops'] >= LARGE;
const jobs = new Set(asked.filter((a) => a.section === 'jobs').map((a) => a.query));
const of = (name) => asked.filter((a) => a.section === name && (['jobs', 'emails'].includes(name) || !jobs.has(a.query)));

mkdirSync('results/plans', { recursive: true });
for (const name of new Set(asked.map((a) => a.section))) {
  // One plan of each kind is enough to look at.
  const kinds = new Map(asked.filter((a) => a.section === name).map((a) => [a.query + nodes(a.plan).map((n) => n['Node Type'] + n['Index Name']), a]));
  writeFileSync(`results/plans/${name}.json`, JSON.stringify([...kinds.values()].map((a) => ({ Query: a.query, Plan: a.plan })), null, 1));
}

// Which request asks the question that DATA.md names beside each index.
const PROOF = {
  court_hour_pk: ['day_many', 'day_full', 'hold'],
  booking_to_check: ['desk_many'],
  booking_held: ['hold'],
  booking_code_key: ['find_code', 'record'],
  booking_email: ['person'],
  booking_mobile: ['find_mobile', 'person'],
  booking_name: ['find_many', 'find_one'],
  booking_play_day: ['find_day'],
  payment_reference: ['find_reference', 'payment'],
  payment_picture: ['payment'],
  payment_similar: ['payment'],
  payment_day: ['money'],
  to_settle_open: ['to_settle_many'],
  email_due: ['jobs'],
  email_sent: ['emails'],
  email_address: ['person'],
  log_booking: ['record'],
  document_day: ['sales_many'],
  log_day: ['log'],
};
for (const [index, sections] of Object.entries(PROOF)) {
  const row = index.replace(/_key$/, '');
  for (const name of sections) {
    const all = of(name);
    const uses = all.some((a) => nodes(a.plan).some((n) => (n['Index Name'] ?? '').startsWith(index)));
    const scans = all.filter((a) => nodes(a.plan).some(readAll));
    if (!uses) lines.push(`${name} does not use ${index}`);
    scans.forEach((a) => lines.push(`${name} reads a whole table: ${a.query.replace(/\s+/g, ' ').slice(0, 300)}`));
    test(uses && !scans.length, `data_hot_paths_indexed_${row}_in_${name}`, `nfr_3_index_${row}_in_${name}`);
  }
}
// The next number comes from the one row of its series. The index on the number is only there to refuse a second one,
// which no plan shows.
let refused = 'accepted';
try {
  sql(`insert into sales_document select (jsonb_populate_record(d, jsonb_build_object('id', gen_random_uuid()))).* from sales_document d limit 1`);
} catch (e) {
  refused = String(e.stderr);
}
const scans = of('approve').filter((a) => nodes(a.plan).some(readAll));
scans.forEach((a) => lines.push(`approve reads a whole table: ${a.query.replace(/\s+/g, ' ').slice(0, 300)}`));
lines.push(`a second document with the same number: ${refused.split('\n')[0]}`);
const oneNumber = refused.includes('"document_number"') && of('approve').length > 0 && !scans.length;
test(oneNumber, 'data_hot_paths_indexed_document_number_in_approve', 'nfr_3_index_document_number_in_approve');

const inDataMd = [...readFileSync('DATA.md', 'utf8').matchAll(/^ {4}(\w+): \{ columns: /gm)].map((m) => m[1]);
const unasked = inDataMd.filter((i) => i !== 'document_number' && !PROOF[i] && !PROOF[`${i}_key`]);
lines.push(`${inDataMd.length} indexes in DATA.md, without a question here: ${unasked.join(', ') || 'none'}`);
test(inDataMd.length > 0 && !unasked.length, 'data_hot_paths_indexed_every_index_of_the_record_is_asked');

// A job of the worker may fall into one of the twelve, so the smallest number counts.
const count = (name) => Math.min(...Array.from({ length: TIMES }, (_, n) => of(name).filter((a) => a.n === String(n)).length));
// A day has 5 courts and 17 hours, so its view never has 100 rows. Every other list is measured with that many.
const hours = sql(`select count(*) from court_hour where starts_at >= '${tomorrow} 00:00+08' and starts_at < '${tomorrow} 24:00+08'`);
for (const [list, few, many, rows, what, least = 100] of [
  ['day_view', 'day_one', 'day_many', hours, 'hours', 50],
  ['queue', 'desk_one', 'desk_many', long.queue, 'payments'],
  ['search', 'find_one', 'find_many', sql(`select count(*) from booking where name = '${often}'`), 'bookings'],
  ['to_settle', 'to_settle_one', 'to_settle_many', long.to_settle, 'entries'],
  ['sales_list', 'sales_one', 'sales_many', 100, 'invoices'],
]) {
  lines.push(`${list}: ${count(few)} and ${count(many)} questions for 1 and ${rows} ${what}`);
  const same = count(few) > 0 && count(few) === count(many) && Number(rows) >= least;
  test(same, `data_hot_paths_indexed_same_questions_${list}`, `nfr_3_same_questions_${list}`);
}
lines.push(`day view without a free hour: ${count('day_full')} questions, one more for all the days after it`);
// The jobs that ran in those 6 seconds run all day long. Whatever they read, they read tens of thousands of times a day.
const greedy = asked.filter((a) => jobs.has(a.query) && nodes(a.plan).some(readAll));
greedy.forEach((a) => lines.push(`a job reads a whole table: ${a.query.replace(/\s+/g, ' ').slice(0, 300)}`));
test(jobs.size > 0 && !greedy.length, 'data_hot_paths_indexed_jobs', 'nfr_3_index_jobs');
