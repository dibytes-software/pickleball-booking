-- The app saves the file of an invoice once and never touches it again (FR-36). After ten years the file goes with its
-- invoice, by the owner of the tables: the app needs no right for that.
revoke update, delete, truncate on document_file from booking_app;

-- Then the database looks for everything that names one of those invoices. Without these it would read three whole
-- tables for each invoice of a year.
-- contract-step: 1.0.0, not released yet, so this table is empty
create index document_corrects on sales_document (corrects) where corrects is not null;
-- contract-step: 1.0.0, not released yet, so this table is empty
create index email_document on email (document_id) where document_id is not null;
-- contract-step: 1.0.0, not released yet, so this table is empty
create index refund_credit_memo on refund (credit_memo_id) where credit_memo_id is not null;
