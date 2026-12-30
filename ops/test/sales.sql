-- 200 paid bookings of the last 45 days for the drills, on top of crates/server/src/testkit.sql. All names are invented.
create temp table made as
select i, current_date - 1 - i % 45 as day, 6 + i % 16 as hour, 1 + i % 5 as court,
  (array['Ana Cruz', 'Leo Santos', 'Ramon Reyes'])[1 + i % 3] as name,
  (300 + 50 * (i % 3))::numeric(10, 2) as total, round((300 + 50 * (i % 3)) / 1.12, 2) as net,
  ('00000000-0000-7000-8000-b' || lpad(i::text, 11, '0'))::uuid as booking,
  ('00000000-0000-7000-8000-a' || lpad(i::text, 11, '0'))::uuid as payment,
  ('00000000-0000-7000-8000-d' || lpad(i::text, 11, '0'))::uuid as paper
from generate_series(1, 200) i;

insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key, court_id, starts_at,
    ends_at, play_day, listed, before_vat, discount, vat, total, made_at)
  select booking, 'DR' || lpad(i::text, 3, '0'), sha256(i::text::bytea), 'confirmed', 'online', name,
    'player' || i || '@example.com', 'player' || i || '@example.com', '0917 555 ' || lpad(i::text, 4, '0'),
    '63917555' || lpad(i::text, 4, '0'), court, (day + make_time(hour, 0, 0)) at time zone 'Asia/Manila',
    (day + make_time(hour + 1, 0, 0)) at time zone 'Asia/Manila', day, total, net, 0, total - net, total,
    (day + time '05:00') at time zone 'Asia/Manila'
  from made;
insert into booking_line (booking_id, starts_at, court_id, price)
  select booking, (day + make_time(hour, 0, 0)) at time zone 'Asia/Manila', court, total from made;
insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, amount_arrived, arrived_on, sent_at,
    decision, decided_by, decided_at)
  select payment, booking, 'gcash', '9000000' || lpad(i::text, 6, '0'), '9000000' || lpad(i::text, 6, '0'), total, total, day,
    (day + time '05:05') at time zone 'Asia/Manila', 'approved', 1, (day + time '05:10') at time zone 'Asia/Manila'
  from made;
insert into screenshot (payment_id, mime, bytes) select payment, 'image/webp', 'a payment picture' from made;
insert into sales_document (id, kind, number, booking_id, payment_id, issued_at, issued_on, buyer_name, listed, before_vat,
    discount, vat, total, vatable_sales, vat_exempt_sales, content)
  select paper, 'invoice', i, booking, payment, (day + time '05:10') at time zone 'Asia/Manila', day, name, total, net, 0,
    total - net, total, net, 0, '{}'
  from made;
update number_series set last_number = 200 where kind = 'invoice';
insert into document_file (document_id, pdf, sha256, made_at)
  select paper, pdf, sha256(pdf), (day + time '05:11') at time zone 'Asia/Manila'
  from made, lateral (select convert_to(repeat('Invoice ' || i || ' ', 500), 'UTF8') as pdf) file;
insert into email (id, kind, to_address, booking_id, document_id, state, created_at, sent_at)
  select ('00000000-0000-7000-8000-e' || lpad(i::text, 11, '0'))::uuid, 'yours', 'player' || i || '@example.com', booking,
    paper, 'sent', (day + time '05:10') at time zone 'Asia/Manila', (day + time '05:12') at time zone 'Asia/Manila'
  from made;
insert into activity_log (id, chain, at, staff_id, who, action, booking_id)
  select 0, '', (day + time '05:10') at time zone 'Asia/Manila', 1, 'Ben', 'payment.approved', booking
  from made order by day, i;
