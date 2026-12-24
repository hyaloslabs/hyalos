#!/usr/bin/env python3
"""Compares and scores the preview's controlled series of installed advisory runs.

    python3 -I preview/trials.py compare --series <file> --attempt <n> --candidate <label>
        --environment <label> --client <label> --set <dir> --guest <file>
        --authorised <identity> --program <digest> --posts <file>
        (--result <file> --show <file> --run <dir> --audit-exit <n>
         | --unavailable <what> [--result <file>] [--show <file>] [--audit-exit <n>])
        [--launched <time>] [--identified <time>] [--finished <time>] [--date <yyyy-mm-dd>]
    python3 -I preview/trials.py reconcile --series <file> --attempt <n>
    python3 -I preview/trials.py score --series <file>
    python3 -I preview/trials.py publish --series <file>
    python3 -I preview/trials.py altered --run <dir> --verifier <abs path> --links <dir>
        --operator-public <file> --notary-public <file> --guest <file>
    python3 -I preview/trials.py bounds --inputs <file> --contract <file>

Slice 7 of docs/plans/hyalos-preview (S-07.1); the guide is
docs/operations/hyalos-preview-evidence.md. It decides nothing, sends nothing and starts no run:
the operator and the customer run every step that does, and give this script what they saw.

`compare` checks one attempt privately and appends its row to the series, a private file of the
operator's: the job's outcome, the authorised identity and program against the result, the record
and `hyalos os show`, the record's SHA-256, the guest's bytes, every input the record holds against
the run's framed inputs file, the first three against the set's contract, SDK and script, and the
one new post at the test destination against the record's receipt and the message Discord's
formatter makes of its body (`hyalos-os/connect/src/discord.rs`). `--posts` is the operator's own
note of every post that reached the destination between their checkpoints before the launch and
after the result, as a JSON list of `{"id": ..., "content": ...}`. `--audit-exit` is the customer's
`hyalos-verify` exit on the original record. A failed attempt is recorded like any other: it breaks
the streak, and nothing is retried. An attempt whose evidence does not exist (a refused start, an
outage, a job that wrote no record) is recorded with `--unavailable <what>`, under its own number;
a post with no record to match it stops the series. Each attempt must follow the last. An attempt whose delivery was
missing, doubled or not the expected one stops the series (exit 2) until the operator has
reconciled it at the destination and said so with `reconcile`.

`score` counts consecutive qualifying attempts, on one candidate, environment and client path. A
gap in the attempt numbers, or a v1 task, job, receipt or record used twice anywhere in the series,
breaks the streak. M2 needs ten in a row; M1 needs every measured launch to reach all three
identifiers in under 600 seconds, and an unmeasured one rules out a blanket pass. `publish` prints
the rows with no receipt, post or path: the trial reference, the receipt's verdict and the rest.

`altered` copies a record and its sidecars twice, changes one hex digit of one copy's first input,
and runs the customer's verifier on both in a clean environment. It passes only if the verifier
passes the unaltered copy (0), so the keys, links and guest are right, refuses the altered one (1),
and the original's SHA-256 is unchanged.

`bounds` checks a framed inputs file, such as a fresh `hyalos os fetch` before an attempt, against
its contract's `accepts` limits, as `Contract::accepts` does (`hyalos-os/audit/src/contract.rs`).

Exit 0 when the attempt qualifies, M2 is met, the altered copy is refused or the inputs are inside
the bounds; 1 when not;
2 when the series must stop or the evidence cannot be read.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

sys.dont_write_bytecode = True

STREAK = 10
M1_SECONDS = 600
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
FRAMING = b"hyalos.inputs/2\n"
TASK_FILES = ("contract", "sdk.py", "script.py")
# The message hyalos-os/connect/src/discord.rs makes of a body: its HEADER, a blank line, and the
# body in a `text` code block. test_trials.py holds these to that file.
HEADER = "Summary sent by one bounded task on hyalOS."
FENCE = "```"
RECEIPT = re.compile(r"discord:([0-9]{1,20})\Z")
SHOW_JOB = re.compile(r"job ([0-9]+) ([A-Za-z]+) ")
SHOW_TASK = re.compile(r"task ([0-9]+) ")
# A code record's cap, `SOURCE_CAP` in hyalos-os/audit/src/contract.rs.
SOURCE_CAP = 16_384
# What an attempt with no evidence lacks, for `compare --unavailable`.
UNAVAILABLE = ("start", "result", "show", "record", "guest", "inputs", "audit")
# The verdicts a delivery can have. Only `one` qualifies; `no_effect` is a run that posted
# nothing, with nothing at the destination. The rest stop the series until reconciled.
DELIVERED = "one"
STOPS = ("none", "several", "other", "altered", "unexpected")


class Unreadable(Exception):
    pass


def sha256(path):
    try:
        return hashlib.sha256(Path(path).read_bytes()).hexdigest()
    except OSError:
        raise Unreadable(f"{path} cannot be read") from None


def message(body):
    """Discord's formatter, `discord::message`: None where it refuses the body."""
    if FENCE in body:
        return None
    text = f"{HEADER}\n\n{FENCE}text\n{body}\n{FENCE}"
    return text if len(text) <= 2000 else None


