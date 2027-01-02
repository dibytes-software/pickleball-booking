-- Places for venues that come later. "pickleball-booking migrate" makes their databases in advance, with the login that
-- owns the tables, because the running app must never have that login. The page "Venues" hands out one of them. As with
-- `other_venue`, only the list in the database of the first venue counts.
create table venue_place (
  database text primary key check (database ~ '^venue_[a-z0-9_]{1,57}$'),
  -- Its database is there and has all tables.
  ready boolean not null default false
);
revoke insert, update, delete, truncate on venue_place from booking_app;

-- The host decides which venue answers, so "http://" in front must not make a second one of it.
-- contract-step: 1.2.0, the table has a handful of rows, and the page never adds a host twice
create unique index other_venue_host on other_venue (split_part(address, '://', 2));

-- The only way in which the running app can add a venue: at an address that no other has, in a database that nobody has
-- used yet. Gives the name of that database, or nothing when every place is taken.
create function open_venue(its_address text) returns text
language plpgsql security definer set search_path = public, pg_temp as $$
declare its_database text;
begin
  delete from venue_place where database = (
    select p.database from venue_place p where p.ready limit 1 for update skip locked
  ) returning database into its_database;
  if its_database is not null then
    insert into other_venue (database, address) values (its_database, its_address);
  end if;
  return its_database;
end $$;
revoke all on function open_venue(text) from public;
grant execute on function open_venue(text) to booking_app;
