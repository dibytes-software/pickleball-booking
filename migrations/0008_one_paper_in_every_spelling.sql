-- "000123" and "123" on a paper invoice are one number, and so are "a-1" and "A-1" (GV-41). Only this is compared.
-- What was typed is kept and shown as it was typed.
create function paper_key(number text) returns text
language sql immutable strict parallel safe
return upper(regexp_replace(number, '(?<![0-9])0+(?=[0-9])', '', 'g'));

-- A rejected booking keeps its number as a note, but its paper can be entered again (FR-39).
-- contract-step: 1.0.0, nothing is live yet
drop index booking_paper_number;
-- contract-step: 1.0.0, nothing is live yet
create unique index booking_paper_number on booking (paper_key(paper_number)) where state <> 'rejected';

create or replace function refuse_cancelled_paper_number() returns trigger
language plpgsql set search_path = public, pg_temp as $$
begin
  if exists (select from cancelled_paper_number c where paper_key(c.number) = paper_key(new.paper_number)) then
    raise exception 'this paper number was cancelled'
      using errcode = 'unique_violation', constraint = 'booking_paper_number';
  end if;
  return null;
end $$;
-- Also when the state changes: a rejection may be taken back after its paper was used and cancelled elsewhere.
create or replace trigger booking_paper_number_once after insert or update of paper_number, state on booking
  for each row when (new.paper_number is not null) execute function refuse_cancelled_paper_number();
