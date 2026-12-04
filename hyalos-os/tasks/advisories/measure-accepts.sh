#!/usr/bin/env bash
# The advisories contract's `accepts` limits (docs/plans/hyalos-kernel-connectors, Slice 10, 10.4;
# design §2.14 and §2.16 B7; ADR 0139).
#
#   measure-accepts.sh <input>    one full run of the advisories guest on <input>'s data records
#                                 under a measuring contract, then the three values `accepts` takes
#
# <input> is a framed inputs file, as hyalos-source-osv writes it: the contract, the SDK and the
# script, then the data records. The run is the ignored test `connectors_10_4_monitor_make_accepts_run`,
# on the process backend with the stand-in model, in record mode with seed 0: the committed contract,
# prompt included, with `accepts` at the ceiling (records 200, record_bytes and bytes 16,777,216) and
# `questions` 200, its generated SDK, the committed script and <input>'s data records. It prints
#
#   outcome <outcome>       `result <text> effects <n>` or `refused <Reason>`
#   records <r>             the number of data records
#   record_bytes <b>        the largest record's length in bytes
#   bytes <t>               their total length
#
# measured as `Contract::accepts` measures them, with no headroom, and exits non-zero unless the
# outcome is `result … effects 1`, within `hyalos.profile/2`, 200,000,000 fuel and 4 MiB (the test
# checks the profile and the fuel; the profile holds the memory), and r is from 1 to 200.
#
# Run from the repository root.
set -euo pipefail

MANIFEST=hyalos-os/Cargo.toml
TEST=contract_evidence_tests::connectors_10_4_monitor_make_accepts_run

die() {
    echo "measure-accepts: $*" >&2
    exit 1
}

[ $# = 1 ] || die "usage: measure-accepts.sh <input>"
# Resolved before any cd or cargo, since cargo runs the test in its crate directory.
input=$(realpath -e -- "$1" 2> /dev/null) || die "cannot read the input"
[ -f "$input" ] && [ -r "$input" ] || die "cannot read the input"
[ -f "$MANIFEST" ] || die "run from the repository root"

echo "\$ CONNECTORS_MEASURE_INPUT=$input cargo test --release --locked --manifest-path $MANIFEST -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture $TEST" >&2
out=$(CONNECTORS_MEASURE_INPUT=$input cargo test --release --locked --manifest-path "$MANIFEST" \
    -p task-kernel --bin task-kernel --features test-trust,test-switches \
    -- --ignored --exact --nocapture "$TEST" 2> /dev/null || true)

line() {
    local found
    found=$(printf '%s\n' "$out" | grep -E "^$1 " || true)
    [ "$(printf '%s' "$found" | grep -c .)" = 1 ] || die "no single $1 line"
    printf '%s\n' "$found"
}
outcome=$(line outcome)
records=$(line records)
record_bytes=$(line record_bytes)
bytes=$(line bytes)
within=$(line within)
printf '%s\n' "$outcome" "$records" "$record_bytes" "$bytes"

[[ $outcome =~ ^outcome\ result\ .*\ effects\ 1$ ]] || die "the run did not end with a result and its one effect"
[ "$within" = "within hyalos.profile/2 yes" ] || die "the run was not within hyalos.profile/2's limits"
r=${records#records }
[[ $r =~ ^[0-9]+$ ]] && [ "$r" -ge 1 ] && [ "$r" -le 200 ] || die "records $r is not from 1 to 200"
