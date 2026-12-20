#!/usr/bin/env bash
# Keep the full log and surface useful diagnostics in the GitHub check itself.
set -uo pipefail
log=$(mktemp)
trap 'rm -f "$log"' EXIT
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if (( status != 0 )); then
    diagnostic=$(grep -m 5 -Ei 'error|warning|^diff in |RUSTSEC' "$log" || tail -n 5 "$log")
    diagnostic=${diagnostic//'%'/'%25'}
    diagnostic=${diagnostic//$'\r'/'%0D'}
    diagnostic=${diagnostic//$'\n'/'%0A'}
    printf '::error::%s\n' "$diagnostic"
fi
exit "$status"
