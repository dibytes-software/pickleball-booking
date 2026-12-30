-- The test venue with pictures that can be looked at and saved, as the app keeps them. For the browser tests.
-- start-app.sh runs it from the root of the repository.
\ir ../../crates/server/src/testkit.sql
\set photo `base64 -w0 web/public/media/venue-photo.webp`
\set qr `base64 -w0 web/live/qr.jpg`
update picture set bytes = decode(:'photo', 'base64'), width = 840, height = 560;
insert into picture (id, mime, bytes, width, height, made_at) values
  ('00000000-0000-7000-8000-000000000002', 'image/jpeg', decode(:'qr', 'base64'), 150, 150, '2027-02-01T00:00:00Z');
update payment_account set qr_picture_id = '00000000-0000-7000-8000-000000000002' where method = 'gcash';
-- The clerks have the password of web/live/staff.ts, which opens nothing anywhere else. Its date lies ahead, so that it is
-- never 30 days old in a test, unless the test sets another date. Carla gets hers with the link of the command `owner`.
update staff set password_set_at = '2027-08-01T00:00:00Z',
  password_hash = '$argon2id$v=19$m=19456,t=2,p=1$Dp8tLMBi3ssMuznGbr7xGA$gr9Jm10L6NLwKFEzWtYGRQlV4vcf9sjJKLAUizEEMC8'
  where role = 'clerk';
