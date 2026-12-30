#!/usr/bin/env bash
# The race and then ten minutes of load against the finished program at one address. Needs node and docker.
# usage: ops/load/run.sh http://localhost:8080
#        ops/load/run.sh https://<our test copy> <its host again>    any host that is not this computer is typed twice
#   ROUNDS=100, MINUTES=10 and RUN=1 (stands in the names of the tests) can be set outside. The results are in results/.
#   The test copy needs LIMIT_FACTOR=1000, because there all requests come from one internet connection.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p results
failed=0
node ops/load/race.mjs "$@" || failed=1
# No statistics go to the makers of k6, and it fetches nothing.
docker run --rm --network host --user "$(id -u):$(id -g)" -v "$PWD:/work" -w /work \
  -e K6_NO_USAGE_REPORT=true -e K6_AUTO_EXTENSION_RESOLUTION=false \
  -e ADDRESS="$1" -e HOST_AGAIN="${2:-}" -e MINUTES="${MINUTES:-10}" -e RUN="${RUN:-1}" \
  grafana/k6@sha256:d41bb79cd8de5a7ad619b53570e3712633e8bff0937010a5c6c57a4747e7a276 run --quiet ops/load/load.mjs || failed=1
exit $failed
