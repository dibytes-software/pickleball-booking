-- Bookings, who has which court hour, and the money that came in for them.

create table booking (
  id uuid primary key,
  -- Such as KT7-42Q. Names the booking for people; it does not open the private page.
  code text not null unique,
  -- What the private link carries after the #. Cleared 6 months after play.
  link_secret bytea check (link_secret is null or length(link_secret) >= 16),
  state text not null check (state in ('held', 'ran_out', 'to_check', 'rejected', 'confirmed', 'no_court', 'refunded')),
  channel text not null check (channel in ('online', 'counter', 'paper')),
  name text not null,
  email text,
  email_key text,
  mobile text,
  mobile_key text,
  company_name text,
  company_address text,
  company_tin text,
  discount_kind text check (discount_kind in ('senior', 'pwd', 'athlete', 'valor')),
  discount_id_number text,
  -- Staff looked at the card, at the counter or at the door.
  card_seen_at timestamptz,
  -- Court and hours it has now. After a block took everything: what it had last. The hours one by one are in booking_line.
  court_id int not null references court,
  starts_at timestamptz not null,
  ends_at timestamptz not null check (ends_at > starts_at),
  play_day date not null,
  -- What the player pays, worked out once when the hours were taken.
  listed numeric(10, 2) not null,
  before_vat numeric(10, 2) not null,
  discount numeric(10, 2) not null default 0,
  vat numeric(10, 2) not null,
  total numeric(10, 2) not null,
  made_at timestamptz not null,
  made_by int references staff,
  hold_ends_at timestamptz,
  proof_at timestamptz,
  -- A block ended the hold or took the court. The page says so.
  closed_by_venue boolean not null default false,
  checked_in_at timestamptz,
  checked_in_by int references staff,
  missed_at timestamptz,
  missed_by int references staff,
  -- Sold before the permit, or on paper during an outage.
  paper_needed boolean not null default false,
  paper_number text,
  paper_date date,
  check (total = before_vat - discount + vat),
  check (not (company_name is not null and discount_kind is not null)),
  check ((company_name is null) = (company_tin is null) and (company_name is null) = (company_address is null)),
  check (discount_kind is null or discount_id_number is not null or state in ('rejected', 'ran_out')),
  check ((state = 'held') <= (hold_ends_at is not null)),
  check (not (checked_in_at is not null and missed_at is not null))
);
-- contract-step: 1.0.0, this table is new and empty
create index booking_to_check on booking (proof_at) where state = 'to_check';
-- contract-step: 1.0.0, this table is new and empty
create index booking_held on booking (hold_ends_at) where state = 'held';
-- contract-step: 1.0.0, this table is new and empty
create index booking_email on booking (email_key);
-- contract-step: 1.0.0, this table is new and empty
create index booking_mobile on booking (mobile_key);
-- contract-step: 1.0.0, this table is new and empty
create index booking_name on booking using gin (name gin_trgm_ops);
-- contract-step: 1.0.0, this table is new and empty
create index booking_play_day on booking (play_day, starts_at);
-- contract-step: 1.0.0, this table is new and empty
create unique index booking_paper_number on booking (paper_number);
-- contract-step: 1.0.0, this table is new and empty
create index booking_paper_missing on booking (play_day) where paper_needed and paper_number is null;

-- The hours of a booking with the price at the moment they were taken. That price never changes.
create table booking_line (
  booking_id uuid not null references booking on delete cascade,
  starts_at timestamptz not null,
  court_id int not null references court,
  price numeric(9, 2) not null,
  -- A block took this hour.
  lost_at timestamptz,
  primary key (booking_id, starts_at)
);

create table block (
  id uuid primary key,
  court_ids int[] not null check (cardinality(court_ids) > 0),
  starts_at timestamptz not null,
  ends_at timestamptz not null,
  reason text not null check (length(reason) between 2 and 300),
  made_at timestamptz not null,
  made_by int not null references staff,
  removed_at timestamptz,
  check (ends_at > starts_at)
);
-- contract-step: 1.0.0, this table is new and empty
create index block_coming on block (ends_at) where removed_at is null;

