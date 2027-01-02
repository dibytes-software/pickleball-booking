-- Five years of a full venue, up to today and 30 days ahead: five times the "Expected volume in the first year" of
-- requirements.md. About 60 bookings, 130 emails and 200 log entries a day. Run it once, after
-- crates/server/src/testkit.sql, as the owner of the tables. Everything is invented: first names of the handbook with
-- family names made of syllables. Every rule of the tables is on while it runs; the log is chained by its own trigger.
-- "Now" is 5 PM today in Manila, the busiest moment. Tonight is full, 100 payments and 100 entries of To settle wait.
-- Papers and payment pictures have 64 bytes, because no list reads them: 0.6 GB in a minute. With REAL_FILES=1 (start.sh) a
-- paper has 34 KB, as crates/papers draws them, and a picture the 200 KB that are planned: 6.7 GB in two and a half
-- minutes. All have the same content, which makes nothing smaller: papers are stored as they are, and a picture is longer
-- than what gzip looks back.
set synchronous_commit = off;
set work_mem = '128MB';
set timezone = 'Asia/Manila';
select setseed(0.5) as seed \gset
create temp table filler as
  select picture, substr(picture, 1, 34000) as paper, sha256(substr(picture, 1, 34000)) as paper_hash
  from (select string_agg(sha512(n::text::bytea), ''::bytea order by n) as picture from generate_series(1, 1 + 3199 * :real_files) n) f;
select (now() at time zone 'Asia/Manila')::date as today \gset
select :'today'::date + time '17:00' as five_pm \gset

create function pg_temp.price(day date, hour int) returns numeric language sql immutable as
  $$ select case when hour is null then 0 when extract(isodow from day) > 5 then 450 when hour < 16 then 300 else 400 end $$;
create function pg_temp.id(kind text, i bigint) returns uuid language sql immutable as
  $$ select ('00000000-0000-7000-8000-' || kind || lpad(i::text, 11, '0'))::uuid $$;

-- ---- what was sold: 12 bookings for each court and day, two of its 17 hours stay free (7 AM and 2 PM)

create temp table chosen as
select day::date as day, court, hour, hours, (day::date + make_time(hour, 0, 0))::timestamptz as starts_at,
  (day::date + make_time(hour, 0, 0) + make_interval(hours => hours))::timestamptz as ends_at,
  random() as chance, random() as how, random() as person, random() as early, random() as extra, random() as paid
from generate_series(:'today'::date - 1825, :'today'::date + 30, interval '1 day') day, generate_series(1, 5) court,
  unnest(array[6, 8, 9, 11, 12, 13, 15, 16, 17, 18, 19, 21], array[1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 2, 2]) s(hour, hours);
-- The coming days are emptier the further away they are. The last one has a single hour.
delete from chosen where day = :'today'::date + 30 and (court, hour) <> (1, 6);
delete from chosen where day between :'today'::date + 1 and :'today'::date + 29
  and chance > 0.93 - 0.03 * (day - :'today'::date);