def framed(path):
    """The records of a `hyalos.inputs/2` file, or None unless the whole file is that framing."""
    data = Path(path).read_bytes()
    if not data.startswith(FRAMING) or len(data) < len(FRAMING) + 4:
        return None
    (count,) = struct.unpack(">I", data[len(FRAMING):len(FRAMING) + 4])
    at, out = len(FRAMING) + 4, []
    for _ in range(count):
        if at + 4 > len(data):
            return None
        (size,) = struct.unpack(">I", data[at:at + 4])
        at += 4
        out.append(data[at:at + size])
        at += size
    return out if at == len(data) else None


def show_facts(text):
    """What `hyalos os show` says: its jobs, and the lines naming the task, program and record and
    the outcome of the job's link."""
    jobs, named = [], {}
    for line in text.splitlines():
        t = SHOW_TASK.match(line + " ")
        if t:
            named.setdefault("task", []).append(int(t.group(1)))
        m = SHOW_JOB.match(line + " ")
        if m:
            jobs.append((int(m.group(1)), m.group(2)))
        for key in ("hyalos task", "program", "record", "link"):
            if line.startswith(key + " "):
                named.setdefault(key, []).append(line[len(key) + 1:].strip())
    return jobs, named


def read_json(path):
    try:
        return json.loads(Path(path).read_text())
    except (OSError, ValueError):
        raise Unreadable(f"{path} cannot be read as JSON") from None


