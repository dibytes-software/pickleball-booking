-- The invented test venue of requirements.md. Never part of the program that runs on the live site.
insert into picture (id, mime, bytes, width, height, made_at) values
  ('00000000-0000-7000-8000-000000000001', 'image/webp', '\x00', 1, 1, '2027-02-01T00:00:00Z');
insert into venue (trade_name, registered_name, registered_address, tin, branch_code, public_address, phone, email,
    how_to_complain, photo_id, certificate_picture_id, opened_at)
  values ('Test Courts', 'Test Courts Inc.', '1 Sample Street, Makati City', '123456789', '00000',
    '1 Sample Street, Makati City', '0917 000 0000', 'desk@example.com', 'Write to desk@example.com or call us.',
    '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000001', '2027-02-01T00:00:00Z');
insert into court (name, position) values ('Court 1', 1), ('Court 2', 2), ('Court 3', 3), ('Court 4', 4), ('Court 5', 5);
insert into opening_hours (weekday, opens, closes) select d, 6, 23 from generate_series(1, 7) d;
insert into price (day_type, hour, amount)
  select 'weekday', h, case when h < 16 then 300 else 400 end from generate_series(6, 22) h
  union all select 'weekend', h, 450 from generate_series(6, 22) h;
insert into payment_account (method, bank_name, account_name, account_number) values
  ('gcash', null, 'Test Courts Inc.', '0917 000 0001'), ('maya', null, 'Test Courts Inc.', '0917 000 0002'),
  ('bank', 'Sample Bank', 'Test Courts Inc.', '0000 1111 22');
insert into staff (name, email, email_key, role, password_set_at, created_at) values
  ('Ben', 'ben@example.com', 'ben@example.com', 'clerk', '2027-03-01T00:00:00Z', '2027-02-01T00:00:00Z'),
  ('Mia', 'mia@example.com', 'mia@example.com', 'clerk', '2027-03-01T00:00:00Z', '2027-02-01T00:00:00Z'),
  ('Carla', 'carla@example.com', 'carla@example.com', 'owner', '2027-03-01T00:00:00Z', '2027-02-01T00:00:00Z');
