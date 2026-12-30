-- What the app's own login may do. It owns nothing, so it can never drop or alter a table,
-- and it can neither change nor delete an invoice or a log entry.

do $$ begin
  create role booking_app nologin;
exception when duplicate_object or unique_violation then null; -- roles belong to the whole server
end $$;

create function refuse_change() returns trigger
language plpgsql set search_path = pg_catalog as $$
begin
  if current_setting('booking.purge', true) = 'on' then
    return coalesce(new, old);
  end if;
  raise exception '% is never changed or deleted', tg_table_name using errcode = 'insufficient_privilege';
end $$;
create trigger sales_document_stays before update or delete on sales_document for each row execute function refuse_change();
create trigger activity_log_stays before update or delete on activity_log for each row execute function refuse_change();
create trigger sales_document_not_emptied before truncate on sales_document for each statement execute function refuse_change();
create trigger activity_log_not_emptied before truncate on activity_log for each statement execute function refuse_change();

-- The only way out for tax records: 10 years after the year of the sale, log entries after 10 years.
-- "today" comes from the caller's clock but is never believed when it lies in the future.
create function purge_tax_records(today date, out documents bigint, out log_entries bigint)
language plpgsql security definer set search_path = public, pg_temp as $$
declare
  first_day_kept date := make_date(extract(year from today)::int - 10, 1, 1);
  first_entry_kept bigint;
begin
  if today > current_date + 1 then
    raise exception 'today cannot be in the future';
  end if;
  perform set_config('booking.purge', 'on', true);
  delete from sales_document where issued_on < first_day_kept;
  get diagnostics documents = row_count;

  perform pg_advisory_xact_lock(hashtext('activity_log'));
  select min(id) into first_entry_kept from activity_log
    where at >= ((today - interval '10 years')::timestamp at time zone 'Asia/Manila');
  if first_entry_kept is not null then
    update activity_log_start set first_id = first_entry_kept, chain_before = l.chain
      from activity_log l where l.id = first_entry_kept - 1;
    delete from activity_log where id < first_entry_kept;
    get diagnostics log_entries = row_count;
  else
    log_entries := 0;
  end if;
  perform set_config('booking.purge', 'off', true);
end $$;
revoke all on function purge_tax_records(date) from public;
grant execute on function purge_tax_records(date) to booking_app;

grant usage on schema public to booking_app;
grant select, insert, update, delete on all tables in schema public to booking_app;
grant usage, select on all sequences in schema public to booking_app;
revoke update, delete, truncate on sales_document, activity_log from booking_app;
revoke insert, update, delete on activity_log_start from booking_app;
alter default privileges in schema public grant select, insert, update, delete on tables to booking_app;
alter default privileges in schema public grant usage, select on sequences to booking_app;

-- The list of changes made to the tables is read by /readyz and written only while migrating.
do $$ begin
  revoke insert, update, delete on _sqlx_migrations from booking_app;
exception when undefined_table then null;
end $$;