def checks(args):
    """The reasons one attempt does not qualify, and the facts its row keeps."""
    why, facts = [], {}
    result = read_json(args.result)
    if not isinstance(result, dict):
        raise Unreadable(f"{args.result} is not a result")
    try:
        show = Path(args.show).read_text()
    except (OSError, UnicodeError):
        raise Unreadable(f"{args.show} cannot be read") from None
    run = Path(args.run)
    record_path = run / "record"
    record = read_json(record_path)
    if not isinstance(record, dict):
        raise Unreadable(f"{record_path} is not a record")
    jobs, named = show_facts(show)
    task = result.get("task")
    facts["task"] = task if type(task) is int else None
    if named.get("task") != [facts["task"]]:
        why.append("task.mismatch")
    facts["job"] = jobs[0][0] if len(jobs) == 1 else None
    if len(jobs) != 1:
        why.append("job.not_one")
    elif jobs[0][1] != "Succeeded" or result.get("outcome") != "succeeded":
        why.append("job.not_succeeded")
    # A succeeded result names the identity, program and record; a failed one names none of them,
    # so `os show` and the record stand alone there, and the failure is the reason it does not count.
    succeeded = result.get("outcome") == "succeeded"
    def agrees(field, value):
        return result.get(field) == value if succeeded or field in result else True
    identity, program = args.authorised, args.program
    if not (HEX64.match(identity) and agrees("hyalos_task", identity)
            and record.get("task") == identity and named.get("hyalos task") == [identity]):
        why.append("identity.mismatch")
    if not (HEX64.match(program) and agrees("program", program)
            and named.get("program") == [program]):
        why.append("program.mismatch")
    digest = sha256(record_path)
    facts["record_sha256"] = digest
    if not (agrees("record_sha256", digest) and named.get("record") == [digest]):
        why.append("record.hash_mismatch")
    if named.get("link") != ["os.ok"]:
        why.append("link.not_ok")
    if (succeeded or "record" in result) and (not isinstance(result.get("record"), str) or
                                               Path(result["record"]).resolve()
                                               != record_path.resolve()):
        why.append("record.not_this_run")
    guest = run / "guest"
    try:
        same = guest.read_bytes() == Path(args.guest).read_bytes()
    except OSError:
        raise Unreadable("the run's or the trusted guest cannot be read") from None
    if not same or record.get("guest_sha256") != sha256(args.guest):
        why.append("guest.mismatch")
    try:
        inputs = framed(run / "inputs")
    except OSError:
        raise Unreadable(f"{run / 'inputs'} cannot be read") from None
    held = record.get("inputs_hex")
    try:
        held = [bytes.fromhex(h) for h in held] if isinstance(held, list) else None
    except (TypeError, ValueError):
        held = None
    if inputs is None:
        why.append("inputs.framing")
    elif held != inputs:
        why.append("inputs.mismatch")
    try:
        task = [(Path(args.set) / "tasks" / "advisories" / f).read_bytes() for f in TASK_FILES]
    except OSError:
        raise Unreadable(f"{args.set} has no advisories task") from None
    if not held or held[:3] != task:
        why.append("files.mismatch")
    try:
        guest_bytes = Path(args.guest).read_bytes()
    except OSError:
        raise Unreadable("the trusted guest cannot be read") from None
    facts["set_sha256"] = hashlib.sha256(b"".join(
        hashlib.sha256(part).digest() for part in task + [guest_bytes])).hexdigest()
    verdict, receipt = delivery(record, args.posts)
    facts["delivery"], facts["receipt"] = verdict, receipt
    if verdict != DELIVERED:
        why.append("delivery." + verdict)
    facts["audit"] = args.audit_exit
    if args.audit_exit != 0:
        why.append({1: "audit.refused", 2: "audit.inconclusive"}.get(args.audit_exit,
                                                                       "audit.unknown"))
    return why, facts


def delivery(record, posts_path):
    """The verdict on the one post this run should have made, and the receipt it names."""
    posts = read_json(posts_path)
    if not (isinstance(posts, list) and all(isinstance(p, dict) for p in posts)):
        raise Unreadable(f"{posts_path} is not a list of posts")
    effects = record.get("effects")
    if not (isinstance(effects, list) and len(effects) == 1 and isinstance(effects[0], dict)
            and effects[0].get("kind") == 1):
        return ("unexpected" if posts else "no_effect"), None
    m = RECEIPT.match(str(effects[0].get("receipt")))
    try:
        body = bytes.fromhex(effects[0].get("body_hex")).decode("utf-8")
    except (TypeError, ValueError, AttributeError):
        body = None
    if not m or body is None or message(body) is None:
        return ("unexpected" if posts else "no_effect"), None
    if not posts:
        return "none", m.group(0)
    if len(posts) > 1:
        return "several", m.group(0)
    if str(posts[0].get("id")) != m.group(1):
        return "other", m.group(0)
    if posts[0].get("content") != message(body):
        return "altered", m.group(0)
    return DELIVERED, m.group(0)


def seconds(start, end):
    if not start or not end:
        return None
    try:
        a, b = (datetime.fromisoformat(t.replace("Z", "+00:00")) for t in (start, end))
    except ValueError:
        raise Unreadable("a time is not ISO 8601") from None
    if a.tzinfo is None or b.tzinfo is None:
        raise Unreadable("a time has no zone")
    if b < a:
        raise Unreadable("a time is before the launch")
    return round((b - a).total_seconds(), 1)


