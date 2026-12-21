#!/usr/bin/env python3
"""Tests preview/readiness.py against a throwaway install whose programs are stubs. Each case names
the docs/plans/hyalos-preview criterion or example it proves (S-03.1, S-03.2 and their rows). CI's
lint job runs it as

    python3 -I preview/test_readiness.py

It proves which facts the gate asks for and what it refuses, not that the real programs answer as
the stubs do: the real ones ran once on the project's test host, recorded in progress/slice-03.md,
and CI's `os_setup`, `log_backup` and `release_switches` tests hold their exits. No network but
loopback, no credential, no decision. Exits 0 only if every assertion holds.
"""

import hashlib
import importlib.util
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("build", HERE / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)

COMMIT = "c" * 40
HEAD = "7:" + "ab" * 32
SIGNING, TRANSPORT, ENROLLED = "02" + "1f" * 32, "30" * 60, "31" * 60
PEM = "-----BEGIN PUBLIC KEY-----\nMFkwEwYH\n-----END PUBLIC KEY-----\n"
POLICY = ('// mine\npermit (principal, action == Action::"run_program", resource)\n'
          'when { resource.name == "program" || resource.name == "effect.1" };\n')
# In every file that holds a secret. No output may hold it.
SECRET = "SECRET-NEVER-PRINTED"

# Every stub program: it logs how it was started, then answers as `answers/<program> <words>` says:
# an exit code on the first line, and what to print after it. The engine's log is a file holding its
# head, so a backup is a copy of it.
STUB = r'''#!{python}
import json, os, sys, time
from pathlib import Path
home, name, args = Path({home!r}), {name!r}, sys.argv[1:]
fed = sys.stdin.read()
with open(home / "started", "a") as log:
    log.write(json.dumps([name, args, dict(os.environ), bool(fed)]) + "\n")
words = [a for a in args if not a.startswith(("-", "/"))]
answer = home / "answers" / " ".join([name, *args[:2]]).replace("/", "_")
if answer.exists():
    code, _, text = answer.read_text().partition("\n")
    if code == "hang":
        time.sleep(60)
    sys.stdout.write(text)
    sys.stderr.write("{secret}")
    sys.exit(int(code))
if name.startswith("hyalos") and args[:1] == ["log"]:
    opt = dict(zip(args, args[1:]))
    db = Path(opt.get("--db", os.environ["HYALOS_DATA_DIR"] + "/events.db"))
    if args[1] == "restore":
        if db.exists() or Path(args[2]).read_text() != opt["--expect-head"]:
            sys.exit(1)
        db.write_text(opt["--expect-head"])
        sys.exit(0)
    sys.exit(0 if db.read_text() == opt["--expect-head"] else 1)
sys.exit(9)
'''

failures = 0
cases = 0


def expect(case, condition, what):
    global failures
    if not condition:
        failures += 1
        print(f"FAIL {case}: {what}")


def write(path, text, mode=0o600):
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    if path.exists():
        path.chmod(0o600)
    path.write_text(text)
    path.chmod(mode)


def sha(data):
    return hashlib.sha256(data).hexdigest()


