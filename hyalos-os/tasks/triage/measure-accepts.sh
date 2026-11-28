#!/usr/bin/env bash
# The triage contract's `accepts` limits (docs/plans/hyalos-kernel-capsules, Slice 8; ADR 0139).
#
#   measure-accepts.sh search                    the outcome search for R_max on the process backend,
#                                                then the declared limits it gives
#   measure-accepts.sh declared <record_bytes>   the committed contract at its declared limits, on the
#                                                process backend (writing evidence/contract/largest.record)
#                                                and on KVM, which must give the same record
#   measure-accepts.sh input <records> <record_bytes> <out>
#                                                a framed largest input at <out>, its data at <out>.tsv
#
# Run from the repository root. Each search step is the ignored test `capsules_make_accepts_search`,
# whose one `outcome <size> ok|failed` line is the search's only oracle. Every record has the form
# the search measures: `<n>\t`, then the title `security: ` padded with `a` to exactly the size.
set -euo pipefail

MANIFEST=hyalos-os/Cargo.toml
TEST=contract_evidence_tests::capsules_make_accepts_search
START=16384
RECORDS=200

die() {
    echo "measure-accepts: $*" >&2
    exit 1
}

[ -f "$MANIFEST" ] || die "run from the repository root"

# One step: prints the command and the test's outcome, reason and fuel lines; sets OUTCOME.
step() {
    local size=$1
    local command="CAPSULES_RECORD_BYTES=$size cargo test --release --locked --manifest-path $MANIFEST -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture $TEST"
    echo "\$ $command"
    local out
    out=$(CAPSULES_RECORD_BYTES=$size cargo test --release --locked --manifest-path "$MANIFEST" \
        -p task-kernel --bin task-kernel --features test-trust,test-switches \
        -- --ignored --exact --nocapture "$TEST" 2>/dev/null || true)
    local lines
    lines=$(printf '%s\n' "$out" | grep -E "^outcome $size (ok|failed)$" || true)
    [ "$(printf '%s' "$lines" | grep -c .)" = 1 ] || die "size $size: no single outcome line"
    printf '%s\n' "$out" | grep -E '^(outcome|reason|fuel) ' || true
    OUTCOME=${lines##* }
}

search() {
    local size=$START ok=0 failed=0
    # Halve from the guest's RECORD_CAP until a run ends with its effect.
    while :; do
        step "$size"
        if [ "$OUTCOME" = ok ]; then
            ok=$size
            break
        fi
        failed=$size
        [ "$size" -gt 1 ] || die "no size succeeded"
        size=$((size / 2))
    done
    # Then bisect to the byte between the last success and the first failure above it.
    if [ "$failed" != 0 ]; then
        while [ $((failed - ok)) -gt 1 ]; do
            local mid=$(((ok + failed) / 2))
            step "$mid"
            if [ "$OUTCOME" = ok ]; then ok=$mid; else failed=$mid; fi
        done
    fi
    local rmax=$ok
    echo "edge:"
    step "$rmax"
    [ "$OUTCOME" = ok ] || die "R_max $rmax did not succeed again"
    if [ "$rmax" -lt "$START" ]; then
        step $((rmax + 1))
        [ "$OUTCOME" = failed ] || die "R_max + 1 succeeded"
    fi
    local record_bytes=$((rmax * 3 / 4))
    [ "$record_bytes" -le 4096 ] || record_bytes=4096
    echo "R_max = $rmax"
    echo "record_bytes = min(4096, floor(0.75 * $rmax)) = $record_bytes"
    echo "bytes = $RECORDS * $record_bytes = $((RECORDS * record_bytes))"
}

declared() {
    local size=$1
    # Absolute, since cargo runs the test in its crate directory.
    local record=$PWD/hyalos-os/evidence/contract/largest.record
    local scratch
    scratch=$(mktemp)
    rm -f "$scratch"
    mkdir -p "$(dirname "$record")"
    run() {
        echo "\$ CAPSULES_RECORD_BYTES=$size CAPSULES_BACKEND=$1 ${2:+HYALOS_REQUIRE_KVM=1 }CAPSULES_RECORD_OUT=$3 cargo test --release --locked --manifest-path $MANIFEST -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture $TEST"
        env CAPSULES_RECORD_BYTES="$size" CAPSULES_BACKEND="$1" ${2:+HYALOS_REQUIRE_KVM=1} \
            CAPSULES_RECORD_OUT="$3" cargo test --release --locked --manifest-path "$MANIFEST" \
            -p task-kernel --bin task-kernel --features test-trust,test-switches \
            -- --ignored --exact --nocapture "$TEST" 2>/dev/null | grep -E '^(outcome|reason|fuel) |^test result'
    }
    # The KVM leg's machine runner is the `task-kernel` binary beside the test, which a test run
    # alone does not build.
    cargo build --release --locked --manifest-path "$MANIFEST" -p task-kernel \
        --features test-trust,test-switches >/dev/null 2>&1 || die "cannot build task-kernel"
    run process "" "$record"
    run kvm kvm "$scratch"
    [ -f "$scratch" ] || die "the KVM leg wrote no record"
    if cmp "$record" "$scratch"; then
        echo "kvm same record: $(sha256sum "$record" | cut -d' ' -f1)"
        rm -f "$scratch"
    else
        rm -f "$scratch"
        die "the KVM record differs from the process record"
    fi
}

input() {
    local records=$1 size=$2 out=$3
    local dir=hyalos-os/tasks/triage
    python3 -I -c '
import sys
records, size, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
with open(out + ".tsv", "wb") as f:
    for n in range(1, records + 1):
        record = (str(n).encode() + b"\tsecurity: ").ljust(size, b"a")[:size]
        f.write(record + b"\n")
' "$records" "$size" "$out"
    cargo build --release --locked --manifest-path "$MANIFEST" -p task-kernel >/dev/null 2>&1 \
        || die "cannot build task-kernel"
    hyalos-os/target/release/task-kernel frame "$out" "$dir/contract" "$dir/sdk.py" "$dir/script.py" \
        --lines "$out.tsv"
}

case "${1:-}" in
search) [ $# = 1 ] || die "usage: search"; search ;;
declared) [ $# = 2 ] || die "usage: declared <record_bytes>"; declared "$2" ;;
input) [ $# = 4 ] || die "usage: input <records> <record_bytes> <out>"; input "$2" "$3" "$4" ;;
*) die "usage: search | declared <record_bytes> | input <records> <record_bytes> <out>" ;;
esac