create temp table sold as
with all_of_them as (
  select *, true as has_court from chosen
  -- Rejected, refunded, or paid without a court; and holds that ran out, which are only kept for 30 days.
  union all select *, false from chosen
    where day < :'today'::date and (extra < 0.03 or (extra < 0.2 and day > :'today'::date - 29))
), timed as (
  select *, case when has_court and day < :'today'::date and how > 0.97 then 'paper' when has_court and day < :'today'::date and how > 0.8
      then 'counter' else 'online' end as channel,
    least(starts_at - interval '30 minutes' - early * early * interval '6 days',
      :'five_pm'::timestamptz - interval '40 minutes' - early * interval '1 day') as online_at
  from all_of_them
), ranked as (
  select *, count(*) filter (where has_court and starts_at > :'five_pm') over last_first as coming,
    count(*) filter (where not has_court and extra < 0.02) over last_first as lost
  from timed window last_first as (order by online_at desc, court, hour)
), stated as (
  select *, case
      when not has_court and extra >= 0.03 then 'ran_out' when not has_court and extra >= 0.02 then 'rejected'
      when not has_court then case when lost <= 100 then 'no_court' else 'refunded' end
      when starts_at > :'five_pm' and coming <= 10 then 'held' when starts_at > :'five_pm' and coming <= 130 then 'to_check'
      else 'confirmed' end as state,
    case when starts_at > :'five_pm' and coming <= 10 then :'five_pm'::timestamptz - coming * interval '1 minute'
      when starts_at > :'five_pm' and coming <= 130 then :'five_pm'::timestamptz - interval '5 minutes' - coming * interval '12 seconds'
      when channel = 'online' then online_at else starts_at + interval '2 minutes' end as made_at
  from ranked
), priced as (
  select *, row_number() over (order by made_at, court, hour, has_court) as i, 1 + (person * person * 4000)::int as who,
    pg_temp.price(day, hour) + pg_temp.price(day, case when hours = 2 then hour + 1 end) as listed,
    case when chance < 0.05 then 'senior' when chance < 0.07 then 'pwd' when chance < 0.08 then 'athlete' end as card
  from stated
), net as (select *, round(listed / 1.12, 2) as before_vat from priced)
select i, pg_temp.id('b', i) as booking, pg_temp.id('a', i) as payment, pg_temp.id('d', i) as paper, day, court, hour, hours, starts_at, ends_at,
  has_court, channel, state, made_at, who, listed, before_vat, card, discount,
  case when card is null then listed - before_vat when card = 'athlete' then round((before_vat - discount) * 0.12, 2) else 0 end as vat,
  before_vat - discount + case when card is null then listed - before_vat when card = 'athlete' then round((before_vat - discount) * 0.12, 2) else 0 end as total,
  case when channel <> 'online' and paid < 0.6 then 'cash' when paid < 0.8 then 'gcash' when paid < 0.94 then 'maya' else 'bank' end as method,
  case when channel = 'online' then made_at + interval '4 minutes' else made_at end as sent_at,
  case when channel = 'online' then made_at + interval '9 minutes' else made_at end as decided_at,
  (array['Ana', 'Ben', 'Mia', 'Carla', 'Leo', 'Ramon'])[1 + who % 6] || ' ' || initcap(syllable[1 + who / 6 % 8]
    || syllable[1 + who / 48 % 8] || syllable[1 + who / 384 % 8]) as name,
  -- What names a person privately goes 6 months after play. At the counter only some leave an address.
  day > :'today'::date - interval '6 months' and state <> 'ran_out' and (channel = 'online' or who % 2 = 0) as reachable,
  chance > 0.97 as company
from net, lateral (select case when card is null then 0 else round(before_vat * 0.2, 2) end as discount) d,
  (select array['ka', 'lo', 'mi', 'ru', 'ta', 've', 'no', 'si'] as syllable) s;
create unique index on sold (i);
analyze sold;

-- ---- the venue has its permit since the first day

update venue set certificate_number = 'AC_000_000000_000001', certificate_date = :'today'::date - 1900, permit_number = 'PERMIT-0001',
  permit_date = :'today'::date - 1890, invoices_since = :'today'::date - 1880;
update staff set created_at = :'today'::date - 1880, password_set_at = :'today'::date;

insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key, company_name, company_address,
    company_tin, discount_kind, discount_id_number, card_seen_at, court_id, starts_at, ends_at, play_day, listed, before_vat, discount, vat, total,
    made_at, made_by, hold_ends_at, proof_at, checked_in_at, checked_in_by, missed_at, missed_by, paper_number, paper_date)
  select booking, code, case when reachable then sha256(i::text::bytea) end, state, channel, name,
    case when reachable then 'p' || who || '@example.com' end, case when reachable then 'p' || who || '@example.com' end,
    case when reachable then '09' || digits end, case when reachable then '639' || digits end,
    case when company and card is null then 'Sample Company ' || who end, case when company and card is null then '2 Sample Street, Pasig City' end,
    case when company and card is null then '9876543210000' end, card, case when card is not null then 'ID-' || who end,
    case when card is not null and came then starts_at end, court, starts_at, ends_at, day, listed, before_vat, discount, vat, total, made_at,
    case when channel <> 'online' then 1 + i % 2 end, case when channel = 'online' then made_at + interval '15 minutes' end,
    case when channel = 'online' and state not in ('held', 'ran_out') then sent_at end,
    case when came and i % 20 > 0 then starts_at - interval '5 minutes' end, case when came and i % 20 > 0 then 1 + i % 2 end,
    case when came and i % 20 = 0 then ends_at end, case when came and i % 20 = 0 then 1 + i % 2 end,
    case when channel = 'paper' then 'P' || i end, case when channel = 'paper' then day end
  from sold, lateral (select state = 'confirmed' and starts_at < :'five_pm' as came, lpad((170000000 + who * 7919)::text, 9, '0') as digits,
      i * 104729123 % 387420489 as n, 'ACDEFGHJKMNPQRTVWXY23456789' as signs) x,
    lateral (select substr(signs, 1 + (n % 27)::int, 1) || substr(signs, 1 + (n / 27 % 27)::int, 1) || substr(signs, 1 + (n / 729 % 27)::int, 1)
      || '-' || substr(signs, 1 + (n / 19683 % 27)::int, 1) || substr(signs, 1 + (n / 531441 % 27)::int, 1)
      || substr(signs, 1 + (n / 14348907 % 27)::int, 1) as code) c
  order by i;
insert into booking_line (booking_id, starts_at, court_id, price)
  select booking, starts_at + make_interval(hours => h), court, pg_temp.price(day, hour + h) from sold, generate_series(0, hours - 1) h order by i, h;
insert into court_hour (starts_at, court_id, booking_id)
  select starts_at + make_interval(hours => h), court, booking from sold, generate_series(0, hours - 1) h where has_court order by 1, 2;

-- Every 30 days one court is closed for an hour that nobody books.
insert into block (id, court_ids, starts_at, ends_at, reason, made_at, made_by)
  select pg_temp.id('c', n), array[1], day + time '07:00', day + time '08:00', 'New net', day - 7, 3
  from generate_series(1, 60) n, lateral (select :'today'::date - n * 30 as day) d;
insert into court_hour (starts_at, court_id, block_id) select starts_at, 1, id from block;

insert into door_code (token, booking_id, made_at)
  select translate(encode(sha256(booking::text::bytea), 'base64'), '+/=', '-_'), booking, decided_at from sold where state in ('confirmed', 'no_court', 'refunded')
  order by i;

-- ---- money. A fingerprint has the size and the form of a real one: 128 x 277 cells as runs of 35, put together from pieces.
-- The first three quarters are alike, as on receipts of one wallet, so comparing two of them takes as long as it really does.

insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, amount_arrived, arrived_on, sent_at, file_hash, picture_print,
    decision, decided_by, decided_at, reject_reason, refunded_total)
  select payment, booking, method, case when method <> 'cash' then reference end, case when method <> 'cash' then reference end, total,
    case state when 'to_check' then null when 'rejected' then 0 else total end, sent_at::date, sent_at,
    case when channel = 'online' then sha256(payment::text::bytea) end,
    case when channel = 'online' then '\x000002d00000061680'::bytea || piece[257] || piece[1 + get_byte(h, 0) % 64] || piece[65 + get_byte(h, 1) % 64]
      || piece[129 + get_byte(h, 2) % 64] || piece[193 + get_byte(h, 3) % 64] end,
    case state when 'to_check' then null when 'rejected' then 'rejected' else 'approved' end, case when state <> 'to_check' then 1 + i % 2 end,
    case when state <> 'to_check' then decided_at end, case when state = 'rejected' then 'no_money' end, case when state = 'refunded' then total else 0 end
  from sold, lateral (select sha256(i::text::bytea) as h, (9000000000000 + i * 7919)::text as reference) x,
    (select array_agg(bytes order by n) as piece from (
      select n, string_agg(set_byte('\x0013', 0, 15 + 16 * (random() * 15)::int), '') as bytes
      from generate_series(1, 257) n, generate_series(1, case when n = 257 then 760 when n > 192 then 64 else 63 end) run group by n) p) pieces
  where state not in ('held', 'ran_out');