def load(series):
    path = Path(series)
    if not path.exists():
        return []
    rows = []
    try:
        for line in path.read_text().splitlines():
            if line.strip():
                rows.append(json.loads(line))
    except (OSError, ValueError):
        raise Unreadable(f"{series} cannot be read") from None
    if not all(is_row(r) for r in rows):
        raise Unreadable(f"{series} holds a row that is not an attempt")
    return rows


# A row's fields and their types; None stands for a field that may be empty.
ROW = {"attempt": (int,), "date": (str,), "candidate": (str,), "environment": (str,),
       "client": (str,), "qualifies": (bool,), "why": (list,), "delivery": (str,),
       "task": (int, None), "job": (int, None), "record_sha256": (str, None),
       "receipt": (str, None), "audit": (int, None), "to_identifiers": (int, float, None),
       "to_result": (int, float, None), "set_sha256": (str, None)}


def is_row(r):
    if not isinstance(r, dict) or not all(k in r for k in ROW):
        return False
    if not all(any(v is None if t is None else type(v) is t for t in ROW[k])
               for k, v in ((k, r[k]) for k in ROW)):
        return False
    return all(type(w) is str for w in r["why"]) and type(r.get("reconciled", False)) is bool


def save(series, rows):
    path = Path(series)
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix=".series-")
    try:
        with os.fdopen(fd, "w") as f:
            f.writelines(json.dumps(r, sort_keys=True) + "\n" for r in rows)
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    except BaseException:
        os.unlink(tmp)
        raise


def unreconciled(rows):
    return [r["attempt"] for r in rows if r.get("delivery") in STOPS and not r.get("reconciled")]


def compare(args):
    rows = load(args.series)
    stopped = unreconciled(rows)
    if stopped:
        return stop(f"attempt {stopped[0]}'s delivery is not reconciled: check the destination, "
                    "then run reconcile; resend nothing")
    expected = rows[-1]["attempt"] + 1 if rows else 1
    if args.attempt != expected:
        return stop(f"the next attempt is {expected}, in order")
    if args.unavailable:
        why, facts = absent(args)
    else:
        missing = [n for n in ("result", "show", "run", "audit_exit") if getattr(args, n) is None]
        if missing:
            return stop(f"--{missing[0].replace('_', '-')} is needed, or --unavailable <what> for "
                        "an attempt whose evidence does not exist")
        try:
            why, facts = checks(args)
        except Unreadable as e:
            return stop(f"{e}; nothing was recorded. If this attempt's evidence does not exist, "
                        "record it with --unavailable <what>")
    row = {"attempt": args.attempt, "date": args.date, "candidate": args.candidate,
           "environment": args.environment, "client": args.client, "qualifies": not why,
           "why": why, "to_identifiers": seconds(args.launched, args.identified),
           "to_result": seconds(args.launched, args.finished), **facts}
    save(args.series, rows + [row])
    print(public(row))
    if row["delivery"] in STOPS:
        return stop(f"attempt {args.attempt}'s delivery is {row['delivery']}: check the destination "
                    "and reconcile before another trial; resend nothing")
    return 0 if not why else 1


def absent(args):
    """An attempt whose evidence does not exist: it does not count, and a post stops the series."""
    posts = read_json(args.posts)
    if not (isinstance(posts, list) and all(isinstance(p, dict) for p in posts)):
        raise Unreadable(f"{args.posts} is not a list of posts")
    task = job = None
    try:
        task = read_json(args.result).get("task") if args.result else None
    except (Unreadable, AttributeError):
        pass
    try:
        jobs = show_facts(Path(args.show).read_text())[0] if args.show else []
        job = jobs[0][0] if len(jobs) == 1 else None
    except (OSError, UnicodeError):
        pass
    return [f"evidence.{args.unavailable}_unavailable"], {
        "task": task if type(task) is int else None, "job": job, "record_sha256": None,
        "receipt": None, "delivery": "unexpected" if posts else "no_effect",
        "audit": args.audit_exit, "set_sha256": None}


