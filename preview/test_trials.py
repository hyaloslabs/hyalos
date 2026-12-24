#!/usr/bin/env python3
"""Tests preview/trials.py on synthetic evidence. Each case names the docs/plans/hyalos-preview
criterion or example it proves (S-07.1 and its rows). CI's lint job runs it as

    python3 -I preview/test_trials.py

It proves what the comparisons and the score refuse, not that real evidence has the shapes the
fixtures copy: the real records, results and `hyalos os show` of the project's test host were
compared once, recorded in progress/slice-07.md. No network, no credential, no decision, and the
verifier is a stub. Exits 0 only if every assertion holds.
"""

import copy
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
TRIALS = HERE / "trials.py"
DISCORD = ROOT / "hyalos-os" / "connect" / "src" / "discord.rs"
FAILED = []

IDENTITY, PROGRAM = "7" * 64, "8" * 64
HEADER = "Summary sent by one bounded task on hyalOS."
BODY = "patch-now: 1\nlodash 4.17.20: GHSA-x"
POSTED = f"{HEADER}\n\n```text\n{BODY}\n```"


def run(*args, cwd=None, env=None):
    p = subprocess.run([sys.executable, "-I", str(TRIALS), *map(str, args)], capture_output=True,
                       text=True, cwd=cwd, env=env)
    return p.returncode, p.stdout, p.stderr


def expect(name, ok, detail=""):
    if ok:
        return
    FAILED.append(name)
    print(f"FAIL {name}: {detail}"[:2000], file=sys.stderr)


def frame(records):
    return (b"hyalos.inputs/2\n" + struct.pack(">I", len(records))
            + b"".join(struct.pack(">I", len(r)) + r for r in records))


class Attempt:
    """One attempt's evidence: a run directory, its result, `os show` and the destination's posts."""

    def __init__(self, root, n, job=None, task=None):
        self.root, self.n = Path(root), n
        self.task = task if task is not None else 100 + 2 * n
        self.job = job if job is not None else self.task + 1
        self.run = self.root / f"runs/{self.job}"
        self.run.mkdir(parents=True)
        self.set = self.root / "set"
        files = [b"contract bytes\n", b"sdk bytes\n", b"script bytes\n"]
        if not self.set.exists():
            (self.set / "tasks" / "advisories").mkdir(parents=True)
            for name, data in zip(("contract", "sdk.py", "script.py"), files):
                (self.set / "tasks" / "advisories" / name).write_bytes(data)
        self.guest = self.root / "trusted-guest"
        if not self.guest.exists():
            self.guest.write_bytes(b"\0asm guest")
        (self.run / "guest").write_bytes(self.guest.read_bytes())
        self.inputs = files + [f"advisory {n} {i}".encode() for i in range(3)]
        (self.run / "inputs").write_bytes(frame(self.inputs))
        self.receipt = str(1584300407163846000 + n)
        self.record = {
            "version": 5, "task": IDENTITY,
            "guest_sha256": hashlib.sha256(self.guest.read_bytes()).hexdigest(),
            "inputs_hex": [r.hex() for r in self.inputs],
            "effects": [{"kind": 1, "body_hex": BODY.encode().hex(),
                         "receipt": f"discord:{self.receipt}"}],
            "result_hex": "6f6b",
        }
        self.write_record()
        self.result = {"task": self.task, "outcome": "succeeded", "reason": "os.ok",
                       "hyalos_task": IDENTITY, "program": PROGRAM,
                       "record_sha256": self.digest(), "record": str(self.run / "record")}
        self.show = (f"task {self.task} Completed\njob {self.job} Succeeded os.ok descriptor_held\n"
                     f"hyalos task {IDENTITY}\nprogram {PROGRAM}\nrecord {self.digest()}\n"
                     "link os.ok\n")
        self.posts = [{"id": self.receipt, "content": POSTED}]
        self.audit = 0

    def write_record(self):
        (self.run / "record").write_text(json.dumps(self.record, indent=2))

    def digest(self):
        return hashlib.sha256((self.run / "record").read_bytes()).hexdigest()

    def failed(self):
        self.result = {"task": self.task, "outcome": "failed", "reason": "os.monitor_failed"}
        self.show = (self.show.replace("Succeeded os.ok", "Failed os.monitor_failed")
                     .replace("link os.ok", "link os.monitor_failed"))

    def compare(self, series, **over):
        d = self.root / f"evidence-{self.n}"
        d.mkdir(exist_ok=True)
        (d / "result.json").write_text(json.dumps(self.result))
        (d / "show.txt").write_text(self.show)
        (d / "posts.json").write_text(json.dumps(self.posts))
        args = {"series": series, "attempt": self.n, "candidate": "c1", "environment": "host",
                "client": "archon", "set": self.set, "guest": self.guest,
                "authorised": IDENTITY, "program": PROGRAM, "result": d / "result.json",
                "show": d / "show.txt", "run": self.run, "posts": d / "posts.json",
                "audit-exit": self.audit, "launched": "2026-12-24T10:00:00Z",
                "identified": "2026-12-24T10:01:30Z", "finished": "2026-12-24T10:07:00Z",
                "date": "2026-12-24"}
        args.update(over)
        flat = []
        for k, v in args.items():
            if v is not None:
                flat += [f"--{k}", v]
        return run("compare", *flat)


