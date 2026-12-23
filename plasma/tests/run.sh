#!/usr/bin/env bash
# The widget's logic: plasma/tests/run.sh. Needs Node. In two zones, one of them with clock changes.
set -euo pipefail
cd "$(dirname "$0")"
for zone in Europe/Istanbul America/New_York; do
    TZ=$zone node --test ./*.test.mjs
done