def reconcile(args):
    rows = load(args.series)
    for r in rows:
        if r["attempt"] == args.attempt and r.get("delivery") in STOPS:
            r["reconciled"] = True
            save(args.series, rows)
            print(f"attempt {args.attempt}: reconciled; it still does not count")
            return 0
    return stop(f"attempt {args.attempt} has no delivery to reconcile")


def streaks(rows):
    """Each attempt's place in its run of qualifying attempts (0 when it breaks the streak)."""
    seen = {k: {} for k in ("task", "job", "receipt", "record_sha256")}
    for r in rows:
        for k in seen:
            if r.get(k) is not None:
                seen[k].setdefault(r[k], []).append(r["attempt"])
    out, run, last, frame = [], 0, 0, None
    for r in rows:
        reused = [k for k in seen if r.get(k) is not None and len(seen[k][r[k]]) > 1]
        same = (r.get("candidate"), r.get("environment"), r.get("client"), r.get("set_sha256"))
        if r["attempt"] != last + 1 or r.get("qualifies") is not True or r.get("why") or reused \
                or r.get("job") is None or r.get("audit") != 0 or r.get("delivery") != DELIVERED:
            run = 0
        elif same != frame:
            run = 1
        else:
            run += 1
        if run:
            frame = same
        out.append((r, run, reused))
        last = r["attempt"]
    return out


def score(args):
    rows = load(args.series)
    if not rows:
        return stop("the series is empty")
    if unreconciled(rows):
        return stop(f"attempt {unreconciled(rows)[0]}'s delivery is not reconciled")
    scored = streaks(rows)
    best = max(run for _, run, _ in scored)
    for r, run, reused in scored:
        if reused:
            print(f"attempt {r['attempt']}: reuses its {', '.join(sorted(reused))}")
    m1 = {}
    for r in rows:
        m1.setdefault(r.get("client"), []).append(r.get("to_identifiers"))
    for client, times in sorted(m1.items(), key=lambda kv: str(kv[0])):
        measured = [t for t in times if t is not None]
        if len(measured) < len(times):
            verdict = f"not passed: {len(times) - len(measured)} launch(es) unmeasured"
        elif max(measured) < M1_SECONDS:
            verdict = f"passed: slowest {max(measured)} s"
        else:
            verdict = f"not passed: slowest {max(measured)} s"
        print(f"M1 {client}: {verdict}")
    print(f"streak: {scored[-1][1]} now, {best} at most, of {len(rows)} attempts")
    met = best >= STREAK
    print(f"M2: {'met' if met else 'not met'}: {STREAK} consecutive qualifying attempts needed")
    return 0 if met else 1


def public(row):
    why = ", ".join(row["why"]) or "-"
    def t(v):
        return "unmeasured" if v is None else f"{v} s"
    return (f"| {row['attempt']} | {row['date']} | {row['client']} | {row['task']} | {row['job']} "
            f"| {'yes' if row['qualifies'] else 'no'} | {row['delivery']} | {row['audit']} "
            f"| {t(row['to_identifiers'])} | {t(row['to_result'])} | {why} |")


