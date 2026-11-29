#!/usr/bin/env bash
# Reads text on stdin (a PR description or final reply) and checks it ends with
# a filled-in ledger from the-algorithm skill. Exits 1 and names each gap if not.
set -u
text=$(tr -d '\r')
fail=0
grep -qE '^[#[:space:]]*The algorithm[[:space:]]*$' <<<"$text" || { echo "missing: 'The algorithm' heading"; fail=1; }
for line in "1. Requirements" "2. Deleted" "3. Simplified" "4. Accelerated" "5. Automated"; do
  n=${line%%.*}; label=${line#*. }
  grep -qE "^[[:space:]]*${n}\.[[:space:]]*${label}:[[:space:]]*[^[:space:]]" <<<"$text" \
    || { echo "missing or empty: '${line}:'"; fail=1; }
done
[ "$fail" -eq 0 ] && echo "ledger ok"
exit "$fail"