def rows(series):
    return [json.loads(l) for l in Path(series).read_text().splitlines()]


# --- compare -----------------------------------------------------------------------------------

def compare_cases(tmp):
    root = Path(tmp)
    series = root / "series.jsonl"
    a = Attempt(root / "ok", 1)
    code, out, err = a.compare(series)
    expect("s_07_1_e1_an_attempt_with_every_proof_qualifies", code == 0 and "| 1 |" in out
           and "| yes |" in out and "| one |" in out and "90.0 s" in out, out + err)
    row = rows(series)[0]
    expect("s_07_1_e1_its_row_keeps_task_job_record_receipt_and_audit",
           row["task"] == a.task and row["job"] == a.job and row["record_sha256"] == a.digest()
           and row["receipt"] == f"discord:{a.receipt}" and row["audit"] == 0
           and row["to_identifiers"] == 90.0 and row["to_result"] == 420.0, row)
    expect("s_07_1_the_series_is_private", (series.stat().st_mode & 0o777) == 0o600,
           oct(series.stat().st_mode))
    expect("s_07_1_e1_the_public_row_holds_no_receipt_post_or_path",
           a.receipt not in out and "patch-now" not in out and str(a.run) not in out, out)

    def fault(name, change, reason, **over):
        d = root / name
        b = Attempt(d, 1)
        change(b)
        code, out, err = b.compare(d / "series.jsonl", **over)
        got = rows(d / "series.jsonl")[0]["why"] if (d / "series.jsonl").exists() else None
        want = 2 if reason.split(".")[-1] in ("none", "several", "other", "altered",
                                               "unexpected") else 1
        expect(f"s_07_1_{name}", code == want and got is not None and reason in got
               and "Traceback" not in err, f"{code} {got} {err}")

    def set_result(field, value):
        return lambda b: b.result.__setitem__(field, value)

    def set_record(field, value):
        def change(b):
            b.record[field] = value
            b.write_record()
            b.result["record_sha256"] = b.digest()
            b.show = re.sub(r"record [0-9a-f]{64}", f"record {b.digest()}", b.show)
        return change

    fault("e2_a_failed_job_does_not_count", Attempt.failed, "job.not_succeeded")
    fault("a_result_that_did_not_succeed", set_result("outcome", "failed"), "job.not_succeeded")
    fault("a_job_show_names_as_failed",
          lambda b: setattr(b, "show", b.show.replace("Succeeded os.ok", "Failed os.x")),
          "job.not_succeeded")
    fault("two_jobs", lambda b: setattr(b, "show", b.show + f"job {b.job + 5} Failed os.x y\n"),
          "job.not_one")
    fault("no_job", lambda b: setattr(b, "show", re.sub(r"job .*\n", "", b.show)), "job.not_one")
    fault("another_identity_in_the_result", set_result("hyalos_task", "6" * 64),
          "identity.mismatch")
    fault("another_identity_in_the_record", set_record("task", "6" * 64), "identity.mismatch")
    fault("another_identity_in_show",
          lambda b: setattr(b, "show", b.show.replace(f"hyalos task {IDENTITY}",
                                                      "hyalos task " + "6" * 64)),
          "identity.mismatch")
    fault("an_identity_the_customer_did_not_authorise", lambda b: None, "identity.mismatch",
          authorised="6" * 64)
    fault("another_program", set_result("program", "6" * 64), "program.mismatch")
    fault("another_program_in_show",
          lambda b: setattr(b, "show", b.show.replace(f"program {PROGRAM}", "program " + "6" * 64)),
          "program.mismatch")
    fault("a_program_the_operator_did_not_sign", lambda b: None, "program.mismatch",
          program="6" * 64)
    fault("a_record_hash_that_differs", set_result("record_sha256", "0" * 64),
          "record.hash_mismatch")
    fault("a_record_hash_show_does_not_give",
          lambda b: setattr(b, "show", re.sub(r"record [0-9a-f]{64}", "record " + "0" * 64,
                                              b.show)), "record.hash_mismatch")
    fault("a_link_that_failed",
          lambda b: setattr(b, "show", b.show.replace("link os.ok", "link os.monitor_failed")),
          "link.not_ok")
    fault("no_link", lambda b: setattr(b, "show", b.show.replace("link os.ok\n", "")),
          "link.not_ok")
    fault("two_links", lambda b: setattr(b, "show", b.show + "link os.ok\n"), "link.not_ok")
    fault("a_record_of_another_run", set_result("record", "/elsewhere/record"),
          "record.not_this_run")
    fault("a_guest_that_differs", lambda b: (b.run / "guest").write_bytes(b"\0asm other"),
          "guest.mismatch")
    fault("a_record_naming_another_guest", set_record("guest_sha256", "0" * 64), "guest.mismatch")
    fault("a_trailing_byte_after_the_framing",
          lambda b: (b.run / "inputs").write_bytes(frame(b.inputs) + b"\0"), "inputs.framing")
    fault("a_framing_cut_short", lambda b: (b.run / "inputs").write_bytes(frame(b.inputs)[:-1]),
          "inputs.framing")
    fault("another_header",
          lambda b: (b.run / "inputs").write_bytes(frame(b.inputs).replace(b"/2", b"/1")),
          "inputs.framing")
    fault("an_input_the_record_does_not_hold",
          lambda b: (b.run / "inputs").write_bytes(frame(b.inputs + [b"one more"])),
          "inputs.mismatch")
    fault("inputs_in_another_order",
          lambda b: (b.run / "inputs").write_bytes(frame(b.inputs[:3] + b.inputs[3:][::-1])),
          "inputs.mismatch")
    fault("a_script_that_is_not_the_candidates",
          lambda b: (b.set / "tasks" / "advisories" / "script.py").write_bytes(b"other\n"),
          "files.mismatch")
    fault("no_post_at_the_destination", lambda b: setattr(b, "posts", []), "delivery.none")
    fault("two_posts", lambda b: b.posts.append(dict(b.posts[0], id="1")), "delivery.several")
    fault("a_post_with_another_id", lambda b: b.posts[0].__setitem__("id", "1"), "delivery.other")
    fault("a_post_that_is_not_the_record_s_effect",
          lambda b: b.posts[0].__setitem__("content", POSTED.replace("1", "2")),
          "delivery.altered")
    fault("a_run_with_no_effect", lambda b: (set_record("effects", [])(b),
                                             setattr(b, "posts", [])), "delivery.no_effect")
    fault("a_post_from_a_run_with_no_effect", set_record("effects", []), "delivery.unexpected")
    for exit_code, reason in ((1, "audit.refused"), (2, "audit.inconclusive"), (3, "audit.unknown")):
        fault(f"an_audit_exit_{exit_code}", lambda b, e=exit_code: setattr(b, "audit", e), reason)

    d = root / "failed-alone"
    b = Attempt(d, 1)
    b.failed()
    code, out, err = b.compare(d / "series.jsonl")
    expect("s_07_1_e2_a_failed_result_is_compared_on_its_record_and_show",
           code == 1 and rows(d / "series.jsonl")[0]["why"] == ["job.not_succeeded", "link.not_ok"],
           out + err)

    # The order of attempts, and a delivery that must be reconciled.
    d = root / "order"
    first, second = Attempt(d / "1", 1), Attempt(d / "2", 2)
    code, _, err = second.compare(d / "series.jsonl")
    expect("s_07_1_attempts_start_at_one", code == 2 and "next attempt is 1" in err, err)
    first.posts = []
    code, _, err = first.compare(d / "series.jsonl")
    expect("s_07_1_a_missing_delivery_stops_the_series", code == 2 and "resend nothing" in err, err)
    code, _, err = second.compare(d / "series.jsonl")
    expect("s_07_1_no_trial_follows_an_unreconciled_delivery",
           code == 2 and "not reconciled" in err and len(rows(d / "series.jsonl")) == 1, err)
    code, out, _ = run("reconcile", "--series", d / "series.jsonl", "--attempt", 1)
    expect("s_07_1_the_operator_reconciles_it", code == 0 and "still does not count" in out, out)
    code, _, err = run("reconcile", "--series", d / "series.jsonl", "--attempt", 7)
    expect("s_07_1_only_an_attempt_with_a_delivery_to_reconcile", code == 2, err)
    code, _, err = second.compare(d / "series.jsonl", attempt=3)
    expect("s_07_1_attempts_follow_in_order", code == 2 and "next attempt is 2" in err, err)
    code, _, err = second.compare(d / "series.jsonl")
    expect("s_07_1_after_reconciling_the_next_attempt_is_compared", code == 0, err)
    first_row = rows(d / "series.jsonl")[0]
    expect("s_07_1_a_reconciled_attempt_still_does_not_count",
           first_row["reconciled"] is True and first_row["qualifies"] is False, first_row)

    # Unreadable evidence stops, and says what, without a traceback.
    d = root / "unreadable"
    b = Attempt(d, 1)
    for name, over in (("result", {"result": d / "nowhere.json"}),
                       ("show", {"show": d / "nowhere.txt"}),
                       ("run", {"run": d / "nowhere"}),
                       ("guest", {"guest": d / "nowhere"}),
                       ("set", {"set": d / "nowhere"}),
                       ("posts", {"posts": d / "nowhere.json"}),
                       ("time", {"launched": "yesterday"}),
                       ("zone", {"launched": "2026-12-24T10:00:00"})):
        code, _, err = b.compare(d / "series.jsonl", **over)
        expect(f"s_07_1_unreadable_{name}_stops", code == 2 and err.startswith("stop:")
               and "Traceback" not in err and not (d / "series.jsonl").exists(), err)
    (d / "series.jsonl").write_text("not json\n")
    code, _, err = b.compare(d / "series.jsonl")
    expect("s_07_1_an_unreadable_series_stops", code == 2 and "Traceback" not in err, err)


