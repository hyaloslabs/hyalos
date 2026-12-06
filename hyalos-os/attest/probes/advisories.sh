#!/usr/bin/env bash
# The developer's live run of the dependency-advisory triage task (Slices 10 and 11 of
# docs/plans/hyalos-kernel-connectors), from one_process.sh as Slice 7 left it. An executor never runs
# it but for --print-task: it sends real requests through the operator's provider credential, writes
# public log links and posts one message to the bound Discord channel.
#
#   bash attest/probes/advisories.sh <inputs> <notary state dir> <notary public key file>
#   bash attest/probes/advisories.sh --print-task <inputs>
#
# <inputs> is a fetched inputs file, as hyalos-source-osv writes it (the committed
# tasks/advisories/fetched.input); this script frames nothing and fetches nothing. Run from
# hyalos-os, as the developer's setup gives it: HOME is a fresh measurement home outside the
# repository, its bindings file binds kind 1 to the webhook's file, and XDG_STATE_HOME is set. The
# notary runs on this machine, on the state directory the customer set up (its signing key, a fresh
# canary pass and `<state>/authorisation`); its signing key is the file given, from `notary public`,
# never the notary's own output. `--print-task` prints the task identity the customer authorises,
# and reads no key and opens no session.
#
# Unlike one_process.sh it makes no timing call and no type probe: each would spend one of the
# authorisation's tickets, and the run is authorised for one attempt. After the run it writes
# <out>/operator.pub, derived from the run's own ledger-key.pem, and prints `output: <out>`.
set -euo pipefail
usage="usage: advisories.sh <inputs> <notary state dir> <notary public key file> | advisories.sh --print-task <inputs>"
print_task=false
if [ $# -eq 2 ] && [ "$1" = --print-task ]; then
    print_task=true
    given=$2
elif [ $# -eq 3 ] && [ "$1" != --print-task ]; then
    given=$1
else
    echo "$usage"
    exit 2
fi

# What the run says. Under --print-task only the identity goes to standard output.
say() {
    if $print_task; then printf '%s\n' "$*" >&2; else printf '%s\n' "$*"; fi
}
# Prints one fixed refusal line, written whole at each call, and stops.
refuse() {
    echo "$1"
    exit 2
}

# The inputs first, resolved before any cd, mkdir or cargo: nothing is built for a file that cannot
# be read.
inputs=$(realpath -e -- "$given" 2> /dev/null) || refuse "refused: cannot read the inputs file"
[ -f "$inputs" ] && [ -r "$inputs" ] || refuse "refused: cannot read the inputs file"

# Step 1: no stand-in setting on this, the operator's, machine. The names are read with a builtin
# into a variable and matched with no pipe, so a large environment cannot hide one.
names=$(compgen -e)
if [[ $'\n'$names$'\n' == *$'\nHYALOS_TEST_'* || $'\n'$names$'\n' == *$'\nHYALOS_TRUST_'* ]]; then
    echo "refused: a HYALOS_TEST_ or HYALOS_TRUST_ variable is set"
    exit 2
fi
say "HYALOS_TEST_ and HYALOS_TRUST_ variables: none set"

root=$(git rev-parse --show-toplevel)
os=$root/hyalos-os
guest=$root/spikes/438/guests/micropython.wasm
kernel=$os/kernel-image/target/x86_64-unknown-none/release/hyalos-kernel
notary=$os/target/release/notary
canary=$os/target/release/canary
config=$HOME/.config/hyalos-spike
operator_key=$config/operator-transport.key
port=7047

# Step 2: every check before any session, each refusal one fixed line and exit 2.
if ! $print_task; then
    state=$2 key_file=$3
    [ -n "${XDG_STATE_HOME:-}" ] || refuse "refused: XDG_STATE_HOME is not set"
    [ -f "$key_file" ] && [ -r "$key_file" ] || refuse "refused: cannot read the notary key file"
    mapfile -t key_lines < "$key_file"
    if [ "${#key_lines[@]}" -ne 1 ] || ! [[ ${key_lines[0]} =~ ^0[23][0-9a-f]{64}$ ]]; then
        refuse "refused: the notary key file is not one line of 66 hex characters"
    fi
    signer=${key_lines[0]}
    [ -s "$config/anthropic.key" ] || refuse "refused: no provider credential"
    [ -s "$state/authorisation" ] || refuse "refused: no authorisation file"
    # The operator's binding of kind 1, the chat message, to the webhook's file. Only its kind is
    # read here; the monitor checks the whole file.
    [ -f "$config/bindings" ] || refuse "refused: no bindings file"
    bound=false
    while IFS= read -r line; do
        [[ $line == "1 "* ]] && bound=true
    done < "$config/bindings"
    $bound || refuse "refused: the bindings file does not bind kind 1"
    [ -r /dev/kvm ] && [ -w /dev/kvm ] || refuse "refused: /dev/kvm is not usable"
    [ -f "$kernel" ] && [ -s "$kernel" ] || refuse "refused: no kernel image"
    [ -s "$operator_key" ] || refuse "refused: no operator transport key"
    usual=$(getent passwd "$(id -u)" | cut -d: -f6)
    [ "$(realpath -m "$HOME")" != "$(realpath -m "$usual")" ] || refuse "refused: HOME is the usual home"
    case "$(realpath -m "$HOME")/" in
        "$root"/*) refuse "refused: HOME is inside the repository" ;;
    esac
    [ ! -e "$config/ledger-key.pem" ] || refuse "refused: a ledger key already exists under HOME"
    [ -x /usr/bin/time ] || refuse "refused: no /usr/bin/time"
    command -v openssl > /dev/null || refuse "refused: no openssl"
    [ -x "$notary" ] && [ -x "$canary" ] || refuse "refused: no notary build: run cargo build --release --locked -p hyalos-notary --bins"
    # The customer's canary pass, read before anything is published.
    "$canary" status --dir "$state" > /dev/null 2>&1 || refuse "refused: no fresh canary pass"
    authorisation=$(< "$state/authorisation")
fi

# Step 3: this script's own builds, outside the repository's target directory. --print-task needs
# only the monitor.
out=${XDG_STATE_HOME:-$HOME/.local/state}/hyalos-measure/$(date -u +%Y%m%dT%H%M%SZ)-advisories
mkdir -p "${out%/*}"
mkdir -m 700 "$out"
build_monitor="cargo build --release --locked -p task-kernel --features test-trust --target-dir $out/target"
build_attest="cargo build --release --locked -p attest --bin attest --target-dir $out/target"
build_connect="cargo build --release --locked -p hyalos-connect --bins --target-dir $out/target"
say "output: $out"
say "inputs: $inputs"
say "build: $build_monitor"
(cd "$os" && cargo build --release --locked -p task-kernel --features test-trust --target-dir "$out/target") >&2
monitor=$out/target/release/task-kernel
task_out=$("$monitor" task "$guest" "$inputs")
task=${task_out%%$'\n'*}
if $print_task; then
    printf '%s\n' "$task"
    exit 0
fi
say "build: $build_attest"
(cd "$os" && cargo build --release --locked -p attest --bin attest --target-dir "$out/target") >&2
# The effect tools, beside the monitor, the only place it takes them from.
say "build: $build_connect"
(cd "$os" && cargo build --release --locked -p hyalos-connect --bins --target-dir "$out/target") >&2
attest=$out/target/release/attest
say "task: $task"

# The round's spent count before any session, so a failure can say whether it spent a ticket.
spent_now() {
    local line
    while IFS= read -r line; do
        if [[ $line == "$authorisation "* && $line =~ spent\ ([0-9]+)\ of\ ([0-9]+)$ ]]; then
            echo "spent ${BASH_REMATCH[1]} of ${BASH_REMATCH[2]}"
            return 0
        fi
    done < <("$notary" tickets --dir "$state")
    return 1
}
spent_now > "$out/tickets-start" || refuse "refused: the notary's tickets cannot be read"
say "tickets at start: $(< "$out/tickets-start")"

notary_pid=
live_started=false
on_exit() {
    local status=$?
    if [ -n "$notary_pid" ]; then kill "$notary_pid" 2> /dev/null || true; fi
    echo "notary tickets --dir $state:"
    local tickets
    if tickets=$("$notary" tickets --dir "$state" 2>&1) && [ -n "$tickets" ]; then
        printf '%s\n' "$tickets"
    else
        echo "failed run: the tickets cannot be read, so the run's spend is unknown"
    fi
    if [ "$status" -ne 0 ]; then
        local now
        now=$(spent_now 2> /dev/null || true)
        if [ "$now" = "$(< "$out/tickets-start")" ]; then
            echo "no ticket spent in this round: fix the step and re-run under the same authorisation"
        else
            echo "failed run: a ticket of this round was spent"
        fi
        if $live_started; then
            local link
            for link in "$out"/ledger/[0-9][0-9][0-9][0-9][0-9].json; do
                [ -e "$link" ] || continue
                link=${link##*/}
                echo "failed run: log link $((10#${link%.json})) in $out/ledger"
            done
            if [ -f "$out/live.out" ]; then
                local line
                while IFS= read -r line; do
                    [[ $line == "sent: "* ]] && echo "failed run: message ${line#sent: }"
                done < "$out/live.out"
            fi
        fi
    fi
    exit "$status"
}
trap on_exit EXIT