insert into screenshot (payment_id, mime, bytes)
  select payment, 'image/webp', picture from sold, filler where channel = 'online' and state not in ('held', 'ran_out') and reachable;
insert into to_settle (id, booking_id, payment_id, why, amount, created_at, closed_at, closed_by, closed_how)
  select pg_temp.id('9', i), booking, payment, 'closed_court', total, decided_at + interval '1 minute',
    case when state = 'refunded' then decided_at + interval '1 day' end, case when state = 'refunded' then 1 end, case when state = 'refunded' then 'refund' end
  from sold where state in ('no_court', 'refunded') order by i;

-- ---- invoices, and a credit memo for each refund

create temp table papers as
select sold.*, row_number() over (order by decided_at, i) as number, count(*) filter (where state = 'refunded') over (order by decided_at, i) as memo,
  jsonb_build_object('kind', 'invoice', 'number', lpad((row_number() over (order by decided_at, i))::text, 6, '0'), 'date', to_char(decided_at, 'FMDD FMMonth YYYY'),
    'made_at', to_char(decided_at at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
    'seller', '{"registered_name": "Test Courts Inc.", "trade_name": "Test Courts", "tin": "123-456-789-00000", "address": "1 Sample Street, Makati City"}'::jsonb,
    'buyer', jsonb_build_object('name', name, 'company', null),
    'lines', jsonb_build_array(jsonb_build_object('text', 'Court ' || court || ', ' || to_char(starts_at, 'Dy FMDD FMMonth YYYY, FMHH12 AM'), 'hours', hours,
      'price', round(listed / hours, 2)::text, 'amount', listed::numeric(9, 2)::text)),
    'before_vat', before_vat::text, 'discount', case when card is not null then jsonb_build_object('card', card, 'id_number', 'ID-' || who, 'amount', discount::text,
      'vat_exempt', card <> 'athlete') end, 'vat', vat::numeric(9, 2)::text, 'total', total::text,
    'payments', jsonb_build_array(jsonb_build_object('method', method, 'date', to_char(sent_at, 'FMDD FMMonth YYYY'), 'reference', (9000000000000 + i * 7919)::text, 'amount', total::text)),
    'approvals', '{"certificate": "AC_000_000000_000001", "certificate_date": "1 January 2027", "number_range": "000001 to 999999", "permit": "PERMIT-0001"}'::jsonb,
    'paper_invoice', null, 'corrects', null, 'sample', false, 'reprint', false) as content
from sold where state in ('confirmed', 'no_court', 'refunded');
insert into sales_document (id, kind, number, booking_id, payment_id, issued_at, issued_on, buyer_name, discount_kind, discount_id_number, listed, before_vat,
    discount, vat, total, vatable_sales, vat_exempt_sales, content)
  select paper, 'invoice', number, booking, payment, decided_at, decided_at::date, name, card, case when card is not null then 'ID-' || who end, listed, before_vat,
    discount, vat, total, case when card in ('senior', 'pwd') then 0 else before_vat - discount end,
    case when card in ('senior', 'pwd') then before_vat - discount else 0 end, content
  from papers order by number;
insert into sales_document (id, kind, number, booking_id, payment_id, corrects, reason, issued_at, issued_on, buyer_name, discount_kind, discount_id_number, listed,
    before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content)
  select pg_temp.id('f', memo), 'credit_memo', memo, booking, payment, paper, 'The court was closed', decided_at + interval '1 day', (decided_at + interval '1 day')::date,
    name, card, case when card is not null then 'ID-' || who end, listed, before_vat, discount, vat, total,
    case when card in ('senior', 'pwd') then 0 else before_vat - discount end, case when card in ('senior', 'pwd') then before_vat - discount else 0 end,
    content || jsonb_build_object('kind', 'credit_memo', 'number', lpad(memo::text, 6, '0'), 'payments', '[]'::jsonb, 'corrects',
      jsonb_build_object('number', lpad(number::text, 6, '0'), 'date', to_char(decided_at, 'FMDD FMMonth YYYY'), 'reason', 'The court was closed'))
  from papers where state = 'refunded' order by memo;
update number_series s set last_number = (select max(number) from sales_document d where d.kind = s.kind);
insert into refund (id, payment_id, to_settle_id, credit_memo_id, amount, method, reference_number, refunded_on, reason, made_at, made_by)
  select pg_temp.id('8', i), payment, pg_temp.id('9', i), pg_temp.id('f', memo), total, method, case when method <> 'cash' then 'R' || i end,
    (decided_at + interval '1 day')::date, 'The court was closed', decided_at + interval '1 day', 1
  from papers where state = 'refunded' order by i;
insert into document_file (document_id, pdf, sha256, made_at)
  select d.id, paper, paper_hash, d.issued_at from sales_document d, filler order by d.id;

-- ---- emails and the log

insert into email (id, kind, to_address, booking_id, document_id, state, tries, created_at, sent_at, provider_id)
  select pg_temp.id(what, i), kind, case when reachable then 'p' || who || '@example.com' end, booking, document, 'delivered', 1, at, at + interval '2 seconds',
    pg_temp.id(what, i)
  from sold, lateral (values ('e', 'checking', sent_at, null::uuid),
    ('7', case state when 'rejected' then 'not_accepted' else 'yours' end, decided_at, case when state <> 'rejected' then paper end),
    ('6', 'yours', decided_at + interval '3 minutes', paper)) mail(what, kind, at, document) -- sent again, with another address
  where state not in ('held', 'ran_out') and not (state = 'to_check' and what <> 'e') and (channel = 'online' or (who % 2 = 0 and what = '7'))
    and (what <> '6' or (i % 2 = 0 and state <> 'rejected'))
  order by at, i;
insert into activity_log (id, chain, at, staff_id, who, action, booking_id, new_value)
  select 0, '', at, 1 + i % 2, case i % 2 when 0 then 'Ben' else 'Mia' end, action, booking, new_value
  from sold, lateral (values
    (1, 'payment.approved', decided_at, jsonb_build_object('amount_due', total::text, 'amount_arrived', total::text, 'reference_number', (9000000000000 + i * 7919)::text)),
    (2, 'check_in.done', starts_at - interval '5 minutes', null),
    (3, 'booking.contact_changed', decided_at + interval '3 minutes', jsonb_build_object('mobile', lpad((i % 1000)::text, 3, '0'))),
    (4, 'payment.reference_corrected', decided_at - interval '1 minute', jsonb_build_object('reference_number', (9000000000000 + i * 7919)::text))) entry(n, action, at, new_value)
  where state in ('confirmed', 'no_court', 'refunded') and at < :'five_pm' and (n < 4 or i % 3 = 0)
  order by at, i, n;

-- ---- the copies and checks of all these nights are done, or the app would catch up on five years during a test

insert into copy_made (kind, period, object_name, bytes, sha256, row_counts, made_at)
  select kind, period, 'made up', 0, sha256(''), '{}'::jsonb, at
  from (select 'tax_archive' as kind, to_char(month, 'YYYY-MM') as period, now() as at
      from generate_series(:'today'::date - interval '62 months', :'today'::date - interval '1 month', interval '1 month') month
    union all select 'nightly', :'today', now()
    union all select 'hourly', to_char(:'five_pm'::timestamptz at time zone 'Asia/Manila', 'YYYY-MM-DD"T"HH24MI'), :'five_pm'::timestamptz) done
  on conflict do nothing;
insert into job_run (name, period, started_at, done_at)
  select name, period, now(), now() from unnest(array['nightly_check', 'clean_up']) name,
    unnest(array[:'today', (:'today'::date - 1)::text]) period; -- until 3 AM the night before counts

vacuum (analyze);
\pset footer off
select relname as "table", n_live_tup as rows, pg_size_pretty(pg_total_relation_size(relid)) as size from pg_stat_user_tables
  where schemaname = 'public' and n_live_tup > 100 order by n_live_tup desc;
