-- The test venue with pictures that can be looked at and saved, as the app keeps them. For the browser tests.
-- start-app.sh runs it from the root of the repository.
\ir ../../crates/server/src/testkit.sql
\set photo `base64 -w0 web/public/media/venue-photo.webp`
\set qr `base64 -w0 web/live/qr.jpg`
update picture set bytes = decode(:'photo', 'base64'), width = 840, height = 560;
insert into picture (id, mime, bytes, width, height, made_at) values
  ('00000000-0000-7000-8000-000000000002', 'image/jpeg', decode(:'qr', 'base64'), 150, 150, '2027-02-01T00:00:00Z');
update payment_account set qr_picture_id = '00000000-0000-7000-8000-000000000002' where method = 'gcash';
