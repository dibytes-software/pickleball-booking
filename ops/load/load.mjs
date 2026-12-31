// NFR-1 and NFR-2: 40 requests a second for free courts and prices plus 20 holds a minute, at a steady rate whether or
// not earlier ones were answered. Started by run.sh with k6.
import { sleep } from 'k6';
import http from 'k6/http';
import { Counter } from 'k6/metrics';
import { dayAfter, freeOf, headers, ownAddress, wish } from './players.mjs';

const base = ownAddress(__ENV.ADDRESS, __ENV.HOST_AGAIN);
const minutes = Number(__ENV.MINUTES || 10);
const held = new Counter('holds_made');
const steady = (exec, rate, timeUnit, preAllocatedVUs) => ({
  executor: 'constant-arrival-rate',
  exec,
  rate,
  timeUnit,
  duration: `${minutes * 60}s`,
  preAllocatedVUs,
  maxVUs: preAllocatedVUs * 4,
  gracefulStop: '90s',
});
const scenarios = { look: steady('look', 40, '1s', 50), hold: steady('hold', 20, '1m', 40) };
export const options = {
  discardResponseBodies: true,
  scenarios,
  // The limits of the requirement. They are never changed to make a run pass.
  thresholds: {
    http_req_duration: ['p(50)<=100', 'p(95)<=300', 'p(99)<=1000'],
    http_req_failed: ['rate<=0.001'],
    http_reqs: ['count>=1000'],
    dropped_iterations: ['count==0'],
    holds_made: [`count>=${20 * minutes}`],
    'iterations{scenario:look}': [`count>=${40 * 60 * minutes}`],
    // No limit of their own, but listed one by one.
    'http_req_duration{name:day}': [],
    'http_req_duration{name:venue}': [],
    'http_req_duration{name:quote}': [],
    'http_req_duration{name:hold}': [],
    'http_req_duration{name:booking}': [],
  },
  summaryTrendStats: ['min', 'avg', 'med', 'p(50)', 'p(95)', 'p(99)', 'max'],
};

export const setup = () => http.get(`${base}/api/venue`, { responseType: 'text', headers: headers(base, 1) }).json('last_day');

// As a browser does it, answers come compressed, which is work for the server.
const params = (name, player, more) => ({ headers: { ...headers(base, player), 'accept-encoding': 'gzip, br' }, tags: { name }, ...more });
const day = (date, player, more) => http.get(`${base}/api/days/${date}`, params('day', player, more));
const quote = (hours, player) => http.post(`${base}/api/quote`, JSON.stringify({ hours, discount: null }), params('quote', player));

/** Half of all look at today, a third at the coming week, the others further ahead. */
function wishedDay() {
  const luck = Math.random();
  return luck < 0.5 ? 0 : luck < 0.8 ? 1 + Math.floor(Math.random() * 6) : 7 + Math.floor(Math.random() * 24);
}

/** One request of one of 200 people. An open page asks for its day again every 20 seconds, the venue is asked for once
 *  on arrival, and the price when hours are chosen. Pictures and scripts are left out, because they would only flatter. */
export function look(lastDay) {
  const person = 1 + Math.floor(Math.random() * 200);
  const today = dayAfter(lastDay, -30);
  const luck = Math.random();
  if (luck < 0.75) day(dayAfter(today, wishedDay()), person);
  else if (luck < 0.85) http.get(`${base}/api/venue`, params('venue', person));
  else {
    const date = dayAfter(today, 1 + Math.floor(Math.random() * 29));
    quote([`${date}T18:00:00+08:00`, `${date}T19:00:00+08:00`], person);
  }
}

/** Someone chooses an hour, asks for the price, holds it, and leaves the page with the payment details open for a minute. */
export function hold(lastDay) {
  const player = 1000 + __VU * 1000 + __ITER;
  for (let tries = 0; tries < 5; tries++) {
    const free = freeOf(day(dayAfter(lastDay, -Math.floor(Math.random() * 25)), player, { responseType: 'text' }).json());
    if (!free.length) continue;
    const { starts_at, court } = free[Math.floor(Math.random() * free.length)];
    quote([starts_at], player);
    const sent = params('hold', player, { responseType: 'text', responseCallback: http.expectedStatuses(200, 409) });
    sent.headers['idempotency-key'] = crypto.randomUUID();
    const answer = http.post(`${base}/api/bookings`, JSON.stringify(wish(player, court, [starts_at])), sent);
    if (answer.status === 409) continue; // someone was faster, which is a right answer
    if (answer.status !== 200) return;
    held.add(1);
    const page = params('booking', player);
    page.headers.authorization = `Booking ${answer.json('link').split('#')[1]}`;
    for (let n = 0; n < 12; n++) {
      sleep(5);
      http.get(`${base}/api/booking`, page);
    }
    return;
  }
}

export function handleSummary(data) {
  const run = __ENV.RUN || '1';
  const of = (metric, value) => data.metrics[metric]?.values[value];
  const kept = (...metrics) => metrics.every((m) => Object.values(data.metrics[m]?.thresholds ?? { none: { ok: false } }).every((t) => t.ok));
  const ms = (metric) => ['p(50)', 'p(95)', 'p(99)', 'max'].map((p) => `${p} ${of(metric, p)?.toFixed(1)}`).join('  ');
  const whole = kept('dropped_iterations', 'iterations{scenario:look}', 'holds_made');
  const quick = kept('http_req_duration', 'http_req_failed', 'http_reqs');
  // Only the full ten minutes prove the requirement.
  const lines = Object.entries({ nfr_1: whole, data_workload_pinned: whole, nfr_2: quick, data_slo_open_load: quick && whole })
    .map(([row, ok]) => `test ${minutes < 10 ? 'short_' : ''}${row}_run_${run} ... ${ok ? 'ok' : 'FAILED'}\n`)
    .join('');
  const numbers = `run ${run}, ${minutes} minutes, milliseconds: ${ms('http_req_duration')}
requests ${of('http_reqs', 'count')}, failed ${of('http_req_failed', 'rate')}, dropped ${of('dropped_iterations', 'count')}, holds ${of('holds_made', 'count')}
${['day', 'venue', 'quote', 'hold', 'booking'].map((n) => `  ${n.padEnd(8)}${ms(`http_req_duration{name:${n}}`)}`).join('\n')}
`;
  // k6 does not hand over the scenarios and empties them in `options`, but they tell a steady rate from one that waits
  // for answers.
  const all = JSON.stringify({ ...data, options: { ...data.options, scenarios } });
  return { stdout: numbers + lines, 'results/load.txt': numbers + lines, [`results/k6-run-${run}.json`]: all };
}