class World:
    """An operator's host: a checked set, a prior engine, config and data, and the records kept
    apart from them."""

    def __init__(self, base, links=3):
        self.base = Path(base)
        self.config, self.data = self.base / "config", self.base / "data"
        self.set, self.kept = self.base / "set", self.base / "kept"
        self.store, self.ledger = self.config / "hyalos-os", self.config / "hyalos-ledger"
        self.home = self.base / "stub"
        self.old, self.bin = self.base / "old/hyalos", self.base / "bin"
        for d in (self.config, self.data, self.store, self.ledger, self.ledger / "ledger",
                  self.kept, self.home / "answers", self.bin):
            d.mkdir(parents=True, mode=0o700, exist_ok=True)
        files = []
        for path, mode, source, _ in build.FILES:
            name = Path(path).name
            text = "public\n" if source == "git" else self.stub(name)
            write(self.set / path, text, mode)
            files.append({"path": path, "mode": f"{mode:04o}", "sha256": sha(text.encode())})
        for d in [self.set, *[p for p in self.set.rglob("*") if p.is_dir()]]:
            d.chmod(0o755)
        write(self.old, self.stub("hyalos-old"), 0o755)
        self.old_sha = sha(self.old.read_bytes())
        inventory = {"schema": build.SCHEMA, "commit": COMMIT, "files": files,
                     "platform": {"system": "Linux", "machine": "x86_64"},
                     "builds": {n: {"dir": d, "argv": a} for n, (d, a) in build.BUILDS.items()}}
        write(self.kept / "inventory.json", json.dumps(inventory))
        self.inventory_sha = sha((self.kept / "inventory.json").read_bytes())
        self.switch()

        self.server = socket.create_server(("127.0.0.1", 0))
        self.port = self.server.getsockname()[1]
        self.settings()
        write(self.kept / "pins", f"signing {SIGNING}\ntransport {TRANSPORT}\n")
        write(self.kept / "enrolled", ENROLLED + "\n")
        write(self.kept / "ledger.pub", PEM)
        write(self.kept / "policy.cedar", POLICY)
        for name in ("model.key", "transport.key", "discord.webhook"):
            write(self.store / name, SECRET)
        write(self.store / "bindings", f"1 discord {self.store}/discord.webhook\n")
        self.task()
        write(self.ledger / "ledger-key.pem", SECRET)
        write(self.config / "engine.pub", "public")
        write(self.config / "engine.key", SECRET)
        write(self.data / "events.db", HEAD)
        write(self.kept / "backup.db", HEAD)
        self.links(links)

        self.answer("task-kernel machine-runner --check", 0)
        self.answer("attest pinned", 0)
        self.answer(f"attest link-key {self.store}/transport.key", 0, ENROLLED + "\n")
        self.answer("hyalos os ledger", 0, PEM)
        self.answer("hyalos policy show", 0, f"# approved at event 5\n{POLICY.rstrip()}\n")
        self.answer(f"task-kernel ledger-public {self.ledger}", 0, PEM)

    def stub(self, name):
        return STUB.format(python=sys.executable, home=str(self.home), name=name, secret=SECRET)

    def answer(self, call, code, text=""):
        write(self.home / "answers" / call.replace("/", "_"), f"{code}\n{text}")

    def switch(self, to=None):
        """The one switch an operator makes: which engine `hyalos` on PATH is."""
        link = self.bin / "hyalos"
        link.unlink(missing_ok=True)
        link.symlink_to(to or self.set / "engine/hyalos")

    def settings(self, **change):
        values = {"install": self.set / "install", "notary_address": f"127.0.0.1:{self.port}",
                  "notary_transport_public": TRANSPORT, "notary_signer_public": SIGNING, **change}
        write(self.store / "settings",
              "".join(f"{k} = {v}\n" for k, v in values.items() if v is not None))

    def task(self, *lines):
        lines = lines or [f"guest {self.set}/guest/micropython.wasm",
                          *[f"file {self.set}/tasks/advisories/{n}"
                            for n in ("contract", "sdk.py", "script.py")]]
        write(self.store / "tasks/advisories", "".join(f"{line}\n" for line in lines))

    def links(self, count):
        """A chain as the monitor writes it: each link names the hash of the one before."""
        links = self.ledger / "ledger"
        previous = ""
        for seq in range(count):
            link = json.dumps({"kind": "intent" if seq % 2 == 0 else "result", "prev": previous,
                               "seq": seq, "v": 2}).encode()
            (links / f"{seq:05}.json").write_bytes(link)
            (links / f"{seq:05}.rekor.json").write_bytes(b'{"logged": %d}' % seq)
            previous = sha(link)
        if count:
            (links / "00000.ots").write_bytes(b"\0proof")
        self.keep_links("--unused" if count == 0 else None)

    def keep_links(self, unused=None):
        extra = [unused, "--data", str(self.data)] if unused else []
        done = self.run("chain", "record", str(self.ledger / "ledger"), *extra)
        write(self.kept / "links.json", done.stdout)
        self.links_sha = sha(done.stdout.encode())
        return done

    def run(self, *args, **env):
        global cases
        cases += 1
        env = {"PATH": f"{self.bin}:/usr/bin:/bin", "HOME": str(self.base),
               "HYALOS_CONFIG_DIR": str(self.config), "HYALOS_DATA_DIR": str(self.data),
               "HYALOS_TRUST_ROOT": "inherited", "TMPDIR": str(self.base), **env}
        done = subprocess.run([sys.executable, "-I", str(HERE / "readiness.py"), *args],
                              env=env, capture_output=True, text=True)
        expect(args[0], SECRET not in done.stdout + done.stderr, "it printed a secret")
        expect(args[0], "Traceback" not in done.stderr, done.stderr)
        return done

    def set_args(self):
        return ["--set", str(self.set), "--inventory", str(self.kept / "inventory.json"),
                "--sha256", self.inventory_sha, "--commit", COMMIT]

    def check(self, *more, confirm=("webhook", "canary"), head=HEAD, **env):
        args = ["check", *self.set_args(), "--pins", str(self.kept / "pins"),
                "--enrolled", str(self.kept / "enrolled"),
                "--ledger-public", str(self.kept / "ledger.pub"),
                "--policy", str(self.kept / "policy.cedar"), "--head", head]
        for name in confirm:
            args += ["--confirmed", name]
        return self.run(*args, *more, **env)

    def upgrade(self, *more, confirm=("keys-backup", "prior-verification"), coding=False,
                head=HEAD):
        args = ["upgrade", *self.set_args(), "--prior", str(self.old),
                "--prior-sha256", self.old_sha, "--backup", str(self.kept / "backup.db"),
                "--head", head]
        if coding:
            args.append("--coding-only")
        else:
            args += ["--ledger-public", str(self.kept / "ledger.pub"),
                     "--links", str(self.kept / "links.json"), "--links-sha256", self.links_sha]
        for name in confirm:
            args += ["--confirmed", name]
        return self.run(*args, *more)

    def started(self):
        log = self.home / "started"
        return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []

    def snapshot(self):
        """Everything but the stubs' own log: paths, modes, times and bytes."""
        found = {}
        for path in sorted(self.base.rglob("*")):
            if self.home in path.parents or path == self.home:
                continue
            info = path.lstat()
            body = path.read_bytes() if path.is_file() and os.access(path, os.R_OK) else None
            found[str(path)] = (info.st_mode, info.st_mtime_ns if path.is_file() else 0, body)
        return found


