-- One call clears one month of papers and one of log entries, both the oldest, instead of a whole year of them. Whoever
-- cleans up calls it until nothing goes any more. Each call is complete in itself: a credit memo of a later month only
-- loses its pointer to the invoice, and the log begins after the last entry that went.
create or replace function purge_tax_records(today date, out documents bigint, out log_entries bigint)
language plpgsql security definer set search_path = public, pg_temp as $$
declare
  first_day_kept date := make_date(extract(year from today)::int - 10, 1, 1);
  first_moment_kept timestamptz := (today - interval '10 years')::timestamp at time zone 'Asia/Manila';
  first_entry_kept bigint;
begin
  if today > current_date + 1 then
    raise exception 'today cannot be in the future';
  end if;
  perform set_config('booking.purge', 'on', true);
  delete from sales_document where issued_on < least(first_day_kept,
    (select date_trunc('month', min(issued_on)::timestamp) + interval '1 month' from sales_document)::date);
  get diagnostics documents = row_count;

  perform pg_advisory_xact_lock(hashtext('activity_log'));
  -- The oldest entry is from before this moment, so it goes whenever it is older than ten years.
  select least(first_moment_kept,
      (date_trunc('month', at at time zone 'Asia/Manila') + interval '1 month') at time zone 'Asia/Manila')
    into first_moment_kept from activity_log order by id limit 1;
  select min(id) into first_entry_kept from activity_log where at >= first_moment_kept;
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
