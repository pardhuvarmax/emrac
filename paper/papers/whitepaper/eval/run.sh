#!/bin/sh
# Runs the whole evaluation against one binary and writes everything under results/<label>/.
#   run.sh /path/to/emrac [label]        (default label: final)
# E1 counts, E2 attacks (and the before-fix comparison if given a second binary as $3), E3 real recipes,
# E4 confinement, E5 cost. Nothing here installs anything or touches the real home.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=$1; label=${2:-final}
cd "$here"
python3 make-samples.py >/dev/null
python3 -I count_verification.py --label "$label"
python3 -I run_audit.py attacks --binary "$bin" --label "$label"
[ -d real ] || ./fetch-real.sh
python3 -I run_audit.py real --binary "$bin" --label "$label"
./run_confine.sh "$bin" "$label"
python3 -I run_perf.py --binary "$bin" --label "$label" --runs 20