-- Who has a court for an hour. No row means free. The primary key makes a double booking impossible,
-- for every screen, script and person.
create table court_hour (
  starts_at timestamptz not null check (extract(epoch from starts_at)::bigint % 3600 = 0
    and extract(microseconds from starts_at) = 0),
  court_id int not null references court,
  booking_id uuid references booking,
  block_id uuid references block,
  constraint court_hour_pk primary key (starts_at, court_id),
  check (num_nonnulls(booking_id, block_id) = 1)
);
-- contract-step: 1.0.0, this table is new and empty
create index court_hour_booking on court_hour (booking_id) where booking_id is not null;
-- contract-step: 1.0.0, this table is new and empty
create index court_hour_block on court_hour (block_id) where block_id is not null;

-- What the QR code for the door says. A move makes a new one and keeps the old, so the door can say "replaced".
create table door_code (
  token text primary key,
  booking_id uuid not null references booking on delete cascade,
  made_at timestamptz not null,
  replaced_at timestamptz
);
-- contract-step: 1.0.0, this table is new and empty
create unique index door_code_current on door_code (booking_id) where replaced_at is null;

-- Money that came in, and who decided about it. A booking has one row for its price
-- and perhaps one for a difference paid at the door.
create table payment (
  id uuid primary key,
  booking_id uuid not null references booking,
  purpose text not null default 'booking' check (purpose in ('booking', 'difference')),
  method text not null check (method in ('cash', 'gcash', 'maya', 'bank')),
  reference_number text,
  reference_key text,
  amount_due numeric(10, 2) not null check (amount_due >= 0),
  amount_arrived numeric(10, 2) check (amount_arrived between 0 and 1000000),
  -- The day it counts for in the closing totals: the day of the proof, or of the sale at the counter.
  arrived_on date not null,
  sent_at timestamptz not null,
  -- Fingerprints stay when the screenshot goes.
  file_hash bytea,
  picture_print bytea,
  decision text check (decision in ('approved', 'rejected')),
  decided_by int references staff,
  decided_at timestamptz,
  reject_reason text check (reject_reason in ('no_money', 'wrong_amount', 'number_not_found', 'used_before', 'other')),
  note text,
  -- Why a reused number or picture was approved anyway.
  reuse_reason text,
  refunded_total numeric(10, 2) not null default 0,
  alerted_at timestamptz,
  check (refunded_total between 0 and coalesce(amount_arrived, 0)),
  check ((decision is null) = (decided_at is null)),
  check (decision is distinct from 'approved' or amount_arrived >= amount_due),
  check (decision is distinct from 'rejected' or reject_reason is not null)
);
-- contract-step: 1.0.0, this table is new and empty
create unique index payment_of_booking on payment (booking_id) where purpose = 'booking';
-- contract-step: 1.0.0, this table is new and empty
create index payment_booking on payment (booking_id);
-- contract-step: 1.0.0, this table is new and empty
create index payment_reference on payment (reference_key);
-- contract-step: 1.0.0, this table is new and empty
create index payment_picture on payment (file_hash);
-- contract-step: 1.0.0, this table is new and empty
create index payment_similar on payment (method, amount_due);
-- contract-step: 1.0.0, this table is new and empty
create index payment_day on payment (arrived_on, method);

create table screenshot (
  payment_id uuid primary key references payment on delete cascade,
  mime text not null,
  bytes bytea not null
);
alter table screenshot alter column bytes set storage external;

-- Money the venue has without a court for it.
create table to_settle (
  id uuid primary key,
  booking_id uuid not null references booking,
  payment_id uuid not null references payment,
  why text not null check (why in ('slot_gone', 'closed_court', 'wrong_amount', 'extra_amount')),
  amount numeric(10, 2) not null check (amount > 0),
  created_at timestamptz not null,
  closed_at timestamptz,
  closed_by int references staff,
  closed_how text check (closed_how in ('new_time', 'refund', 'no_money', 'other')),
  note text,
  check ((closed_at is null) = (closed_how is null)),
  check (closed_how is null or closed_how not in ('no_money', 'other') or note is not null)
);
-- contract-step: 1.0.0, this table is new and empty
create index to_settle_open on to_settle (created_at) where closed_at is null;
-- contract-step: 1.0.0, this table is new and empty
create index to_settle_booking on to_settle (booking_id);
