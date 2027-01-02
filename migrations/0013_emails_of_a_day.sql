-- no-transaction
-- Before an email leaves, the app looks how many of its kind have left within a day. Each venue has a share.
create index concurrently if not exists email_sent on email (kind, sent_at);
