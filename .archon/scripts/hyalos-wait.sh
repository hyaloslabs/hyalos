#!/usr/bin/env bash
# Waits for a Hyalos task to reach a terminal status: the wait node of
# .archon/workflows/hyalos-os-task.yaml (docs/operations/archon.md).
#
# Usage: hyalos-wait.sh <task>
#
# Every WAIT_INTERVAL seconds (default 30), for at most WAIT_POLLS polls
# (default 120, so 60 minutes), it reads `hyalos status <task> --json`, by that
# task's id only. `hyalos status` needs no agent credential: it runs as you and
# decides nothing. It decides only on a terminal status and reads no result;
# the report node reads job_result. A poll can miss a short state, so only the
# end counts.
#
# Whenever the status or its message changes, it writes one line to stderr:
# the time, the task, the status and who can act now (ADR-0158's waiting
# messages), even while the status stays `working`. Only message forms it
# knows are shown, with their ids and digests checked; any other text is
# replaced by a fixed line, so nothing it cannot vouch for is echoed. A task
# with no message shows its status alone.
#
# Exit codes, with the status on stdout only for 0 and 3:
#   0  the task is completed (it ended; job_result says how, and a failed run
#      ends completed too)
#   3  the task is cancelled
#   4  the status could not be read: an unknown task, an answer that is not
#      the status JSON, or one about another task
#   5  the limit of WAIT_POLLS polls was reached; the Hyalos task keeps waiting
#      until the operator or the agent cancels it
# On 4 and 5 it says how to reconnect to the same task. It never starts,
# stops or cancels anything.
set -u

task=${1:?usage: hyalos-wait.sh <task>}
polls=${WAIT_POLLS:-120}
interval=${WAIT_INTERVAL:-30}

# Reads the status JSON on stdin for the task in argv[1]. Prints three lines:
# the status, what its message means (empty when there is none) and a
# fingerprint of the raw message. Exits 1, printing nothing, on anything else.
read -r -d '' classify <<'PY'
import hashlib, json, re, sys

task = sys.argv[1]
try:
    answer = json.load(sys.stdin)
except ValueError:
    sys.exit(1)
if not isinstance(answer, dict):
    sys.exit(1)
status = answer.get("status")
if status not in ("working", "completed", "failed", "cancelled"):
    sys.exit(1)
# An older answer has no taskId; one that names another task is not this one's.
if "taskId" in answer and str(answer["taskId"]) != task:
    sys.exit(1)
message = answer.get("statusMessage")
if message is None:
    print(status, "", "", sep="\n")
    sys.exit(0)
if not isinstance(message, str):
    sys.exit(1)

H = "[0-9a-f]{64}"
SIGN = rf"the operator to sign program ({H}) \(hyalos os sign \1, in their own terminal\)"
AUTH = rf"the customer's authorisation of hyalOS task ({H}) \(pass_authorisation\)"


def sign(program):
    return f"the operator signs program {program} in their own terminal (hyalos os sign {program})"


def auth(identity):
    return (f"the customer authorises hyalOS task {identity} at their notary, then the agent's "
            f"user passes the identifier (hyalos pass-authorisation {task} <identifier>)")


def meaning(m):
    if g := re.fullmatch(f"waits for {SIGN}, and for {AUTH}", m):
        return f"waiting on two parties: {sign(g[1])}; and {auth(g[2])}"
    if g := re.fullmatch(f"waits for {SIGN}", m):
        return f"waiting on the operator: {sign(g[1])}"
    if g := re.fullmatch(f"waits for {AUTH}", m):
        return f"waiting on the customer and the agent's user: {auth(g[1])}"
    if m == "waits for the hyalOS ledger, then runs":
        return "waiting for the hyalOS ledger; it runs by itself once the ledger is free"
    if m == "waits on a leftover job":
        return "waiting on a leftover job; it retries by itself"
    if g := re.fullmatch(r"running job ([0-9]{1,19})", m):
        return f"running job {g[1]}"
    if m == "its runner stopped, so it is resuming":
        return "its runner had stopped; this read resumed it, and it carries on by itself"
    if g := re.fullmatch(r"its runner stopped with an error, so it waits for the operator "
                         r"\(hyalos run --resume ([0-9]{1,19})\)", m):
        if g[1] != task:
            raise LookupError
        return f"its runner stopped with an error; waiting on the operator (hyalos run --resume {task})"
    if g := re.fullmatch(r"held for the operator's decision \(hyalos approve ([0-9]{1,19})\)", m):
        return f"held; waiting on the operator's decision (hyalos approve {g[1]})"
    if g := re.fullmatch(r"ended ([a-z_]{1,32}) \(([a-z0-9_.]{1,64})\)", m):
        return f"ended {g[1]} ({g[2]})"
    if m in ("cancelled", "cancelled (agent)"):
        return m
    if m.startswith("cancelled (operator, "):
        return "cancelled by the operator"
    return f"a status message this script does not know (read it with: hyalos status {task})"


try:
    shown = meaning(message)
except LookupError:
    sys.exit(1)
print(status, shown, hashlib.sha256(message.encode()).hexdigest(), sep="\n")
PY

reconnect() {
  echo "to follow task $task again, run: bash .archon/scripts/hyalos-wait.sh $task" >&2
  echo "(or hyalos status $task --json; once it ends, hyalos result $task --json)" >&2
}

if [[ ! $task =~ ^[0-9]{1,19}$ ]]; then
  echo "cannot read the status of that task: a task id is a number" >&2
  exit 4
fi

last=""
status=""
for ((i = 1; i <= polls; i++)); do
  if ! answer=$(hyalos status "$task" --json) \
    || ! parsed=$(printf '%s' "$answer" | python3 -I -c "$classify" "$task" 2>/dev/null); then
    echo "cannot read the status of task $task" >&2
    reconnect
    exit 4
  fi
  status=$(sed -n 1p <<<"$parsed")
  shown=$(sed -n 2p <<<"$parsed")
  seen="$status $(sed -n 3p <<<"$parsed")"
  if [ "$seen" != "$last" ]; then
    echo "$(date -u +%H:%M:%S) task $task: $status${shown:+ — $shown}" >&2
    last=$seen
  fi
  case "$status" in
    completed) echo completed; exit 0 ;;
    cancelled) echo cancelled; exit 3 ;;
  esac
  if ((i < polls)); then sleep "$interval"; fi
done
echo "task $task is still ${status:-working} after $polls polls; it keeps waiting" >&2
reconnect
exit 5