# Step 4: the notary on its state directory, its standard input held open by the coproc. Its
# signing line is printed, never used as the key: the key file is.
operator_public=$("$attest" link-key "$operator_key")
coproc NOTARY { "$notary" --listen "127.0.0.1:$port" --dir "$state" --operator-transport-public "$operator_public" --stop-on-stdin-close; }
notary_pid=$NOTARY_PID
read -r -t 30 -u "${NOTARY[0]}" _ announced
read -r -t 5 -u "${NOTARY[0]}" _ transport
read -r -t 5 -u "${NOTARY[0]}" _ _listening
say "notary signing line (not used as the key): $announced"

export HYALOS_NOTARY_ADDRESS=127.0.0.1:$port
export HYALOS_NOTARY_TRANSPORT_PUBLIC=$transport HYALOS_NOTARY_SIGNER_PUBLIC=$signer
export HYALOS_NOTARY_AUTHORISATION=$authorisation
export HYALOS_OPERATOR_TRANSPORT_KEY=$operator_key
export HYALOS_ATTEST=$attest
# The guest runs inside the KVM machine: without a kernel, `live` refuses a real run.
export HYALOS_KERNEL=$kernel

# One presentation checked under the real roots. A refusal is a failed run: the check's own line
# goes to standard error and the probe stops, exit 1.
check_presentation() {
    local name=$1 presentation=$2 checked
    if ! checked=$("$attest" check "$presentation" --notary-public "$key_file" --version 5); then
        echo "attest check $name: refused"
        exit 1
    fi
    say "attest check $name: $checked"
}

