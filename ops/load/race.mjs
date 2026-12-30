// 64 players want the same court hour at the same moment, over HTTP. One gets it, 63 hear that it is taken.
// usage: node ops/load/race.mjs <address> [its host again]    ROUNDS=100, DATABASE_OWNER_URL to look into the tables too
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dayAfter, freeOf, headers, ownAddress, wish } from './players.mjs';

const base = ownAddress(process.argv[2], process.argv[3]);
const rounds = Number(process.env.ROUNDS ?? 100);
const PLAYERS = 64;
const lines = [];
const test = (name, ok) => {
  lines.push(`test data_no_lost_update_${name} ... ${ok ? 'ok' : 'FAILED'}`);
  if (!ok) process.exitCode = 1;
};
const get = async (path, more) => (await fetch(base + path, { headers: { ...headers(base, 1), ...more } })).json();

const lastDay = (await get('/api/venue')).last_day;
const hours = [];
for (let back = 0; hours.length < rounds && back < 25; back++) hours.push(...freeOf(await get(`/api/days/${dayAfter(lastDay, -back)}`)));
if (hours.length < rounds) throw new Error(`only ${hours.length} free hours for ${rounds} rounds`);

const won = [];
const wrong = [];
const times = [];
for (let round = 0; round < rounds; round++) {
  const { starts_at, court } = hours[round];
  // Everybody is connected before it starts, so that all 64 requests leave together.
  await Promise.all(Array.from({ length: PLAYERS }, () => fetch(`${base}/healthz`).then((r) => r.arrayBuffer())));
  const start = performance.now();
  const answers = await Promise.all(
    Array.from({ length: PLAYERS }, async (_, n) => {
      const player = 1000 + round * PLAYERS + n;
      const answer = await fetch(`${base}/api/bookings`, {
        method: 'POST',
        headers: { ...headers(base, player), 'idempotency-key': crypto.randomUUID() },
        body: JSON.stringify(wish(player, court, [starts_at])),
      });
      return { status: answer.status, body: await answer.json() };
    }),
  );
  times.push(performance.now() - start);
  const winners = answers.filter((a) => a.status === 200);
  const others = answers.filter((a) => a.status === 409 && a.body.code === 'taken');
  if (winners.length !== 1 || others.length !== PLAYERS - 1)
    wrong.push(`round ${round}: ${answers.map((a) => `${a.status} ${a.body.code ?? 'held'}`).sort().join(', ')}`);
  won.push(...winners.map((w) => ({ ...hours[round], link: w.body.link.split('#')[1] })));
}
times.sort((a, b) => a - b);
const middle = Math.round(times[rounds >> 1]);
lines.push(`${rounds} rounds of ${PLAYERS}: all answers after ${middle} ms (middle round), ${Math.round(times.at(-1))} ms (slowest)`, ...wrong);
test(`one_of_64_gets_the_hour_in_${rounds}_rounds`, !wrong.length && won.length === rounds);

// Each winner still has the hour, and nobody else is offered it.
const kept = await Promise.all(won.map((w) => get('/api/booking', { authorization: `Booking ${w.link}` })));
const views = await Promise.all([...new Set(won.map((w) => w.day))].map((day) => get(`/api/days/${day}`)));
const free = views.flatMap(freeOf);
const lost = won.filter((w, n) => kept[n].state !== 'held' || free.some((f) => f.starts_at === w.starts_at && f.court === w.court));
test('no_hold_is_lost', won.length === rounds && !lost.length);

if (process.env.DATABASE_OWNER_URL) {
  const ask = (sql) => execFileSync('psql', [process.env.DATABASE_OWNER_URL, '-qAtXc', sql], { encoding: 'utf8' }).trim();
  const twice = ask(`select count(*) from (select from booking b join booking_line l on l.booking_id = b.id
    where b.state in ('held', 'to_check', 'confirmed') group by l.starts_at, l.court_id having count(*) > 1) x`);
  test('no_hour_has_two_bookings', twice === '0');
  // Nothing is left of the 63 others: as many bookings, lines and hours as rounds.
  const left = ask(`select count(*), count(l.*), count(h.*) from booking b left join booking_line l on l.booking_id = b.id
    left join court_hour h on h.booking_id = b.id where b.name = 'Ana Load'`);
  test('nothing_is_left_of_the_others', left === `${rounds}|${rounds}|${rounds}`);
}
mkdirSync('results', { recursive: true });
writeFileSync('results/race.txt', `${lines.join('\n')}\n`);
console.log(lines.join('\n'));
