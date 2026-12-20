#!/usr/bin/env bash
# Waits for a Hyalos task to reach a terminal status: the wait node of
# .archon/workflows/hyalos-os-task.yaml (docs/operations/archon.md).
#
# Usage: hyalos-wait.sh <task>
#
# Every WAIT_INTERVAL seconds (default 30), for at most WAIT_POLLS polls
# (default 120, so 60 minutes), it reads .status of `hyalos status <task> --json`.
# `hyalos status` needs no agent credential: it runs as you and decides nothing.
# It decides only on a terminal status and reads no result; the report node
# reads job_result. A poll can miss a short state, so only the end counts.
#
# Exit codes:
#   0  the task is completed (it ended; job_result says how)
#   3  the task is cancelled
#   4  the status could not be read (an unknown task, or an answer that is not
#      the status JSON)
#   5  the limit of WAIT_POLLS polls was reached; the Hyalos task keeps waiting
#      until the operator or the agent cancels it
set -u

task=${1:?usage: hyalos-wait.sh <task>}
polls=${WAIT_POLLS:-120}
interval=${WAIT_INTERVAL:-30}
last=""

for ((i = 1; i <= polls; i++)); do
  if ! answer=$(hyalos status "$task" --json) \
    || ! status=$(printf '%s' "$answer" | python3 -c 'import json, sys; print(json.load(sys.stdin)["status"])' 2>/dev/null); then
    echo "cannot read the status of task $task" >&2
    exit 4
  fi
  if [ "$status" != "$last" ]; then
    echo "$(date -u +%H:%M:%S) task $task: $status" >&2
    last=$status
  fi
  case "$status" in
    completed) echo completed; exit 0 ;;
    cancelled) echo cancelled; exit 3 ;;
  esac
  if ((i < polls)); then sleep "$interval"; fi
done
echo "task $task is still $last after $polls polls" >&2
exit 5
