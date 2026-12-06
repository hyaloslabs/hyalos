#!/usr/bin/env bash
# The operator's measured run on the one-process path (Slice 10 of docs/plans/hyalos-kernel-capsules,
# ADR-023, ADR-025, ADR-026 of that pack). An executor never runs it: it sends real requests through
# the operator's provider credential, writes a public log link and posts one public issue comment.
#
#   bash attest/probes/one_process.sh <notary state dir> <notary public key file>
#   bash attest/probes/one_process.sh --print-task
#
# Run from hyalos-os, as the developer's setup gives it: HOME is a fresh measurement home outside the
# repository, its bindings file binds kind 0 to the issue and the token's file, and XDG_STATE_HOME is
# set. The notary runs on this machine, on the state directory the
# customer set up (its signing key, a fresh canary pass and `<state>/authorisation`); its signing key
# is the file given, from `notary public`, never the notary's own output. `--print-task` prints the
# task identity the customer authorises, and reads no key and opens no session.
set -euo pipefail
usage="usage: one_process.sh <notary state dir> <notary public key file> | one_process.sh --print-task"
print_task=false
if [ $# -eq 1 ] && [ "$1" = --print-task ]; then
    print_task=true
elif [ $# -ne 2 ]; then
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
contract=$os/tasks/triage/contract
guest=$root/spikes/438/guests/micropython.wasm
kernel=$os/kernel-image/target/x86_64-unknown-none/release/hyalos-kernel
notary=$os/target/release/notary
canary=$os/target/release/canary
config=$HOME/.config/hyalos-spike
operator_key=$config/operator-transport.key
port=7047
# The triage contract's canonical bytes hold no spaces, so its record_bytes is matched as written.
record_bytes=$(grep -o '"record_bytes":[0-9]*' "$contract")
record_bytes=${record_bytes#*:}
# The three closed types, as one argument each; the choice is the triage contract's schema 0 type.
BOOL='{"type":"bool"}'
INT='{"type":"int","min":0,"max":9}'
CHOICE='{"type":"choice","choices":["bug","feature","security","other"]}'
QUESTION='The build fails on a clean checkout'

# Step 2: every check before any session, each refusal one fixed line and exit 2.
if ! $print_task; then
    state=$1 key_file=$2
    [ -n "${XDG_STATE_HOME:-}" ] || refuse "refused: XDG_STATE_HOME is not set"
    [ -f "$key_file" ] && [ -r "$key_file" ] || refuse "refused: cannot read the notary key file"
    mapfile -t key_lines < "$key_file"
    if [ "${#key_lines[@]}" -ne 1 ] || ! [[ ${key_lines[0]} =~ ^0[23][0-9a-f]{64}$ ]]; then
        refuse "refused: the notary key file is not one line of 66 hex characters"
    fi
    signer=${key_lines[0]}
    [ -s "$config/anthropic.key" ] || refuse "refused: no provider credential"
    [ -s "$state/authorisation" ] || refuse "refused: no authorisation file"
    # The operator's binding of kind 0, the issue comment, to its issue and its token's file.
    [ -f "$config/bindings" ] || refuse "refused: no bindings file"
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

# Step 3: this script's own builds, outside the repository's target directory, and the input.
out=${XDG_STATE_HOME:-$HOME/.local/state}/hyalos-measure/$(date -u +%Y%m%dT%H%M%SZ)-one-process
mkdir -p "${out%/*}"
mkdir -m 700 "$out"
build_monitor="cargo build --release --locked -p task-kernel --features test-trust --target-dir $out/target"
build_attest="cargo build --release --locked -p attest --bin attest --target-dir $out/target"
build_connect="cargo build --release --locked -p hyalos-connect --bins --target-dir $out/target"
say "output: $out"
say "build: $build_monitor"
(cd "$os" && cargo build --release --locked -p task-kernel --features test-trust --target-dir "$out/target") >&2
say "build: $build_attest"
(cd "$os" && cargo build --release --locked -p attest --bin attest --target-dir "$out/target") >&2
# The effect tools, beside the monitor, the only place it takes them from.
say "build: $build_connect"
(cd "$os" && cargo build --release --locked -p hyalos-connect --bins --target-dir "$out/target") >&2
monitor=$out/target/release/task-kernel
attest=$out/target/release/attest
(cd "$root" && bash hyalos-os/tasks/triage/measure-accepts.sh input 200 "$record_bytes" "$out/input") >&2
task_out=$("$monitor" task "$guest" "$out/input")
task=${task_out%%$'\n'*}
if $print_task; then
    printf '%s\n' "$task"
    exit 0
fi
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
                    [[ $line == "sent: "* ]] && echo "failed run: comment ${line#sent: }"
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
start_notary() {
    coproc NOTARY { "$notary" --listen "127.0.0.1:$port" --dir "$state" --operator-transport-public "$operator_public" --stop-on-stdin-close; }
    notary_pid=$NOTARY_PID
    read -r -t 30 -u "${NOTARY[0]}" _ announced
    read -r -t 5 -u "${NOTARY[0]}" _ transport
    read -r -t 5 -u "${NOTARY[0]}" _ _listening
    say "notary signing line (not used as the key): $announced"
}
start_notary

export HYALOS_NOTARY_ADDRESS=127.0.0.1:$port
export HYALOS_NOTARY_TRANSPORT_PUBLIC=$transport HYALOS_NOTARY_SIGNER_PUBLIC=$signer
export HYALOS_NOTARY_AUTHORISATION=$authorisation
export HYALOS_OPERATOR_TRANSPORT_KEY=$operator_key
export HYALOS_ATTEST=$attest
# The guest runs inside the KVM machine: without a kernel, `live` refuses a real repository.
export HYALOS_KERNEL=$kernel

# A run of its own: an intent link naming the authorised task, with a fresh nonce, in the hex `ask`
# takes. The notary serves it only because it names that task (ADR-0152).
run_id() {
    local nonce
    nonce=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
    printf '{"v":5,"kind":"intent","task":"%s","nonce":"%s"}' "$task" "$nonce" | od -An -tx1 | tr -d ' \n'
}

# One presentation checked under the real roots. A refusal (`root`, `notary` or `template`) is a
# failed run: the check's own line goes to standard error and the probe stops, exit 1.
check_presentation() {
    local name=$1 presentation=$2 checked
    if ! checked=$("$attest" check "$presentation" --notary-public "$key_file" --version 5); then
        echo "attest check $name: refused"
        exit 1
    fi
    say "attest check $name: $checked"
}

# One attested call under a run of its own and its check under the real roots. A reply outside its
# type is `out-of-type`, which stops the probe before live.
ask_and_check() {
    local name=$1 type=$2 question=$3 timing=${4:-}
    local presentation=$out/$name.presentation said
    local ask=("$attest" ask "$presentation" "$(run_id)" 0 "$type")
    if [ -n "$timing" ]; then ask=(/usr/bin/time -o "$timing" -f '%e' "${ask[@]}"); fi
    if ! said=$("${ask[@]}" < "$question"); then
        if [ "$said" = out-of-type ]; then
            echo "probe $name: refused: out of type"
        else
            echo "probe $name: ask refused: $said"
        fi
        exit 1
    fi
    say "probe $name: $(printf '%s' "$said" | sed 's/"response_id":"[^"]*"/"response_id":"…"/')"
    check_presentation "$name" "$presentation"
}

# Step 5: the timing call, on the largest title the triage task asks on its largest input.
printf -v pad '%*s' $((record_bytes - 2 - 10)) ''
printf 'security: %s' "${pad// /a}" > "$out/title.txt"
ask_and_check timing "$CHOICE" "$out/title.txt" "$out/timing-call"
say "timing call: $(< "$out/timing-call") s wall (operator side), sha256 $(sha256sum "$out/timing-call" | cut -d' ' -f1)"

# Step 6: the three closed-type probes, on one fixed question.
printf '%s' "$QUESTION" > "$out/question.txt"
ask_and_check bool "$BOOL" "$out/question.txt"
ask_and_check int "$INT" "$out/question.txt"
ask_and_check choice "$CHOICE" "$out/question.txt"

# Step 7: restart the notary, so its report covers live only.
eval "exec ${NOTARY[1]}>&-"
wait "$notary_pid" || true
notary_pid=
start_notary

# Step 8: live last, from the output directory, so its chain is <out>/ledger under this HOME's fresh
# ledger key. Each model call's wall seconds go to <out>/live-wall through a wrapper.
cat > "$out/attest-timed" << EOF
#!/usr/bin/env bash
exec /usr/bin/time -a -o "$out/live-wall" -f '%e' "$attest" "\$@"
EOF
chmod 700 "$out/attest-timed"
live_started=true
(cd "$out" && HYALOS_ATTEST=$out/attest-timed /usr/bin/time -o "$out/timing-wall" -f '%e' \
    "$monitor" live "$guest" "$out/input" "$out/live.record" 0) \
    > "$out/live.out"
while IFS= read -r line; do
    say "live: $line"
    if [[ $line =~ ^committed:\ link\ ([0-9]+)\ in\ the\ public\ log ]]; then
        say "public log link: link ${BASH_REMATCH[1]} in $out/ledger"
    fi
    if [[ $line == "sent: "* ]]; then say "comment: ${line#sent: }"; fi
done < "$out/live.out"
say "live wall time: $(< "$out/timing-wall") s"
shopt -s nullglob
presentations=("$out"/live.record.attest/*.presentation)
[ "${#presentations[@]}" -gt 0 ] || { echo "refused: no presentation"; exit 1; }
for presentation in "${presentations[@]}"; do
    check_presentation "${presentation##*/}" "$presentation"
done
say "notary report:"
"$notary" report --dir "$state" --real-wall "$out/live-wall"