# --- score -------------------------------------------------------------------------------------

def series_of(root, plan):
    """A series from a plan: one letter an attempt. s succeeds; f is a failed job audited 0; i an
    inconclusive audit (2); r a refused audit (1); m a missing delivery, reconciled."""
    series = Path(root) / "series.jsonl"
    for n, kind in enumerate(plan, 1):
        a = Attempt(Path(root) / str(n), n)
        if kind == "f":
            a.failed()
        elif kind == "i":
            a.audit = 2
        elif kind == "r":
            a.audit = 1
        elif kind == "m":
            a.posts = []
        code, _, err = a.compare(series)
        if kind == "m":
            run("reconcile", "--series", series, "--attempt", n)
        assert code in (0, 1, 2), err
    return series


def score_cases(tmp):
    def score(name, plan, met, now, most, edit=None):
        d = Path(tmp) / name
        series = series_of(d, plan)
        if edit:
            data = rows(series)
            edit(data)
            series.write_text("".join(json.dumps(r) + "\n" for r in data))
        code, out, err = run("score", "--series", series)
        expect(f"s_07_1_{name}", (code == 0) == met and f"streak: {now} now, {most} at most" in out
               and ("M2: met" in out) == met, f"{code} {out} {err}")
        return out

    score("e1_ten_consecutive_successes_meet_m2", "s" * 10, True, 10, 10)
    score("nine_do_not", "s" * 9, False, 9, 9)
    score("e2_a_failed_job_with_audit_0_resets_the_streak", "s" * 5 + "f" + "s" * 9, False, 9, 9)
    score("e2_ten_after_the_failure_meet_it", "s" * 5 + "f" + "s" * 10, True, 10, 10)
    score("e2_an_inconclusive_audit_resets_it", "s" * 4 + "i" + "s" * 4, False, 4, 4)
    score("a_refused_audit_resets_it", "sssrss", False, 2, 3)
    score("a_missing_delivery_resets_it", "sssmss", False, 2, 3)
    score("a_gap_in_the_attempts_breaks_it", "s" * 10, False, 4, 4, edit=lambda d: d.pop(4))
    score("a_v1_task_used_twice_breaks_it", "s" * 10, False, 4, 4,
          edit=lambda d: d[5].update(task=d[2]["task"]))
    score("a_job_used_twice_breaks_it", "s" * 10, False, 4, 4,
          edit=lambda d: d[0].update(job=d[5]["job"]))
    score("a_receipt_used_twice_breaks_it", "s" * 10, False, 3, 4,
          edit=lambda d: d[6].update(receipt=d[1]["receipt"]))
    score("a_record_used_twice_breaks_it", "s" * 10, False, 1, 7,
          edit=lambda d: d[8].update(record_sha256=d[7]["record_sha256"]))
    score("another_candidate_starts_a_new_count", "s" * 10, False, 3, 7,
          edit=lambda d: [r.update(candidate="c2") for r in d[7:]])
    score("another_environment_starts_a_new_count", "s" * 10, False, 5, 5,
          edit=lambda d: [r.update(environment="other") for r in d[5:]])
    score("another_client_path_starts_a_new_count", "s" * 10, False, 1, 9,
          edit=lambda d: d[9].update(client="hermes"))
    score("a_row_edited_to_count_still_needs_its_proofs", "s" * 10, False, 5, 5,
          edit=lambda d: d[4].update(qualifies=True, audit=2))
    score("a_row_edited_to_count_still_has_its_reasons", "s" * 10, False, 5, 5,
          edit=lambda d: d[4].update(qualifies=True, why=["guest.mismatch"]))
    out = score("m1_passes_when_every_launch_is_quick", "s" * 3, False, 3, 3)
    expect("s_07_1_m1_passes_when_every_launch_is_quick_line", "M1 archon: passed: slowest 90.0 s"
           in out, out)
    out = score("m1_an_unmeasured_launch_rules_out_a_blanket_pass", "s" * 3, False, 3, 3,
                edit=lambda d: d[1].update(to_identifiers=None))
    expect("s_07_1_m1_unmeasured_line", "M1 archon: not passed: 1 launch(es) unmeasured" in out, out)
    out = score("m1_a_slow_launch_fails_it", "s" * 3, False, 3, 3,
                edit=lambda d: d[2].update(to_identifiers=600.0))
    expect("s_07_1_m1_slow_line", "M1 archon: not passed: slowest 600.0 s" in out, out)
    d = Path(tmp) / "unreconciled"
    a = Attempt(d / "1", 1)
    a.posts = []
    a.compare(d / "series.jsonl")
    code, _, err = run("score", "--series", d / "series.jsonl")
    expect("s_07_1_no_score_while_a_delivery_is_unreconciled", code == 2, err)
    code, _, err = run("score", "--series", Path(tmp) / "none.jsonl")
    expect("s_07_1_an_empty_series_has_no_score", code == 2, err)
    series = series_of(Path(tmp) / "published", "sfs")
    code, out, _ = run("publish", "--series", series)
    lines = out.splitlines()
    expect("s_07_1_publish_keeps_every_attempt_failures_too",
           code == 0 and len(lines) == 5 and "job.not_succeeded" in lines[3], out)
    expect("s_07_1_publish_holds_no_receipt_or_path",
           "discord:" not in out and "158430040716384600" not in out and "/runs/" not in out
           and "patch-now" not in out, out)


