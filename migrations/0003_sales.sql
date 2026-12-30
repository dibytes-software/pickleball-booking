-- Invoices, credit memos, payment receipts and refunds.

-- One row per kind. It is updated in the same transaction as the document, so a failed approval gives its number back.
create table number_series (
  kind text primary key check (kind in ('invoice', 'credit_memo')),
  last_number int not null default 0 check (last_number >= 0),
  -- The range on the BIR certificate.
  range_from int not null default 1,
  range_to int not null default 999999,
  check (range_to >= range_from),
  constraint number_series_range check (last_number <= range_to)
);
insert into number_series (kind) values ('invoice'), ('credit_memo');

-- Never changed and never deleted before its time; triggers in 0005 refuse it.
create table sales_document (
  id uuid primary key,
  kind text not null check (kind in ('invoice', 'credit_memo', 'payment_receipt')),
  number int,
  booking_id uuid not null references booking,
  payment_id uuid references payment,
  corrects uuid references sales_document on delete set null,
  reason text,
  issued_at timestamptz not null,
  issued_on date not null,
  paper_number text,
  paper_date date,
  buyer_name text not null,
  buyer_address text,
  buyer_tin text,
  discount_kind text check (discount_kind in ('senior', 'pwd', 'athlete', 'valor')),
  discount_id_number text,
  listed numeric(10, 2) not null,
  before_vat numeric(10, 2) not null,
  discount numeric(10, 2) not null,
  vat numeric(10, 2) not null,
  total numeric(10, 2) not null check (total >= 0),
  vatable_sales numeric(10, 2) not null,
  vat_exempt_sales numeric(10, 2) not null,
  -- Everything that is printed, as it was at that moment. The PDF is made from this and from nothing else.
  format smallint not null default 1,
  content jsonb not null,
  constraint document_number unique (kind, number),
  check ((kind = 'payment_receipt') = (number is null)),
  check (total = before_vat - discount + vat),
  check (kind <> 'credit_memo' or reason is not null)
);
-- contract-step: 1.0.0, this table is new and empty
create index document_day on sales_document (issued_on, kind);
-- contract-step: 1.0.0, this table is new and empty
create index document_booking on sales_document (booking_id);

-- Made by the worker from sales_document.content. Can be made again at any time with the same bytes.
create table document_file (
  document_id uuid primary key references sales_document on delete cascade,
  pdf bytea not null,
  sha256 bytea not null,
  made_at timestamptz not null
);
alter table document_file alter column pdf set storage external;

create table refund (
  id uuid primary key,
  payment_id uuid not null references payment,
  to_settle_id uuid references to_settle,
  credit_memo_id uuid references sales_document on delete set null,
  amount numeric(10, 2) not null check (amount > 0),
  method text not null check (method in ('cash', 'gcash', 'maya', 'bank')),
  reference_number text,
  refunded_on date not null,
  reason text not null,
  made_at timestamptz not null,
  made_by int not null references staff,
  check (method = 'cash' or reference_number is not null)
);
-- contract-step: 1.0.0, this table is new and empty
create index refund_day on refund (refunded_on, method);
-- contract-step: 1.0.0, this table is new and empty
create index refund_payment on refund (payment_id);
