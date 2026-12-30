-- A number on paper is used once (GV-41). When its invoice is cancelled at the door, the number leaves the booking and
-- stays here. A number that was mistyped and corrected never comes here, so it is free again.
create table cancelled_paper_number (number text primary key);

-- After the change, not before it: the unique index lets a second person wait until the cancellation is saved, and only
-- then can this table know the number. The refusal has the name of that index, so the app needs one answer for both.
create function refuse_cancelled_paper_number() returns trigger
language plpgsql set search_path = public, pg_temp as $$
begin
  if exists (select from cancelled_paper_number c where c.number = new.paper_number) then
    raise exception 'this paper number was cancelled'
      using errcode = 'unique_violation', constraint = 'booking_paper_number';
  end if;
  return null;
end $$;
create trigger booking_paper_number_once after insert or update of paper_number on booking
  for each row when (new.paper_number is not null) execute function refuse_cancelled_paper_number();