def publish(args):
    rows = load(args.series)
    print("| Attempt | Date | Client | v1 task | Job | Counts | Receipt | Audit | To identifiers "
          "| To result | Why not |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    for r in rows:
        print(public(r))
    return 0


def altered(args):
    verifier = Path(args.verifier)
    if not verifier.is_absolute():
        return stop("the verifier must be named by an absolute path")
    run = Path(args.run)
    before = sha256(run / "record")
    record = read_json(run / "record")
    held = record.get("inputs_hex") if isinstance(record, dict) else None
    if not (isinstance(held, list) and held and isinstance(held[0], str)
            and re.fullmatch(r"(?:[0-9a-f]{2})+", held[0])):
        return stop("the record holds no input to change")
    codes = {}
    with tempfile.TemporaryDirectory() as tmp:
        for name in ("unaltered", "altered"):
            copy = Path(tmp) / name
            try:
                copy.mkdir()
                shutil.copy2(run / "record", copy / "record")
                for side in ("record.attest", "record.salt"):
                    src = run / side
                    if src.is_dir():
                        shutil.copytree(src, copy / side)
                    elif src.exists():
                        shutil.copy2(src, copy / side)
                if name == "altered":
                    first = held[0]
                    record["inputs_hex"][0] = ("1" if first[0] != "1" else "2") + first[1:]
                    (copy / "record").write_text(json.dumps(record, indent=2))
                codes[name] = subprocess.run(
                    [str(verifier), str(copy / "record"), args.links, "--operator-public",
                     args.operator_public, "--notary-public", args.notary_public, "--guest",
                     args.guest],
                    env={"PATH": "/usr/bin:/bin"}, stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode
            except OSError:
                return stop(f"the {name} copy could not be made or verified")
    after = sha256(run / "record")
    print(f"unaltered copy: verifier exit {codes['unaltered']}; altered copy: verifier exit "
          f"{codes['altered']}; original {'unchanged' if after == before else 'CHANGED'}")
    return 0 if codes == {"unaltered": 0, "altered": 1} and after == before else 1


def bounds(args):
    """Whether a framed inputs file is inside its contract's `accepts` limits."""
    try:
        records = framed(args.inputs)
        contract_bytes = Path(args.contract).read_bytes()
    except OSError:
        raise Unreadable("the inputs or the contract cannot be read") from None
    contract = read_json(args.contract)
    accepts = contract.get("accepts") if isinstance(contract, dict) else None
    limits = [accepts.get(k) if isinstance(accepts, dict) else None
              for k in ("records", "record_bytes", "bytes")] + [
        contract.get("code") if isinstance(contract, dict) else None]
    if not all(type(v) is int and v >= 0 for v in limits):
        raise Unreadable(f"{args.contract} has no accepts limits")
    most, each, total, code = limits
    if records is None:
        print("outside: the inputs are not one hyalos.inputs/2 framing")
        return 1
    if not records or records[0] != contract_bytes:
        print("outside: the first input is not this contract")
        return 1
    after = records[1:]
    data = after[code:]
    print(f"{len(data)} data records of at most {most}; the largest {max(map(len, data), default=0)} "
          f"bytes of at most {each}; {sum(map(len, data))} bytes of at most {total}")
    inside = (len(after) >= code and all(len(c) <= SOURCE_CAP for c in after[:code])
              and len(data) <= most and all(len(d) <= each for d in data)
              and sum(map(len, data)) <= total)
    print("inside the contract's bounds" if inside else
          "outside the contract's bounds: the run would fail its input limit")
    return 0 if inside else 1


def stop(why):
    print(f"stop: {why}", file=sys.stderr)
    return 2


def main(argv):
    p = argparse.ArgumentParser(prog="trials.py")
    sub = p.add_subparsers(dest="command", required=True)
    c = sub.add_parser("compare")
    for name in ("series", "candidate", "environment", "client", "set", "guest", "authorised",
                 "program", "posts"):
        c.add_argument("--" + name, required=True)
    for name in ("result", "show", "run"):
        c.add_argument("--" + name)
    c.add_argument("--unavailable", choices=UNAVAILABLE)
    c.add_argument("--attempt", type=int, required=True)
    c.add_argument("--audit-exit", type=int)
    for name in ("launched", "identified", "finished"):
        c.add_argument("--" + name)
    c.add_argument("--date", default=datetime.now(timezone.utc).date().isoformat())
    r = sub.add_parser("reconcile")
    r.add_argument("--series", required=True)
    r.add_argument("--attempt", type=int, required=True)
    for name in ("score", "publish"):
        sub.add_parser(name).add_argument("--series", required=True)
    a = sub.add_parser("altered")
    for name in ("run", "verifier", "links", "operator-public", "notary-public", "guest"):
        a.add_argument("--" + name, required=True)
    b = sub.add_parser("bounds")
    for name in ("inputs", "contract"):
        b.add_argument("--" + name, required=True)
    args = p.parse_args(argv)
    try:
        return {"compare": compare, "reconcile": reconcile, "score": score, "publish": publish,
                "altered": altered, "bounds": bounds}[args.command](args)
    except Unreadable as e:
        return stop(str(e))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