def world(**kwargs):
    base = tempfile.mkdtemp(prefix="hyalos-test-readiness-")
    worlds.append(base)
    return World(base, **kwargs)


def refused(case, done, check, what, owner="operator"):
    line = f"refused: {check}: "
    said = [l for l in done.stderr.splitlines() if l.startswith(line)]
    expect(case, done.returncode == 1, f"exit {done.returncode}: {done.stderr}")
    expect(case, len(said) == 1 and what in said[0] and said[0].endswith(f"(owner: {owner})"),
           f"not refused as {line}{what} by {owner}: {done.stderr}")
    expect(case, "ready at" not in done.stdout and "may go ahead" not in done.stdout,
           "it said ready")
    expect(case, not any(a[0] in ("run", "start", "start-os", "mcp") for _, a, _, _ in
                         current.started() if a), "it started a run")


def alone(case, done):
    """Exactly one check failed, so the case shows that check and not another."""
    count = sum(l.startswith("refused: ") for l in done.stderr.splitlines())
    expect(case, count == 1, f"{count} checks failed: {done.stderr}")


# What the gate may start: nothing that decides, writes or runs.
ALLOWED = [["machine-runner", "--check"], ["pinned"], ["link-key"], ["os", "ledger", "public"],
           ["log", "verify"], ["log", "restore"], ["policy", "show"], ["ledger-public"]]