# --- altered -----------------------------------------------------------------------------------

STUB = """#!/usr/bin/python3 -I
import hashlib, os, sys
from pathlib import Path
here = Path(sys.argv[0]).resolve().parent
mode = (here / "mode").read_text().strip()
record = Path(sys.argv[1])
(here / "env").write_text(" ".join(sorted(os.environ)))
(here / "sidecars").write_text(str((record.parent / "record.attest").is_dir()
                                   and (record.parent / "record.salt").is_file()))
same = hashlib.sha256(record.read_bytes()).hexdigest() == (here / "original").read_text().strip()
if mode == "touch":
    original = Path((here / "original-path").read_text().strip())
    original.write_text(original.read_text() + " ")
sys.exit({"honest": 0 if same else 1, "accepts": 0, "inconclusive": 2, "touch": 1}[mode])
"""


def altered_cases(tmp):
    d = Path(tmp)
    a = Attempt(d / "ev", 1)
    (a.run / "record.attest").mkdir()
    (a.run / "record.attest" / "0").write_text("attestation")
    (a.run / "record.salt").write_text("salt")
    tools = d / "tools"
    tools.mkdir()
    verifier = tools / "hyalos-verify"
    verifier.write_text(STUB)
    verifier.chmod(0o755)
    (tools / "original").write_text(a.digest())
    (tools / "original-path").write_text(str(a.run / "record"))
    links = d / "links"
    links.mkdir()
    args = ["altered", "--run", a.run, "--verifier", verifier, "--links", links,
            "--operator-public", d / "operator.pub", "--notary-public", d / "notary.pub",
            "--guest", a.guest]
    before = a.digest()
    (tools / "mode").write_text("honest")
    code, out, err = run(*args, env=dict(os.environ, HYALOS_TRIALS_PROBE="1"))
    expect("s_07_1_e3_an_altered_copy_is_refused_and_the_original_kept",
           code == 0 and "verifier exit 1; original unchanged" in out and a.digest() == before,
           out + err)
    expect("s_07_1_e3_the_copy_keeps_its_sidecars", (tools / "sidecars").read_text() == "True",
           (tools / "sidecars").read_text())
    expect("s_07_1_e3_the_verifier_runs_in_a_clean_environment",
           (tools / "env").read_text() in ("PATH", "LC_CTYPE PATH")
           and "HYALOS_TRIALS_PROBE" not in (tools / "env").read_text(), (tools / "env").read_text())
    for mode, name in (("accepts", "a_verifier_that_accepts_the_copy_fails_the_check"),
                       ("inconclusive", "an_inconclusive_verifier_fails_it"),
                       ("touch", "a_changed_original_fails_it")):
        (tools / "mode").write_text(mode)
        code, out, err = run(*args)
        expect(f"s_07_1_e3_{name}", code == 1, out + err)
    args[4] = "hyalos-verify"
    code, _, err = run(*args, cwd=tools)
    expect("s_07_1_e3_the_verifier_is_named_by_an_absolute_path", code == 2 and "absolute" in err,
           err)


