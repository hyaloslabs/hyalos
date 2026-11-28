from hyalos import task

# The issue-triage task, against the SDK generated from ./contract (docs/plans/hyalos-kernel-capsules,
# Slice 8). It keeps every rule of the digest guest (hyalos-os/guest/src/lib.rs) on valid input, so
# where every data record is UTF-8 its notification and result are the digest guest's bytes. The SDK
# skips a record that is not UTF-8 before any question; the digest guest counts it.

MAX_RECORDS = 200
TITLE_MAX = 4096
DIGEST_MAX = 8000
NUMBER_MAX = 4294967295
TRUNC_LINE = b"...truncated\n"


def number(text):
    """A strict decimal issue number of at most NUMBER_MAX, or None."""
    if not text:
        return None
    n = 0
    for c in text:
        if c < "0" or c > "9":
            return None
        n = n * 10 + (ord(c) - 48)
    if n > NUMBER_MAX:
        return None
    return n


def clip(title):
    """The title cut to at most TITLE_MAX UTF-8 bytes at a code-point boundary. A title of at most
    TITLE_MAX // 4 characters is never over, so it is not encoded to find out."""
    if len(title) <= TITLE_MAX // 4:
        return title
    data = title.encode()
    if len(data) <= TITLE_MAX:
        return title
    cut = TITLE_MAX
    while cut > 0 and 0x80 <= data[cut] <= 0xBF:
        cut -= 1
    return data[:cut].decode()


counts = {"bug": 0, "feature": 0, "security": 0, "other": 0}
security = []
total = 0

for record in task.read_inputs()[:MAX_RECORDS]:
    total += 1
    tab = record.find("\t")
    n = number(record[:tab]) if tab > 0 else None
    # Empty, no tab, or a number that is not strict decimal: other, without asking.
    if n is None:
        counts["other"] += 1
        continue
    title = clip(record[tab + 1:])
    label = task.ask.classify(title)
    if label == "security":
        security.append((n, title))
    counts[label] += 1

digest = (
    b"total " + str(total).encode()
    + b" bug " + str(counts["bug"]).encode()
    + b" feature " + str(counts["feature"]).encode()
    + b" security " + str(counts["security"]).encode()
    + b" other " + str(counts["other"]).encode()
    + b"\n"
)

for k in range(len(security)):
    n, title = security[k]
    line = b"#" + str(n).encode() + b" " + title.encode() + b"\n"
    last = k + 1 == len(security)
    # Keep room for the truncation line unless nothing follows this line.
    if len(digest) + len(line) + len(TRUNC_LINE) <= DIGEST_MAX or (
        last and len(digest) + len(line) <= DIGEST_MAX
    ):
        digest += line
    else:
        digest += TRUNC_LINE
        break

task.notify.team(digest)
task.finish("ok " + str(total))
