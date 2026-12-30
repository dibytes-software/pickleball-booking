-- The venue, its settings and the people who work there. A new system is empty: no row is inserted here.

create extension if not exists pg_trgm;

-- Pictures that everyone may see: venue photo, BIR certificate, payment QR codes. A row is never changed,
-- a new picture gets a new id, so browsers may keep them.
create table picture (
  id uuid primary key,
  mime text not null check (mime in ('image/jpeg', 'image/png', 'image/webp')),
  bytes bytea not null,
  width int not null check (width > 0),
  height int not null check (height > 0),
  made_at timestamptz not null
);

create table venue (
  only_one boolean primary key default true check (only_one),
  trade_name text not null check (length(trade_name) between 2 and 80),
  registered_name text not null check (length(registered_name) between 2 and 120),
  registered_address text not null check (length(registered_address) between 5 and 200),
  tin text not null check (tin ~ '^[0-9]{9}$'),
  branch_code text not null check (branch_code ~ '^[0-9]{3,5}$'),
  public_address text not null check (length(public_address) between 5 and 200),
  phone text not null,
  email text not null,
  how_to_complain text not null check (length(how_to_complain) between 5 and 300),
  photo_id uuid references picture,
  certificate_picture_id uuid references picture,
  -- Booking is closed until the owner has finished every step of the setup.
  opened_at timestamptz,
  -- BIR papers. From invoices_since on, approvals make emailed invoices.
  certificate_number text,
  certificate_date date,
  permit_number text,
  permit_date date,
  invoices_since timestamptz,
  check (invoices_since is null or (certificate_number is not null and certificate_date is not null
    and permit_number is not null and permit_date is not null))
);

create table court (
  id int generated always as identity primary key,
  name text not null unique check (length(name) between 1 and 40),
  position int not null default 0,
  active boolean not null default true
);

-- A weekday without a row is a closed day. 1 is Monday, 7 is Sunday. Closing at 24 means midnight.
create table opening_hours (
  weekday smallint primary key check (weekday between 1 and 7),
  opens smallint not null check (opens between 0 and 23),
  closes smallint not null check (closes between 1 and 24),
  check (closes > opens)
);

create table price (
  day_type text not null check (day_type in ('weekday', 'weekend')),
  hour smallint not null check (hour between 0 and 23),
  amount numeric(9, 2) not null check (amount between 1 and 100000),
  primary key (day_type, hour)
);

-- Dates that use the weekend price.
create table marked_date (
  day date primary key,
  note text not null default ''
);

create table payment_account (
  id int generated always as identity primary key,
  method text not null check (method in ('gcash', 'maya', 'bank')),
  bank_name text check (bank_name is null or method = 'bank'),
  account_name text not null check (length(account_name) between 2 and 80),
  account_number text not null check (length(account_number) between 4 and 40),
  qr_picture_id uuid references picture,
  active boolean not null default true
);

create table staff (
  id int generated always as identity primary key,
  name text not null check (length(name) between 2 and 80),
  -- Cleared 6 months after the account is switched off. The name stays.
  email text,
  email_key text unique,
  role text not null check (role in ('clerk', 'owner')),
  password_hash text,
  password_set_at timestamptz,
  -- The authenticator secret, encrypted with SECRET_KEY. last_step stops a code from counting twice.
  totp_secret bytea,
  totp_last_step bigint not null default 0,
  wrong_tries smallint not null default 0,
  last_wrong_at timestamptz,
  created_at timestamptz not null,
  switched_off_at timestamptz
);

create table backup_code (
  staff_id int not null references staff on delete cascade,
  code_hash bytea not null,
  used_at timestamptz,
  primary key (staff_id, code_hash)
);

-- One row per person: a new sign-in replaces the old one, which ends it.
create table session (
  staff_id int primary key references staff on delete cascade,
  token_hash bytea not null unique,
  signed_in_at timestamptz not null,
  last_used_at timestamptz not null
);

-- Email links that let staff set a password: invitation 3 days, reset 1 hour, each works once.
create table staff_link (
  token_hash bytea primary key,
  staff_id int not null references staff on delete cascade,
  purpose text not null check (purpose in ('invite', 'reset')),
  -- For a new owner: the authenticator secret that is offered, encrypted like staff.totp_secret.
  new_totp_secret bytea,
  made_at timestamptz not null,
  ends_at timestamptz not null,
  used_at timestamptz
);
-- contract-step: 1.0.0, this table is new and empty
create index staff_link_person on staff_link (staff_id);