# --- the formatter -----------------------------------------------------------------------------

def formatter_matches_discord_rs():
    text = DISCORD.read_text()
    header = re.search(r'pub const HEADER: &str = "([^"]*)";', text)
    fence = re.search(r'const FENCE: &str = "([^"]*)";', text)
    limit = re.search(r"pub const LIMIT: usize = ([0-9_]+);", text)
    shape = re.search(r'format!\("\{HEADER\}\\n\\n\{FENCE\}text\\n\{body\}\\n\{FENCE\}"\)', text)
    script = TRIALS.read_text()
    expect("s_07_1_the_formatter_is_discord_rs_s",
           header and fence and limit and shape and header.group(1) == HEADER
           and f'HEADER = "{header.group(1)}"' in script and f'FENCE = "{fence.group(1)}"' in script
           and f"<= {int(limit.group(1).replace('_', ''))}" in script
           and 'f"{HEADER}\\n\\n{FENCE}text\\n{body}\\n{FENCE}"' in script,
           "trials.py's message no longer matches hyalos-os/connect/src/discord.rs")


def main():
    formatter_matches_discord_rs()
    for cases in (compare_cases, score_cases, altered_cases):
        with tempfile.TemporaryDirectory() as tmp:
            cases(tmp)
    if FAILED:
        print(f"test-trials: {len(FAILED)} case(s) failed", file=sys.stderr)
        return 1
    print("test-trials: every case passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
