#!/usr/bin/env bash
# The verdicts that the approved rows name, given by the programs of forge about our files and about what our tests left
# behind. Those programs belong to others: a workflow fetches them for one run, and none of them is kept here.
# usage: ops/test/verdicts.sh <folder of forge> <results of drills.sh> <plans of ops/load/plans.mjs>
#        ops/test/verdicts.sh <folder of forge> <summary of k6>   after a load run, whose number is in RUN
# RECOVERED is missing on purpose: it asks for at most 5 minutes of lost work, which only the restore at Railway to a
# chosen minute can show. The drill here goes back to an hourly copy, where an hour may be missing.
source "$(dirname "$0")/check.sh"
forge=$1

# The verdict with its numbers goes into the results, above the line of its test.
says() { # usage: says <verdict> <program> <arguments>
  node "$forge/scripts/$2" "${@:3}" | cut -c1-200 | tee -a "$RESULTS" | grep -F "$1"
}

if [ $# = 2 ]; then
  check "data_slo_open_load_verdict_run_${RUN:-1}" says 'DATA_SLO: PASS' data-score.cjs slo "$2" --data DATA.md
  exit $failed
fi
drills=$2 plans=$3
check licences_and_credits_verdict says '"valid":true' asset-check.cjs check web
check data_workload_pinned_verdict_on_the_record says 'DATA_LINT: VALID' data-score.cjs lint DATA.md
check data_migrations_safe_verdict says 'MIGRATION_SAFETY: PASS' data-score.cjs migrations migrations
check data_hot_paths_indexed_verdict says 'DATA_INDEXES: PASS' data-score.cjs explain "$plans"/*.json
agrees() { says 'DATA_RECONCILE: PASS' data-score.cjs reconcile "$1" "$2" --key name; }
for what in emails document-files hourly-copy nightly-copy tax-archive; do
  check "data_derived_reconciles_verdict_on_${what//-/_}" agrees "$drills/$what/source.tsv" "$drills/$what/copy.tsv"
done
# The same for what is inside: every booking, payment and invoice after a restore from the copy.
for copy in hourly nightly; do
  check "data_derived_reconciles_verdict_on_the_books_in_the_${copy}_copy" agrees "$drills/books-source.tsv" "$drills/books-from-$copy.tsv"
done
exit $failed
