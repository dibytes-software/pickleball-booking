-- no-transaction
-- Staff find a booking by the last digits of a mobile number (FR-27). booking_mobile only helps with whole numbers.
create index concurrently if not exists booking_mobile_part on booking using gin (mobile_key gin_trgm_ops);
