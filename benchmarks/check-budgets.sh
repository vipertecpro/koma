#!/usr/bin/env bash
# Compares benchmark results with the budgets in budgets.json and exits non-zero when
# any scenario breaks its budget, so a slowdown fails loudly instead of going unnoticed.
#
#   benchmarks/check-budgets.sh                                  the latest results
#   benchmarks/check-budgets.sh benchmarks/results/2026-12-02-all
#
# A scenario fails when its median p95 is over budget, its median req/s is under the
# minimum, or any response had the wrong status. A budgeted scenario that wasn't
# measured is listed as SKIP; if nothing at all was checked, that's a failure too.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
BUDGETS="$HERE/budgets.json"

# The most recently written results folder that has a summary.json.
latest_results() {
    { ls -td "$HERE"/results/*/ 2>/dev/null || true; } | while read -r dir; do
        if [ -f "$dir/summary.json" ]; then
            echo "${dir%/}"
            break
        fi
    done
}

# One tab-separated row per budget: name, p95, p95 budget, req/s, minimum, verdict, note.
VERDICTS='
def show: if . == null then "-" else (. * 100 | round / 100 | tostring) end;
.scenarios as $results
| $budgets[0].scenarios | to_entries[]
| .key as $name | .value as $budget
| ([$results[] | select(.name == $name)] | first) as $r
| (if $r == null then ["SKIP", "not in these results"]
   elif $r.status != "measured" then ["SKIP", $r.reason]
   else [
       (if $budget.p95_ms != null and $r.median.p95_ms > $budget.p95_ms then "p95 over budget" else empty end),
       (if $budget.min_rps != null and $r.median.rps < $budget.min_rps then "req/s under minimum" else empty end),
       (if $r.unexpected_responses > 0 then "\($r.unexpected_responses) wrong statuses" else empty end),
       (if $r.errors > 0 then "\($r.errors) errors" else empty end)
   ] | if length == 0 then ["PASS", "-"] else ["FAIL", join(", ")] end
   end) as [$verdict, $note]
| [$name,
   ($r.median.p95_ms | show), (if $budget.p95_ms == null then "-" else "<= \($budget.p95_ms)" end),
   ($r.median.rps | if . == null then "-" else round | tostring end), (if $budget.min_rps == null then "-" else ">= \($budget.min_rps)" end),
   $verdict, $note]
| @tsv
'

UNBUDGETED='[.scenarios[] | select(.status == "measured") | .name | select(in($budgets[0].scenarios) | not)] | join(", ")'

main() {
    command -v jq >/dev/null || { echo "error: jq is not installed" >&2; exit 1; }
    local results="${1:-$(latest_results)}"
    [ -n "$results" ] && [ -f "$results/summary.json" ] ||
        { echo "error: no results to check; run benchmarks/run.sh first" >&2; exit 1; }
    local summary="$results/summary.json" rows unbudgeted
    rows="$(jq -r --slurpfile budgets "$BUDGETS" "$VERDICTS" "$summary")"
    unbudgeted="$(jq -r --slurpfile budgets "$BUDGETS" "$UNBUDGETED" "$summary")"

    echo "Results: ${results#"$(dirname "$HERE")"/}"
    jq -r '"SESSION_DRIVER=\(.env.SESSION_DRIVER), \(.settings.runs) runs of oha -z \(.settings.duration) -c \(.settings.connections), median reported"' "$summary"
    echo
    printf '%-10s %8s %8s %9s %9s  %-6s %s\n' scenario "p95 ms" budget "req/s" minimum result note
    while IFS=$'\t' read -r name p95 p95_budget rps min_rps verdict note; do
        printf '%-10s %8s %8s %9s %9s  %-6s %s\n' "$name" "$p95" "$p95_budget" "$rps" "$min_rps" "$verdict" "$note"
    done <<<"$rows"
    [ -z "$unbudgeted" ] || echo "Measured without a budget: $unbudgeted"
    echo

    if grep -q $'\tFAIL\t' <<<"$rows"; then
        echo "Budget check failed."
        exit 1
    fi
    if ! grep -q $'\tPASS\t' <<<"$rows"; then
        echo "Nothing was checked: no budgeted scenario was measured."
        exit 1
    fi
    echo "All measured scenarios are within budget."
}

main "$@"