def s_03_1_e1_a_finished_setup_is_ready(case):
    w = world()
    before = w.snapshot()
    done = w.check()
    expect(case, done.returncode == 0, done.stderr)
    expect(case, done.stdout.splitlines()[-1] == f"ready at {COMMIT}: task advisories", done.stdout)
    for name in ("set", "PATH", "host", "directories", "settings", "customer pins",
                 "notary listener", "canary", "model credential", "transport enrolment", "bindings",
                 "webhook destination", "ledger key", "log head", "policy", "task files"):
        expect(case, f"ok: {name}" in done.stdout.splitlines(), f"{name} was not checked")
    expect(case, w.snapshot() == before, "it changed something")
    for name, args, env, fed in w.started():
        expect(case, any(args[:len(a)] == a for a in ALLOWED), f"it started {name} {args}")
        expect(case, sorted(env.keys() - {"LC_CTYPE"}) == ["HOME", "HYALOS_CONFIG_DIR",
               "HYALOS_DATA_DIR", "PATH"] and env["PATH"] == "/usr/bin:/bin",
               f"{name} was started with {sorted(env)}")
        expect(case, fed == (args == ["pinned"]), f"{name} was fed on standard input")


def s_03_1_e2_an_unsafe_host_or_credential_is_named_and_nothing_runs(case):
    global current
    for code, what in ((1, "/dev/kvm is missing or cannot be opened"), (3, "no Landlock"), (4, "seccomp"),
                       (2, "failed its check"), (77, "failed its check")):
        w = current = world()
        w.answer("task-kernel machine-runner --check", code)
        done = w.check()
        refused(case, done, "host", what)
        alone(case, done)
    # The credentials: each is refused by its metadata alone, before any program is given it.
    for name, check in (("model.key", "model credential"), ("transport.key", "transport enrolment"),
                        ("bindings", "bindings"), ("discord.webhook", "bindings")):
        def link(path):
            path.rename(path.with_name("moved"))
            path.symlink_to("moved")

        for spoil, what in ((lambda p: p.chmod(0o640), "open to group or others"),
                            (lambda p: p.chmod(0o604), "open to group or others"),
                            (lambda p: write(p, ""), "empty or over"),
                            (lambda p: write(p, "x" * 4097), "empty or over"),
                            (link, "not a regular file"),
                            (lambda p: p.unlink(), "is missing")):
            w = current = world()
            spoil(w.store / name)
            before = w.snapshot()
            done = w.check()
            refused(case, done, check, what)
            alone(case, done)
            expect(case, w.snapshot() == before, f"{name}: it changed something")
            verbs = [a[0] for _, a, _, _ in w.started()]
            verb = {"model.key": "pinned", "transport.key": "link-key"}.get(name)
            expect(case, verb not in verbs, f"{verb} was started on an unsafe {name}")


