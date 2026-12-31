-- What the database knows about people, one mark a line; none of it may stand in a log. ops/test/logs.sh asks at the end, and
-- web/live/program.ts before each jump of the clock, because the clean-up of a later day deletes much of it.
-- Names count as a whole: "Ben" alone is part of too many words.
with said (mark) as (
  select unnest(array[name, email, mobile, mobile_key, company_name, company_tin, discount_id_number, code,
    encode(link_secret, 'hex'), translate(encode(link_secret, 'base64'), '+/=', '-_')]) from booking
  union select unnest(array[reference_number, reference_key, note]) from payment
  union select unnest(array[email, password_hash]) from staff
  union select unnest(array[to_address, data ->> 'link']) from email
  union select unnest(array[buyer_name, buyer_tin, discount_id_number]) from sales_document
)
select mark from said where length(mark) >= 5;
