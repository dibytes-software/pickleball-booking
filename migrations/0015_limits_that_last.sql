-- Three things that the app had in its memory only, or worked out each time anew.

-- From which internet connection a booking came that waits for money or for a clerk (GV-22). The address is not here:
-- it is a sign made of it with SECRET_KEY, and without that key nobody can work the address out. The row goes as soon as
-- the booking waits no longer.
create table booking_connection (
  booking_id uuid primary key references booking on delete cascade,
  connection bytea not null
);
-- contract-step: 1.4.0, this table is new and empty
create index booking_connection_from on booking_connection (connection);

-- Wrong tries to sign in with an email that nobody here has, by a sign of that email. They lock like those of the staff;
-- otherwise the lock would tell who works here.
create table unknown_sign_in (
  who bytea primary key,
  tries smallint not null,
  last_at timestamptz not null,
  -- The person whose sign-in starts this count anew: the one at this place, modulo the number of people.
  follows bigint not null check (follows >= 0)
);

-- Payments whose pictures look the same, each pair in both directions. A payment beside itself says that its picture was
-- compared with all others.
create table same_picture (
  payment_id uuid references payment on delete cascade,
  other_id uuid references payment on delete cascade,
  primary key (payment_id, other_id)
);
-- contract-step: 1.4.0, this table is new and empty
create index same_picture_other on same_picture (other_id);