def s_03_1_each_part_of_the_setup_is_checked(case):
    global current

    def trial(spoil, check, what, owner="operator", only=True, **kwargs):
        global current
        w = current = world()
        spoil(w)
        before = w.snapshot()
        done = w.check(**kwargs)
        refused(case, done, check, what, owner)
        if only:
            alone(case, done)
        expect(case, w.snapshot() == before, f"{check}: it changed something")
        return w, done

    nothing = lambda w: None
    # Another engine on PATH, or none.
    trial(lambda w: w.switch(w.old), "PATH", "is not the set's engine/hyalos")
    trial(lambda w: (w.bin / "hyalos").unlink(), "PATH", "no hyalos is on PATH")
    # The four settings.
    trial(lambda w: w.settings(install="/opt/other"), "settings", "install is not the checked", only=False)
    for key in ("install", "notary_address", "notary_transport_public", "notary_signer_public"):
        trial(lambda w: w.settings(**{key: None}), "settings", f"does not set {key}", only=False)
        trial(lambda w: w.settings(**{key: SECRET}), "settings", "is not one of the four", only=False)
    trial(lambda w: w.settings(token=SECRET), "settings", "line 5 is not one", only=False)
    trial(lambda w: w.settings(notary_address="h:0"), "settings", "line 2 is not one", only=False)
    trial(lambda w: w.settings(notary_address="h:65536"), "settings", "line 2 is not", only=False)
    trial(lambda w: (w.store / "settings").chmod(0o666), "settings", "changed by others", only=False)
    trial(lambda w: (w.store / "settings").unlink(), "settings", "is missing", only=False)
    trial(lambda w: w.store.chmod(0o750), "directories", "hyalos-os is not yours alone")
    trial(lambda w: w.config.chmod(0o755), "directories", "config directory is not yours alone")
    # The customer's pins, from their record and not from the install.
    other = "02" + "2e" * 32
    trial(lambda w: w.settings(notary_signer_public=other), "customer pins",
          "notary_signer_public is not", "customer")
    trial(lambda w: w.settings(notary_transport_public="30" * 59), "customer pins",
          "notary_transport_public is not", "customer")
    trial(lambda w: write(w.kept / "pins", f"signing {SIGNING}\n"), "customer pins",
          "not one signing and one transport", "customer")

    def inside(name):
        def move(w):
            shutil.move(w.kept / name, w.config / name)
            (w.kept / name).symlink_to(w.config / name)
        return move

    trial(inside("pins"), "customer pins", "inside the install", "customer")
    trial(inside("ledger.pub"), "ledger key", "inside the install")
    trial(inside("enrolled"), "transport enrolment", "inside the install")
    trial(lambda w: w.server.close(), "notary listener", "nothing answers", "customer")
    # What only a person knows.
    trial(nothing, "canary", "pass --confirmed canary", "customer", confirm=("webhook",))
    trial(nothing, "webhook destination", "pass --confirmed webhook", confirm=("canary",))
    # What the set's own programs say.
    trial(lambda w: w.answer("attest pinned", 1), "model credential", "does not send")
    trial(lambda w: write(w.kept / "enrolled", "32" * 60), "transport enrolment",
          "not the key the customer enrolled")
    trial(lambda w: w.answer("hyalos os ledger", 1), "ledger key", "cannot be printed")
    trial(lambda w: w.answer("hyalos os ledger", 0, PEM.replace("MFk", "MFl")), "ledger key",
          "not the pinned one")
    trial(lambda w: (w.ledger / "ledger-key.pem").chmod(0o640), "ledger key", "mode 600")
    trial(lambda w: write(w.ledger / "notes", "x"), "ledger key", "does not hold exactly")
    trial(nothing, "log head", "does not verify", head="8:" + "ab" * 32, only=False)
    trial(nothing, "log head", "--head is not", head="7", only=False)
    # Bindings.
    for line in ("1 discord", "2 discord /x", "1  discord /x", "01 discord /x", "1 discord x"):
        trial(lambda w: write(w.store / "bindings", line + "\n"), "bindings", "a bindings line is not")
    trial(lambda w: write(w.store / "bindings", f"1 discord {w.store}/discord.webhook"),
          "bindings", "a bindings line is not")
    trial(lambda w: write(w.store / "bindings", f"1 slack {w.store}/discord.webhook\n"),
          "bindings", "place is not discord")
    trial(lambda w: write(w.store / "bindings", "0 o/r#1 /x\n"), "bindings", "no line for kind 1")
    trial(lambda w: write(w.store / "bindings", f"1 discord {w.kept}/pins\n"), "bindings",
          "not under hyalos-os")
    trial(lambda w: write(w.store / "bindings", f"1 discord {w.store}/../engine.key\n"),
          "bindings", "not under hyalos-os")
    # The operator's policy decision is asked for, never made.
    trial(lambda w: w.answer("hyalos policy show", 0, "no policy is approved: ...\n"), "policy",
          "no policy is approved")
    trial(lambda w: w.answer("hyalos policy show", 1), "policy", "cannot be read")
    trial(lambda w: write(w.kept / "policy.cedar", POLICY + "// changed\n"), "policy",
          "is not your policy file")
    for less in (POLICY.replace(' || resource.name == "effect.1"', ""),
                 POLICY.replace("permit", "// permit").replace("when", "// when")):
        def shorter(w):
            write(w.kept / "policy.cedar", less)
            w.answer("hyalos policy show", 0, f"# approved at event 5\n{less}")
        trial(shorter, "policy", "names no run_program permit")
    # The task's ordered files are the checked set's.
    trial(lambda w: (w.store / "tasks/advisories").unlink(), "task files", "is missing")
    trial(lambda w: (w.store / "tasks/advisories").chmod(0o644), "task files", "open to group")
    trial(lambda w: (w.store / "tasks").chmod(0o770), "task files", "others can change it")
    s = lambda w: f"{w.set}/tasks/advisories"
    trial(lambda w: w.task(f"guest {w.set}/guest/micropython.wasm", f"file {s(w)}/sdk.py",
                           f"file {s(w)}/contract", f"file {s(w)}/script.py"),
          "task files", "in that order")
    trial(lambda w: w.task("guest /elsewhere/guest.wasm", f"file {s(w)}/contract",
                           f"file {s(w)}/sdk.py", f"file {s(w)}/script.py"),
          "task files", "does not name the checked set's")
    # A set that is not the inventory's: named, and nothing of it is started.
    w, done = trial(lambda w: (w.set / "install/attest").write_text("#!/bin/sh\n"), "set",
                    "sha256: install/attest", only=False)
    expect(case, w.started() == [], "a program of an unchecked set was started")
    expect(case, "refused: host: not checked until set passes" in done.stderr, done.stderr)
    trial(lambda w: (w.set / "install/hyalos-task-start").unlink(), "set",
          "missing: install/hyalos-task-start", only=False)


