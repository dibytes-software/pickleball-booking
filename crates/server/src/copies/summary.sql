-- One line for each table: how many rows, and a number that changes when anything in any row changes. The order of the
-- rows does not matter. The app writes this next to each copy; ops/restore.sh asks the same of the restored database.
-- Both must ask in time zone UTC, because moments are compared as text.
-- Left out: payment pictures, which are in no copy. An invoice file counts with its check sum.
select c.relname::text as "name!",
  (xpath('/row/rows/text()', x))[1]::text::bigint as "rows!",
  (xpath('/row/digest/text()', x))[1]::text as "digest!"
from pg_class c,
  query_to_xml(
    format(
      'select count(*) as rows, coalesce(sum(hashtextextended(t::text, 0)), 0) as digest from (select %s from %I) t',
      case c.relname when 'document_file' then 'document_id, sha256, made_at' else '*' end,
      c.relname),
    false, true, '') x
where c.relnamespace = 'public'::regnamespace and c.relkind = 'r' and c.relname <> 'screenshot'
order by c.relname
