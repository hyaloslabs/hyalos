from hyalos import task

# The dependency-advisory triage task, against the SDK generated from ./contract
# (docs/plans/hyalos-kernel-connectors, Slice 10). Each data record is one (declared entry,
# advisory) pair, as hyalos-source-osv writes it: `<id>\t<ecosystem>\t<name>\t<version>\t<severity>\t
# <summary>`. Each is asked one `priority` question, whose text is the advisory id and its severity
# only, so the model never sees the summary. Then one summary goes to the chat kind: the count of
# each answer, in pairs, then the `patch-now` ids, each once.

MAX_RECORDS = 200
SUMMARY_MAX = 1800
TRUNC_LINE = "...truncated\n"

counts = {"patch-now": 0, "patch-this-week": 0, "track": 0}
patch_now = []
total = 0

for record in task.read_inputs()[:MAX_RECORDS]:
    total += 1
    fields = record.split("\t")
    # A record that is not six fields is not the connector's: track, without asking.
    if len(fields) != 6:
        counts["track"] += 1
        continue
    advisory, severity = fields[0], fields[4]
    answer = task.ask.priority(advisory + " " + severity)
    counts[answer] += 1
    if answer == "patch-now" and advisory not in patch_now:
        patch_now.append(advisory)

summary = (
    "patch-now: " + str(counts["patch-now"]) + "\n"
    + "patch-this-week: " + str(counts["patch-this-week"]) + "\n"
    + "track: " + str(counts["track"]) + "\n"
    + "patch-now ids:\n"
)

for k in range(len(patch_now)):
    line = patch_now[k] + "\n"
    last = k + 1 == len(patch_now)
    # Keep room for the truncation line unless nothing follows this line.
    if len(summary) + len(line) + len(TRUNC_LINE) <= SUMMARY_MAX or (
        last and len(summary) + len(line) <= SUMMARY_MAX
    ):
        summary += line
    else:
        summary += TRUNC_LINE
        break

task.chat.post(summary.encode())
task.finish("ok " + str(total))