def s_03_2_e1_an_upgrade_keeps_the_ledger_and_the_way_back(case):
    global current
    w = current = world()
    w.switch(w.old)
    before = w.snapshot()
    done = w.upgrade()
    expect(case, done.returncode == 0, done.stderr)
    expect(case, done.stdout.splitlines()[-1] ==
           "the switch may go ahead: the ledger continues at 3 links", done.stdout)
    expect(case, w.snapshot() == before, "the gate changed something, or left its copy behind")
    calls = [(n, a) for n, a, _, _ in w.started()]
    copies = [(n, a[1]) for n, a in calls if "--db" in a]
    expect(case, copies == [("hyalos", "restore"), ("hyalos-old", "verify"), ("hyalos", "verify")],
           f"the backup was checked by {copies}")
    expect(case, all(any(a[:len(k)] == k for k in ALLOWED) for _, a in calls), str(calls))
    # After the switch, the same records show the same key, chain and head.
    w.switch()
    expect(case, w.check().returncode == 0, "the switched install is not ready")
    done = w.run("chain", "compare", str(w.ledger / "ledger"), "--links",
                 str(w.kept / "links.json"), "--links-sha256", w.links_sha)
    expect(case, done.returncode == 0 and done.stdout == "the same 3 links\n", done.stderr)

    # A ledger made and never used has an empty inventory, kept from its making.
    w = current = world(links=0)
    w.switch(w.old)
    done = w.upgrade(confirm=("keys-backup",))
    expect(case, done.returncode == 0 and "at 0 links" in done.stdout, done.stderr)

    # Coding only: the log and the coding path alone, and no ledger is asked for or made.
    w = current = world()
    w.switch(w.old)
    shutil.rmtree(w.ledger)
    done = w.upgrade(coding=True, confirm=("keys-backup",))
    expect(case, done.returncode == 0 and "coding only" in done.stdout, done.stderr)
    expect(case, not w.ledger.exists(), "it made a ledger")


