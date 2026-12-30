-- no-transaction
-- Showing and forgetting what is stored about a person (FR-60) also looks for emails by their address.
create index concurrently if not exists email_address on email (lower(to_address));