# Step 5: live, from the output directory, so its chain links are <out>/ledger under this HOME's
# fresh ledger key. Each model call's wall seconds go to <out>/live-wall through a wrapper. The
# operator names kind 1, the chat message, as the one kind the run may perform.
cat > "$out/attest-timed" << EOF
#!/usr/bin/env bash
exec /usr/bin/time -a -o "$out/live-wall" -f '%e' "$attest" "\$@"
EOF
chmod 700 "$out/attest-timed"
live_started=true
(cd "$out" && HYALOS_ATTEST=$out/attest-timed /usr/bin/time -o "$out/timing-wall" -f '%e' \
    "$monitor" live "$guest" "$inputs" "$out/live.record" 1) \
    > "$out/live.out"
while IFS= read -r line; do
    say "live: $line"
    if [[ $line =~ ^committed:\ link\ ([0-9]+)\ in\ the\ public\ log ]]; then
        say "public log link: link ${BASH_REMATCH[1]} in $out/ledger"
    fi
done < "$out/live.out"
say "live wall time: $(< "$out/timing-wall") s"
shopt -s nullglob
presentations=("$out"/live.record.attest/*.presentation)
[ "${#presentations[@]}" -gt 0 ] || { echo "refused: no presentation"; exit 1; }
for presentation in "${presentations[@]}"; do
    check_presentation "${presentation##*/}" "$presentation"
done

# Step 6: the operator's public key, derived from this run's own ledger key as the monitor's
# `public_key` derives it (monitor/src/ledger.rs), never read from the chain links it verifies.
openssl pkey -in "$config/ledger-key.pem" -pubout -out "$out/operator.pub"
say "operator.pub: $out/operator.pub"
say "notary report:"
"$notary" report --dir "$state" --real-wall "$out/live-wall"