def s_03_2_e2_a_bad_backup_or_pin_stops_before_the_switch(case):
    global current

    def trial(spoil, check, what, owner="operator", only=True, links=3, **kwargs):
        global current
        w = current = world(links=links)
        w.switch(w.old)
        spoil(w)
        before = w.snapshot()
        done = w.upgrade(**kwargs)
        refused(case, done, check, what, owner)
        if only:
            alone(case, done)
        expect(case, w.snapshot() == before, f"{check}: the prior install was changed")
        expect(case, os.path.realpath(w.bin / "hyalos") == str(w.old), "it switched the engine")
        return w

    nothing = lambda w: None
    # The backup.
    trial(lambda w: write(w.kept / "backup.db", "truncated"), "backup", "does not restore")
    trial(lambda w: (w.kept / "backup.db").unlink(), "backup", "is missing")

    def in_data(w):
        shutil.move(w.kept / "backup.db", w.data / "backup.db")
        (w.kept / "backup.db").symlink_to(w.data / "backup.db")

    trial(in_data, "backup", "inside the install")
    trial(lambda w: w.answer("hyalos-old log verify", 1), "log head", "does not verify", only=False)
    trial(lambda w: w.answer("hyalos log verify", 1), "backup", "the new engine does not verify")
    trial(lambda w: write(w.data / "events.db", "8:" + "ab" * 32), "log head", "does not verify")
    trial(nothing, "keys backup", "pass --confirmed keys-backup", confirm=("prior-verification",))
    # The prior install.
    trial(lambda w: w.old.write_text("#!/bin/sh\n"), "prior install", "not the file recorded",
          only=False)
    # The pinned key: another ledger key, or a pin that is not one.
    w = trial(lambda w: write(w.kept / "ledger.pub", PEM.replace("MFk", "MFl")), "ledger key",
              "is not the pinned one")
    expect(case, (w.ledger / "ledger-key.pem").exists(), "the ledger key is gone")
    trial(lambda w: write(w.kept / "ledger.pub", SECRET), "ledger key", "not one PEM")
    # The right key with links that are missing, ambiguous, truncated or substituted.
    links = lambda w: w.ledger / "ledger"

    def drop_last(w):
        for name in ("00002.json", "00002.rekor.json"):
            (links(w) / name).unlink()

    def fork(w):
        last = json.loads((links(w) / "00002.json").read_text())
        (links(w) / "00002.json").write_text(json.dumps({**last, "kind": "other"}))

    def rewrite(w):
        kept = (w.kept / "links.json").read_text()
        for name in os.listdir(links(w)):
            (links(w) / name).unlink()
        previous = ""
        for seq in range(3):
            link = json.dumps({"seq": seq, "prev": previous, "v": 9}).encode()
            (links(w) / f"{seq:05}.json").write_bytes(link)
            (links(w) / f"{seq:05}.rekor.json").write_bytes(b'{"logged": %d}' % seq)
            previous = sha(link)
        (links(w) / "00000.ots").write_bytes(b"\0proof")
        write(w.kept / "links.json", kept)

    def one_more(w):
        body = {"seq": 3, "prev": sha((links(w) / "00002.json").read_bytes())}
        (links(w) / "00003.json").write_text(json.dumps(body))
        (links(w) / "00003.rekor.json").write_text("{}")

    for spoil, what in (
            (drop_last, "truncated: 2 links, and the inventory has 3"),
            (lambda w: [p.unlink() for p in links(w).iterdir()], "truncated: 0 links"),
            (lambda w: (links(w) / "00001.json").unlink(), "missing: 00001.json"),
            (lambda w: (links(w) / "00002.rekor.json").unlink(), "missing: 00002.rekor.json"),
            (lambda w: (links(w) / "00000.ots").unlink(), "missing: 00000.ots"),
            (lambda w: write(links(w) / "pending.json", "{}"), "ambiguous: 'pending.json'"),
            (lambda w: write(links(w) / "00001 (1).json", "{}"), "ambiguous"),
            (lambda w: write(links(w) / "000001.json", "{}"), "ambiguous"),
            (lambda w: ((links(w) / "00002.json").rename(w.kept / "l"),
                        (links(w) / "00002.json").symlink_to(w.kept / "l")), "ambiguous"),
            (fork, "substituted: 00002.json"),
            (rewrite, "substituted: 00000.json"),
            (lambda w: write(links(w) / "00001.rekor.json", "{}"), "substituted: 00001.rekor.json"),
            (lambda w: write(links(w) / "00001.json", '{"seq": 1, "prev": ""}'),
             "chain is broken at link 1"),
            (lambda w: write(links(w) / "00001.json", "not json"), "damaged: 00001.json"),
            (one_more, "unexpected: 00003.json")):
        trial(spoil, "links", what)
    trial(lambda w: write(w.kept / "links.json", "{}"), "link inventory", "SHA-256 given",
          only=False)
    trial(nothing, "prior verification", "pass --confirmed prior-verification", "customer",
          confirm=("keys-backup",))
    # A used ledger is never taken for an unused one, nor for none.
    trial(lambda w: (w.data / "hyalos-os/runs/4").mkdir(parents=True), "unused ledger",
          "holds hyalOS runs", links=0)
    trial(nothing, "no ledger", "has used hyalOS", coding=True)
    trial(lambda w: (shutil.rmtree(w.ledger), (w.data / "hyalos-os/runs/4").mkdir(parents=True)),
          "no ledger", "has used hyalOS", coding=True)
    # Already switched: the gate comes too late to give a way back.
    w = current = world()
    done = w.upgrade()
    refused(case, done, "prior install", "comes before the switch")


