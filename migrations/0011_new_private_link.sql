-- A corrected email address gives the booking a new private link (FR-28). The secrets of the replaced ones stay, so that
-- their page can say what happened. They open nothing.
alter table booking add column old_links bytea[] not null default '{}';

-- The email that brings the new link.
alter table email drop constraint email_kind_check;
alter table email add constraint email_kind_check check (kind in ('checking', 'yours', 'not_accepted', 'closed_court',
  'new_time', 'money_back', 'set_password', 'todays_bookings', 'waited_long', 'account_changed', 'trouble', 'new_link'))
  not valid;
