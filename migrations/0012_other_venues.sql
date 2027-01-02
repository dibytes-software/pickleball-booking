-- One installation serves many venues. Each has a database of its own with these same tables, so no question that is
-- asked for one venue can reach what belongs to another. The first venue is the database in DATABASE_URL. Only there
-- this list has lines: one for each other venue. "pickleball-booking add-venue" writes them.
create table other_venue (
  database text primary key check (database ~ '^venue_[a-z0-9_]{1,57}$'),
  address text not null unique check (address ~ '^https?://[a-z0-9.:-]+$')
);
-- The running app reads who is served where, and can never change it.
revoke insert, update, delete, truncate on other_venue from booking_app;