def s_03_2_links_are_recorded_only_as_found(case):
    global current
    w = current = world(links=0)
    links = str(w.ledger / "ledger")
    done = w.run("chain", "record", links)
    refused(case, done, "links", "with --unused")
    expect(case, done.stdout == "", "it printed an inventory it refused")
    refused(case, w.run("chain", "record", links, "--unused"), "links", "needs --data")
    (w.data / "hyalos-os/runs/4").mkdir(parents=True)
    refused(case, w.run("chain", "record", links, "--unused", "--data", str(w.data)), "links",
            "this ledger was used")
    w = current = world()
    done = w.run("chain", "record", str(w.ledger / "ledger"), "--unused", "--data", str(w.data))
    refused(case, done, "links", "so it was used")
    (w.base / "linked").symlink_to(w.ledger / "ledger")
    done = w.run("chain", "compare", str(w.base / "linked"), "--links", str(w.kept / "links.json"),
                 "--links-sha256", w.links_sha)
    refused(case, done, "links", "is not a directory")
    # The committed evidence's chain, which the monitor wrote.
    real = str(HERE.parent / "hyalos-os/evidence/ledger")
    done = w.run("chain", "record", real)
    expect(case, done.returncode == 0 and json.loads(done.stdout)["links"] == 12, done.stderr)


def s_03_command_line_is_closed(case):
    w = world()
    for args in (["check"], ["upgrade", *w.set_args(), "--head", HEAD], ["run"], []):
        done = subprocess.run([sys.executable, "-I", str(HERE / "readiness.py"), *args],
                              capture_output=True, text=True)
        expect(case, done.returncode == 2, f"{args}: exit {done.returncode}")
    done = w.upgrade("--coding-only")
    expect(case, done.returncode == 2, "a ledger's records and --coding-only were both taken")
    done = w.check("--confirmed", "policy")
    expect(case, done.returncode == 2, "a decision could be confirmed away")


worlds = []
current = None


def main():
    for case in (s_03_1_e1_a_finished_setup_is_ready,
                 s_03_1_e2_an_unsafe_host_or_credential_is_named_and_nothing_runs,
                 s_03_1_each_part_of_the_setup_is_checked,
                 s_03_2_e1_an_upgrade_keeps_the_ledger_and_the_way_back,
                 s_03_2_e2_a_bad_backup_or_pin_stops_before_the_switch,
                 s_03_2_links_are_recorded_only_as_found,
                 s_03_command_line_is_closed):
        before = failures
        try:
            case(case.__name__)
        finally:
            while worlds:
                shutil.rmtree(worlds.pop(), ignore_errors=True)
        print(f"{'ok' if failures == before else 'FAILED'} {case.__name__}")
    if failures:
        print(f"test-readiness: {failures} failed")
        return 1
    print(f"test-readiness: every case passed ({cases} runs)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
