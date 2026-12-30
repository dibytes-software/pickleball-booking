-- Who did what, emails that wait to be sent, answers to repeated requests, and what the background jobs did.

create table activity_log (
  id bigint primary key,
  at timestamptz not null,
  -- The name stands here too, so an entry keeps it for good. "system" for the app itself, "player" for a visitor.
  staff_id int references staff,
  who text not null,
  action text not null,
  booking_id uuid,
  -- Emails and mobile numbers only in shortened form.
  old_value jsonb,
  new_value jsonb,
  reason text,
  chain bytea not null
);
-- contract-step: 1.0.0, this table is new and empty
create index log_booking on activity_log (booking_id, id);
-- contract-step: 1.0.0, this table is new and empty
create index log_day on activity_log (at);

-- Where the log begins after old entries were cleaned up. Written only by purge_tax_records().
create table activity_log_start (
  only_one boolean primary key default true check (only_one),
  first_id bigint not null,
  chain_before bytea not null
);
insert into activity_log_start (first_id, chain_before) values (1, '');

create function log_entry_chain(before bytea, e activity_log) returns bytea
language sql stable set search_path = pg_catalog as $$
  select sha256(before || convert_to(jsonb_build_array(
    e.id, extract(epoch from e.at), e.staff_id, e.who, e.action, e.booking_id, e.old_value, e.new_value, e.reason
  )::text, 'UTF8'))
$$;

-- Numbers and chains each entry. Writers wait for each other until commit, so write the log last in a transaction.
create function activity_log_add() returns trigger
language plpgsql set search_path = public, pg_temp as $$
declare last_one record;
begin
  perform pg_advisory_xact_lock(hashtext('activity_log'));
  select l.id, l.chain into last_one from activity_log l order by l.id desc limit 1;
  if not found then
    select s.first_id - 1 as id, s.chain_before as chain into last_one from activity_log_start s;
  end if;
  new.id := last_one.id + 1;
  new.chain := log_entry_chain(last_one.chain, new);
  return new;
end $$;
create trigger activity_log_add before insert on activity_log for each row execute function activity_log_add();

-- The nightly check: every entry whose chain does not fit the entry before it, or that follows a gap.
create view activity_log_broken as
  select id, at from (
    select e.id, e.at,
      e.chain is distinct from log_entry_chain(coalesce(lag(e.chain) over w, s.chain_before), e) as wrong_chain,
      e.id is distinct from coalesce(lag(e.id) over w + 1, s.first_id) as gap
    from activity_log e cross join activity_log_start s
    window w as (order by e.id)
  ) checked where wrong_chain or gap;

-- Emails that a change causes, saved in the same transaction. The worker sends them.
create table email (
  id uuid primary key,
  kind text not null check (kind in ('checking', 'yours', 'not_accepted', 'closed_court', 'new_time', 'money_back',
    'set_password', 'todays_bookings', 'waited_long', 'account_changed', 'trouble')),
  to_address text,
  booking_id uuid references booking on delete cascade,
  staff_id int references staff on delete cascade,
  document_id uuid references sales_document on delete set null,
  -- What the words need beyond the booking itself, such as the reason of a rejection.
  data jsonb not null default '{}',
  -- At most one email with this key, ever: "waited_long:<payment>", "todays_bookings:2027-03-03:<staff>".
  once text unique,
  state text not null default 'waiting' check (state in ('waiting', 'sent', 'delivered', 'not_sent', 'did_not_arrive')),
  tries smallint not null default 0,
  created_at timestamptz not null,
  next_try_at timestamptz,
  sent_at timestamptz,
  provider_id text unique,
  check ((state = 'waiting') = (next_try_at is not null))
);
-- contract-step: 1.0.0, this table is new and empty
create index email_due on email (next_try_at) where state = 'waiting';
-- contract-step: 1.0.0, this table is new and empty
create index email_booking on email (booking_id);

-- Delivery reports that were already taken, so that the same report has one effect.
create table mail_report (
  id text primary key,
  at timestamptz not null
);

-- The first answer to each Idempotency-Key, kept 24 hours. Written in the transaction of the change itself.
create table request (
  key uuid primary key,
  -- Hash of who asked, method, path and body. The same key with another request is refused.
  what bytea not null,
  answer jsonb,
  created_at timestamptz not null
);
-- contract-step: 1.0.0, this table is new and empty
create index request_age on request (created_at);

-- One row for each piece of work that has to happen once per period: "clean_up" for 2027-03-03, "morning_list" for a day.
create table job_run (
  name text not null,
  period text not null,
  started_at timestamptz not null,
  done_at timestamptz,
  result jsonb,
  primary key (name, period)
);

-- Copies outside Railway that were made: hourly, nightly, tax_archive.
create table copy_made (
  kind text not null check (kind in ('hourly', 'nightly', 'tax_archive')),
  period text not null,
  object_name text not null,
  bytes bigint not null,
  sha256 bytea not null,
  row_counts jsonb not null,
  made_at timestamptz not null,
  primary key (kind, period)
);
