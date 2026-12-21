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

import contextlib
import fcntl
import hashlib
import importlib.util
import json
import os
import shutil
import socket
import sqlite3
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
# What the tests plant in every file whose contents must stay unread. No output may hold it.
PLANTED = "PLANTED-NEVER-PRINTED"

# Every stub program: it logs how it was started, then answers as `answers/<program> <words>` says:
# an exit code on the first line, and what to print after it. The engine's log has the real one's
# `events` and `anchors` columns the gate reads, and a table of the stub's own holding its head.
STUB = r'''#!{python}
import json, os, shutil, sqlite3, sys, time
from pathlib import Path
home, name, args = Path({home!r}), {name!r}, sys.argv[1:]
fed = sys.stdin.read()
with open(home / "started", "a") as log:
    log.write(json.dumps([name, args, dict(os.environ), bool(fed)]) + "\n")
words = [a for a in args if not a.startswith(("-", "/"))]
answer = home / "answers" / " ".join([name, *args[:2]]).replace("/", "_")
if answer.exists():
    code, _, text = answer.read_bytes().decode().partition("\n")
    if code == "hang":
        time.sleep(60)
    sys.stdout.write(text)
    sys.stderr.write("{planted}")
    sys.exit(int(code))
if name.startswith("hyalos") and args[:1] == ["log"]:
    opt = dict(zip(args, args[1:]))
    db = Path(opt.get("--db", os.environ["HYALOS_DATA_DIR"] + "/events.db"))
    def head(path):
        return sqlite3.connect(f"file:{{path}}?mode=ro", uri=True).execute(
            "SELECT head FROM stub").fetchone()[0]
    if args[1] == "restore":
        if db.exists() or head(args[2]) != opt["--expect-head"]:
            sys.exit(1)
        shutil.copyfile(args[2], db)
        sys.exit(0)
    sys.exit(0 if head(db) == opt["--expect-head"] else 1)
sys.exit(9)
'''

# readiness.py with files that look like another account's, which a test cannot make without root, or
# with a shorter limit for a program that hangs.
ALTERED = r"""
import importlib.util, json, os, pathlib, sys
sys.dont_write_bytecode = True
path, foreign, limit = sys.argv[1], json.loads(sys.argv[2]), float(sys.argv[3])
owner = int(sys.argv[4])
spec = importlib.util.spec_from_file_location("readiness", path)
readiness = importlib.util.module_from_spec(spec)
spec.loader.exec_module(readiness)
real = pathlib.Path.lstat
def lstat(self):
    info = real(self)
    return os.stat_result([*info[:4], owner, *info[5:10]]) if str(self) in foreign else info
pathlib.Path.lstat = lstat
readiness.LIMIT = limit
if sys.argv[5] != "null":
    readiness.sqlite3.sqlite_version_info = tuple(json.loads(sys.argv[5]))
sys.exit(readiness.main(sys.argv[6:]))
"""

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


class Held:
    """A lock held as a runner holds it: exclusive, for as long as the file is open."""

    def __init__(self, path):
        self.fd = os.open(path, os.O_RDONLY)
        fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def close(self):
        os.close(self.fd)


def event_log(path, head=HEAD, kinds=("policy.approved",), anchors=(), version=27, first=1):
    path.unlink(missing_ok=True)
    log = sqlite3.connect(path)
    log.executescript("CREATE TABLE events (seq INTEGER PRIMARY KEY, kind TEXT, "
                      "schema_version INTEGER, payload BLOB);"
                      "CREATE TABLE anchors (seq INTEGER PRIMARY KEY, state BLOB);"
                      "CREATE TABLE stub (head TEXT)")
    for seq, kind in enumerate(kinds, first):  # a kind, or a kind and the task it closes
        kind, _, task = kind.partition(" ")
        payload = json.dumps({"kind": kind, **({"task": int(task)} if task else {})}).encode()
        log.execute("INSERT INTO events VALUES (?, ?, ?, ?)", (seq, kind, version, payload))
    log.executemany("INSERT INTO anchors (state) VALUES (?)", [(a.encode(),) for a in anchors])
    log.execute("INSERT INTO stub VALUES (?)", (head,))
    log.commit()
    log.close()
    path.chmod(0o600)


def sha(data):
    return hashlib.sha256(data).hexdigest()


class World:
    """An operator's host: a checked set, a prior engine, config and data, and the records kept
    apart from them."""

    def __init__(self, base, links=3, config="config", data="data"):
        self.base = Path(base)
        self.foreign, self.owner, self.limit, self.sqlite = [], 12345, None, None
        self.config, self.data = self.base / config, self.base / data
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
            write(self.store / name, PLANTED)
        write(self.store / "bindings", f"1 discord {self.store}/discord.webhook\n")
        self.task()
        write(self.ledger / "ledger-key.pem", PLANTED)
        write(self.config / "engine.pub", "public")
        write(self.config / "engine.key", PLANTED)
        event_log(self.data / "events.db")
        event_log(self.kept / "backup.db")
        self.links(links)

        self.answer("task-kernel machine-runner --check", 0)
        self.answer("attest pinned", 0)
        self.answer(f"attest link-key {self.store}/transport.key", 0, ENROLLED + "\n")
        self.answer("hyalos os ledger", 0, PEM)
        self.answer("hyalos policy show", 0, f"# approved at event 5\n{POLICY.rstrip()}\n")
        self.answer(f"task-kernel ledger-public {self.ledger}", 0, PEM)

    def stub(self, name):
        return STUB.format(python=sys.executable, home=str(self.home), name=name, planted=PLANTED)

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
        env = {name: value for name, value in env.items() if value is not None}
        script = [str(HERE / "readiness.py")]
        if self.foreign or self.limit or self.sqlite:
            script = ["-c", ALTERED, script[0], json.dumps([str(p) for p in self.foreign]),
                      str(self.limit or 120), str(self.owner), json.dumps(self.sqlite)]
        done = subprocess.run([sys.executable, "-I", *script, *args],
                              env=env, capture_output=True, text=True)
        expect(args[0], PLANTED not in done.stdout + done.stderr, "it printed what was planted")
        expect(args[0], "Traceback" not in done.stderr, done.stderr)
        return done

    def set_args(self):
        return ["--set", str(self.set), "--inventory", str(self.kept / "inventory.json"),
                "--sha256", self.inventory_sha, "--commit", COMMIT]

    def check(self, *more, confirm=("webhook", "canary", "clients"), head=HEAD,
              **env):
        args = ["check", *self.set_args(), "--pins", str(self.kept / "pins"),
                "--enrolled", str(self.kept / "enrolled"),
                "--ledger-public", str(self.kept / "ledger.pub"),
                "--policy", str(self.kept / "policy.cedar"), "--head", head]
        for name in confirm:
            args += ["--confirmed", name]
        return self.run(*args, *more, **env)

    def upgrade(self, *more, confirm=("coding", "keys-backup", "prior-verification"),
                coding=False,
                head=HEAD, **env):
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
        return self.run(*args, *more, **env)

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


def passed(case, done, *checks):
    """These checks passed, in this order, and no other was made."""
    said = [l.removeprefix("ok: ") for l in done.stdout.splitlines() if l.startswith("ok: ")]
    expect(case, said == list(checks), f"passed {said}, not {list(checks)}")


def held_back(case, done, check, *others):
    """`check` was refused, and just these others were not made because of it."""
    ending = f": not checked until {check} passes (owner: operator)"
    lines = [l.replace("(owner: customer)", "(owner: operator)") for l in done.stderr.splitlines()]
    said = [l.removeprefix("refused: ").removesuffix(ending) for l in lines if l.endswith(ending)]
    expect(case, said == list(others), f"{check} held back {said}, not {list(others)}")
    expect(case, done.returncode == 1 and len([l for l in lines if l.startswith("refused: ")]) ==
           1 + len(others), done.stderr)


# What the gate may start: nothing that decides, writes or runs.
ALLOWED = [["machine-runner", "--check"], ["pinned"], ["link-key"], ["os", "ledger", "public"],
           ["log", "verify"], ["log", "restore"], ["policy", "show"], ["ledger-public"]]


def s_03_1_e1_a_finished_setup_is_ready(case):
    w = world()
    before = w.snapshot()
    done = w.check()
    expect(case, done.returncode == 0, done.stderr)
    expect(case, done.stdout.splitlines()[-1] == f"ready at {COMMIT}: task advisories", done.stdout)
    passed(case, done, "set", "PATH", "clients", "host", "directories", "settings",
           "customer pins", "notary listener", "canary", "model credential", "transport enrolment",
           "bindings", "webhook destination", "ledger key", "log head", "policy", "task files")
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
                            (lambda p: p.chmod(0o000), "does not have mode 600 or 400"),
                            (lambda p: p.chmod(0o700), "does not have mode 600 or 400"),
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
        w = current = world()
        w.foreign = [w.store / name]
        refused(case, w.check(), check, "is not owned by you")
        w = current = world()
        (w.store / name).chmod(0o400)
        expect(case, w.check().returncode == 0, f"{name} with mode 400 was refused")
    # A program that never ends is not an answer.
    w = current = world()
    w.answer("task-kernel machine-runner --check", "hang")
    w.limit = 8
    done = w.check()
    refused(case, done, "host", "failed its check")
    alone(case, done)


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
    # What a refusal holds back: a check that would start the set, or read what was refused.
    w = current = world()
    (w.set / "install/task-kernel").write_text("altered")
    done = w.check()
    held_back(case, done, "set", "host", "model credential", "transport enrolment", "ledger key",
              "log head", "policy", "task files")
    expect(case, w.started() == [], "it started a program of an altered set")
    w = current = world()
    w.settings(notary_signer_public="02")
    held_back(case, w.check(), "settings", "customer pins", "notary listener", "ledger key")
    w = current = world()
    held_back(case, w.check(head="8:" + "ab" * 32), "log head", "policy")
    # The directories, where most operators have them: under HOME, or where XDG says.
    unset = {"HYALOS_CONFIG_DIR": None, "HYALOS_DATA_DIR": None}
    w = current = world(config=".config/hyalos", data=".local/share/hyalos")
    done = w.check(**unset)
    expect(case, done.returncode == 0, f"the default directories: {done.stderr}")
    xdg = {"XDG_CONFIG_HOME": str(w.base / ".config"), "XDG_DATA_HOME": str(w.base / ".local/share")}
    done = w.check(**unset, **xdg, HOME=str(w.home))
    expect(case, done.returncode == 0, f"the XDG directories: {done.stderr}")
    for name in unset:
        done = w.check(**{name: "relative"})
        expect(case, done.returncode == 1 and f"{name} is not an absolute path" in done.stderr
               and done.stdout == "", f"a relative {name} was taken")
    trial(lambda w: w.foreign.append(w.config), "directories", "config directory is not yours")
    trial(lambda w: w.foreign.append(w.store / "tasks"), "task files", "is not yours")
    trial(lambda w: w.settings(notary_transport_public="30" * 513), "settings",
          "is not one of the four", only=False)
    # Another engine on PATH, or none.
    trial(lambda w: w.switch(w.old), "PATH", "is not the set's engine/hyalos")
    trial(lambda w: (w.bin / "hyalos").unlink(), "PATH", "no hyalos is on PATH")
    # The four settings.
    trial(lambda w: w.settings(install="/opt/other"), "settings", "install is not the checked", only=False)
    for key in ("install", "notary_address", "notary_transport_public", "notary_signer_public"):
        trial(lambda w: w.settings(**{key: None}), "settings", f"does not set {key}", only=False)
        trial(lambda w: w.settings(**{key: PLANTED}), "settings", "is not one of the four", only=False)
    trial(lambda w: w.settings(token=PLANTED), "settings", "line 5 is not one", only=False)
    trial(lambda w: w.settings(notary_address="h:0"), "settings", "line 2 is not one", only=False)
    trial(lambda w: w.settings(notary_address="h:65536"), "settings", "line 2 is not", only=False)
    trial(lambda w: write(w.store / "settings", (w.store / "settings").read_text()
                          + f"install = {w.set}/install\n"), "settings", "line 5 is not", only=False)
    trial(lambda w: w.foreign.append(w.store / "settings"), "settings", "changed by others", only=False)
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

    trial(lambda w: write(w.kept / "pins", "x" * 65537), "customer pins", "is over 65536 bytes",
          "customer")
    trial(lambda w: ((w.kept / "pins").unlink(), (w.kept / "pins").mkdir()), "customer pins",
          "is not a regular file", "customer")

    def inside(name, place):
        def move(w):
            shutil.move(w.kept / name, getattr(w, place) / name)
            (w.kept / name).symlink_to(getattr(w, place) / name)
        return move

    for place in ("config", "data"):
        trial(inside("pins", place), "customer pins", "inside the install", "customer")
        trial(inside("ledger.pub", place), "ledger key", "inside the install")
        trial(inside("enrolled", place), "transport enrolment", "inside the install")
    trial(lambda w: w.server.close(), "notary listener", "nothing answers", "customer")
    # What only a person knows.
    trial(nothing, "canary", "pass --confirmed canary", "customer", confirm=("webhook", "clients"))
    trial(nothing, "webhook destination", "pass --confirmed webhook", confirm=("canary", "clients"))
    trial(nothing, "clients", "pass --confirmed clients", confirm=("webhook", "canary"))
    # What the set's own programs say.
    trial(lambda w: w.answer("attest pinned", 1), "model credential", "does not send")
    trial(lambda w: w.answer(f"attest link-key {w.store}/transport.key", 1, ENROLLED + "\n"),
          "transport enrolment", "cannot use transport.key")
    trial(lambda w: write(w.kept / "enrolled", "32" * 60), "transport enrolment",
          "not the key the customer enrolled")
    trial(lambda w: w.answer("hyalos os ledger", 1), "ledger key", "cannot be printed")
    trial(lambda w: w.answer("hyalos os ledger", 0, PEM.replace("MFk", "MFl")), "ledger key",
          "not the pinned one")
    trial(lambda w: (w.ledger / "ledger-key.pem").chmod(0o640), "ledger key", "mode 600")
    trial(lambda w: w.foreign.append(w.ledger / "ledger-key.pem"), "ledger key", "mode 600")
    trial(lambda w: write(w.ledger / "notes", "x"), "ledger key", "does not hold exactly")
    trial(lambda w: (w.ledger.rename(w.base / "moved"), w.ledger.symlink_to(w.base / "moved")),
          "ledger key", "hyalos-ledger is not a directory")
    trial(lambda w: w.ledger.chmod(0o750), "ledger key", "hyalos-ledger is not yours alone")

    def links_file(w):
        shutil.rmtree(w.ledger / "ledger")
        write(w.ledger / "ledger", "x")

    trial(links_file, "ledger key", "the links directory is not a directory")
    trial(nothing, "log head", "does not verify", head="8:" + "ab" * 32, only=False)
    trial(nothing, "log head", "--head is not", head="7", only=False)
    # Bindings.
    for line in ("1 discord", "2 discord /x", "1  discord /x", "01 discord /x", "1 discord x"):
        trial(lambda w: write(w.store / "bindings", line + "\n"), "bindings", "a bindings line is not")
    trial(lambda w: write(w.store / "bindings", f"1 discord {w.store}/discord.webhook"),
          "bindings", "a bindings line is not")
    trial(lambda w: write(w.store / "bindings", f"1 discord {w.store}/discord.webhook\n" * 2),
          "bindings", "a bindings line is not")
    trial(lambda w: (w.store / "bindings").write_bytes(
        f"1 discord {w.store}/discord.webhook\r\n".encode()), "bindings", "a bindings line is not")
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
    # Only a permit this can read, that no forbid takes back, is one.
    action = 'permit (principal, action {}, resource);\n'.format
    program, post = 'resource.name == "program"', 'resource.name == "effect.1"'
    none, taken = "has no run_program permit", "has a forbid that covers run_program"
    starter = (HERE.parent / "core/hyalos/policies/starter.cedar").read_text()
    for text, what in (
            (starter, none),
            (starter + POLICY, None),
            (POLICY.replace(f" || {post}", ""), none),
            (POLICY.replace(f" || {post}", "") + POLICY.replace(f"{program} || ", ""), None),
            (POLICY.replace("permit", "// permit").replace("when", "// when"), none),
            (POLICY.replace("||", "&&"), none),
            (POLICY.replace("principal,", "principal is Job,"), none),
            (POLICY.replace("when {", "unless {"), none),
            (POLICY.replace("permit", "forbid"), taken),
            (POLICY + "forbid (principal, action, resource);\n", taken),
            (POLICY + 'forbid (principal, action in Action::"routine", resource);\n', taken),
            (POLICY + f"forbid (principal, action, resource) when {{ {post} }};\n", taken),
            (POLICY + "forbid (principal, action, resource) unless { context.approved };\n", taken),
            (POLICY + 'forbid (principal is Job, action == Action::"run_program", resource);\n', taken),
            (POLICY + 'forbid (principal is Job, action == Action::"push", resource);\n', None),
            (POLICY + 'forbid (principal, action == Action::"push", resource)\n'
                      'when { resource.name == "; permit (" };\n', None),
            (action('in Action::"routine"'), None),
            (action('== Action::"routine"'), none),
            (action('in [Action::"read", Action::"run_program"]'), None),
            (action('in [Action::"read"]'), none),
            # What only looks like a comment, an annotation or another name to a careless reader.
            (POLICY + '// note\rforbid (principal, action == Action::"run_program", resource);\n', taken),
            (POLICY + '@id("x ) permit ( y ) ") forbid (principal, action, resource);\n', taken),
            (POLICY + '@id forbid (principal, action, resource);\n', taken),
            (POLICY + 'forbid (principal, action, resource)\n'
                      'when { resource.name == "progr\\u{61}m" };\n', taken),
            ('@id("; forbid (principal, action, resource)")\n' + POLICY, None),
            ("@id\n" + POLICY, None),
            (POLICY + "wat", taken)):
        w = current = world()
        write(w.kept / "policy.cedar", text)
        w.answer("hyalos policy show", 0, f"# approved at event 5\n{text.rstrip()}\n")
        done = w.check()
        if what:
            refused(case, done, "policy", what)
            alone(case, done)
        else:
            expect(case, done.returncode == 0, f"refused a policy that permits: {text}{done.stderr}")
    # The task's ordered files are the checked set's.
    trial(lambda w: (w.store / "tasks/advisories").unlink(), "task files", "is missing")
    trial(lambda w: (w.store / "tasks/advisories").chmod(0o644), "task files", "open to group")
    for mode in (0o500, 0o700):
        trial(lambda w: (w.store / "tasks/advisories").chmod(mode), "task files", "mode 600 or 400")
    trial(lambda w: (w.store / "tasks/advisories").write_bytes(
        (w.store / "tasks/advisories").read_bytes().replace(b"\n", b"\r\n")), "task files",
          "does not name the checked set's")
    trial(lambda w: (w.store / "tasks").chmod(0o770), "task files", "others can change it")
    trial(lambda w: w.foreign.append(w.store / "tasks/advisories"), "task files", "not owned by you")

    def of_root(w):  # which the set's own check and the engine take, and the start helper does not
        w.foreign, w.owner = [w.set / "tasks/advisories/sdk.py"], 0

    trial(of_root, "task files", "a task file is not owned by you")
    w = current = world()
    refused(case, w.check("--task", "../settings"), "task files", "--task is not a task name")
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
    base = ("set", "prior install", "no run in progress", "log head", "backup", "way back",
            "coding", "keys backup")
    ledger = ("ledger key", "link inventory", "links")
    passed(case, done, *base, *ledger, "prior verification")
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
    done = w.upgrade(confirm=("coding", "keys-backup"))
    expect(case, done.returncode == 0 and "at 0 links" in done.stdout, done.stderr)
    passed(case, done, *base, *ledger, "unused ledger")

    # Coding only: the log and the coding path alone, and no ledger is asked for or made.
    w = current = world()
    w.switch(w.old)
    shutil.rmtree(w.ledger)
    done = w.upgrade(coding=True, confirm=("coding", "keys-backup"))
    expect(case, done.returncode == 0 and "coding only" in done.stdout, done.stderr)
    passed(case, done, *base, "no ledger")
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
    # The new set: nothing in it is started, and what needs it is not checked.
    for spoil in (lambda w: (w.set / "install/task-kernel").write_text("altered"),
                  lambda w: (w.set / "engine/hyalos").write_text("altered"),
                  lambda w: (w.set / "install/attest").unlink()):
        for coding in (False, True):
            w = current = world()
            w.switch(w.old)
            if coding:
                shutil.rmtree(w.ledger)
            spoil(w)
            before = w.snapshot()
            done = w.upgrade(coding=coding)
            refused(case, done, "set", "install/" if "install/" in done.stderr else "engine/hyalos")
            held_back(case, done, "set", "backup", *(() if coding else ("ledger key",)))
            expect(case, {name for name, _, _, _ in w.started()} == {"hyalos-old"},
                   "it started a program of a set that does not match")
            expect(case, w.snapshot() == before, "the prior install was changed")
    # The prior engine, and the inventory, hold back what is asked of them.
    w = trial(lambda w: w.old.write_text("#!/bin/sh\n"), "prior install", "not the file recorded",
              only=False)
    held_back(case, w.upgrade(), "prior install", "log head", "backup")
    expect(case, "hyalos-old" not in {name for name, _, _, _ in w.started()},
           "it started an engine that is not the recorded one")
    w = trial(lambda w: (w.kept / "links.json").unlink(), "link inventory", "is missing", only=False)
    held_back(case, w.upgrade(), "link inventory", "links")
    # The backup.
    trial(lambda w: write(w.kept / "backup.db", "truncated"), "backup", "does not restore")
    trial(lambda w: (w.kept / "backup.db").unlink(), "backup", "is missing")

    trial(lambda w: ((w.kept / "backup.db").unlink(), (w.kept / "backup.db").mkdir()), "backup",
          "the backup is not a regular file")

    def in_data(w):
        shutil.move(w.kept / "backup.db", w.data / "backup.db")
        (w.kept / "backup.db").symlink_to(w.data / "backup.db")

    trial(in_data, "backup", "inside the install")

    def in_config(w):
        shutil.move(w.kept / "backup.db", w.config / "backup.db")
        (w.kept / "backup.db").symlink_to(w.config / "backup.db")

    trial(in_config, "backup", "inside the install")
    trial(lambda w: w.answer("hyalos-old log verify", 1), "log head", "does not verify", only=False)
    trial(lambda w: w.answer("hyalos log verify", 1), "backup", "the new engine does not verify")
    trial(lambda w: event_log(w.data / "events.db", "8:" + "ab" * 32), "log head", "does not verify")
    trial(nothing, "keys backup", "pass --confirmed keys-backup",
          confirm=("coding", "prior-verification"))
    trial(nothing, "coding", "pass --confirmed coding", confirm=("keys-backup", "prior-verification"))
    trial(lambda w: shutil.rmtree(w.ledger), "coding", "pass --confirmed coding", coding=True,
          confirm=("keys-backup",))
    # The prior install.
    trial(lambda w: w.old.write_text("#!/bin/sh\n"), "prior install", "not the file recorded",
          only=False)
    trial(lambda w: setattr(w, "old_sha", w.old_sha.upper()), "prior install",
          "--prior-sha256 is not 64", only=False)
    trial(lambda w: w.old.chmod(0o775), "prior install", "only you or root can change", only=False)
    trial(lambda w: w.foreign.append(w.old), "prior install", "only you or root can change", only=False)

    def in_set(w):
        w.old, w.old_sha = w.set / "engine/hyalos", sha((w.set / "engine/hyalos").read_bytes())
        w.switch(w.old)

    trial(in_set, "prior install", "inside the new set", only=False)
    # The pinned key: another ledger key, or a pin that is not one.
    w = trial(lambda w: write(w.kept / "ledger.pub", PEM.replace("MFk", "MFl")), "ledger key",
              "is not the pinned one")
    expect(case, (w.ledger / "ledger-key.pem").exists(), "the ledger key is gone")
    trial(lambda w: write(w.kept / "ledger.pub", PLANTED), "ledger key", "not one PEM")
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

    def kept_links(change):
        def spoil(w):
            kept = json.loads((w.kept / "links.json").read_text())
            change(kept)
            write(w.kept / "links.json", json.dumps(kept))
            w.links_sha = sha((w.kept / "links.json").read_bytes())
        return spoil

    trial(kept_links(lambda k: k.update(links=2)), "links", "disagrees with itself")
    trial(kept_links(lambda k: k.update(schema="other")), "link inventory", "is not a hyalos",
          only=False)

    trial(lambda w: setattr(w, "links_sha", w.links_sha.upper()), "link inventory",
          "--links-sha256 is not 64", only=False)

    def not_json(w):
        write(w.kept / "links.json", "not json")
        w.links_sha = sha(b"not json")

    trial(not_json, "link inventory", "it cannot be read", only=False)

    for place in ("config", "data"):
        def in_install(w, place=place):
            shutil.move(w.kept / "links.json", getattr(w, place) / "links.json")
            (w.kept / "links.json").symlink_to(getattr(w, place) / "links.json")

        trial(in_install, "link inventory", "inside the install", only=False)
    trial(nothing, "prior verification", "pass --confirmed prior-verification", "customer",
          confirm=("coding", "keys-backup"))
    # A used ledger is never taken for an unused one, nor for none: the event log is asked, since
    # files can be removed.
    used = "shows a hyalOS program was decided or run"
    signs = ((lambda w: (w.data / "hyalos-os/runs/4").mkdir(parents=True), used),
             (lambda w: event_log(w.data / "events.db", kinds=("program.decided",)), used),
             (lambda w: event_log(w.data / "events.db", kinds=("record.linked",)), used),
             (lambda w: event_log(w.data / "events.db", anchors=('{"tasks": [], "programs": [{}]}',)), used),
             # A hand run wrote no event. What it left is its key.
             (lambda w: write(w.base / ".config/hyalos-spike/ledger-key.pem", PLANTED), "made by hand"),
             (lambda w: write(w.base / ".config/hyalos-spike.retired/ledger-key.pem", PLANTED),
              "made by hand"))
    for sign, what in signs:
        trial(sign, "unused ledger", what, links=0)
        trial(lambda w: (shutil.rmtree(w.ledger), sign(w)), "no ledger", what, coding=True)
    trial(nothing, "no ledger", "has a hyalOS ledger", coding=True)
    # An unused ledger beside a hand run's key: nothing shows it is the only one.
    trial(lambda w: write(w.base / ".config/hyalos-spike/ledger-key.pem", PLANTED), "unused ledger",
          "see the guide's table", links=0)
    # A run in progress or waiting holds a lock, and its runner is the prior engine. One that ended
    # left the file, unlocked.
    for name in ("data/runs/task-4.lock", "data/runs/start-0a.lock", "data/runs/task-4.held",
                 "config/hyalos-ledger"):
        w = current = world()
        w.switch(w.old)
        if name.startswith("data"):
            write(w.base / name, "")
        with contextlib.closing(Held(w.base / name)):
            done = w.upgrade()
        refused(case, done, "no run in progress", "a run is in progress or waiting")
        alone(case, done)
        done = w.upgrade()
        expect(case, done.returncode == 0, f"{name}: refused with no run: {done.stderr}")
    trial(lambda w: write(w.data / "runs/task-4.lock", "", 0o000), "no run in progress",
          "cannot be read")
    # A run started in a terminal holds no lock: the log shows its task open.
    task = lambda done, cancelled=None: json.dumps({"tasks": [
        {"id": 3, "completed_at": done, "cancelled": cancelled}], "programs": []})
    for state, kinds, open_tasks in (
            ((), ("task.created",), "1"),
            ((), ("task.created", "task.created", "task.completed 1"), "2"),
            ((), ("task.created", "task.created"), "1, 2"),
            ((), ("task.created", "task.completed 1", "task.created", "task.cancelled 3"), ""),
            ((task(None),), ("policy.approved",), "3"),
            ((task(None),), ("task.completed 3",), ""),
            ((task(9),), ("policy.approved",), ""),
            ((task(None, {"by": "human"}),), ("policy.approved",), ""),
            ((task(None), task(9)), ("policy.approved",), "")):
        w = current = world()
        w.switch(w.old)
        event_log(w.data / "events.db", kinds=kinds, anchors=state, first=20 if state else 1)
        done = w.upgrade()
        if open_tasks:
            refused(case, done, "no run in progress", f"tasks open in the log: {open_tasks}.")
            alone(case, done)
            done = w.upgrade("--confirmed", "idle")
        expect(case, done.returncode == 0, f"{kinds}: {done.stderr}")
    trial(lambda w: event_log(w.data / "events.db", anchors=("{}",)), "no run in progress",
          "cannot be read")
    trial(lambda w: setattr(w, "sqlite", [3, 36, 9]), "no run in progress", "older than 3.37",
          only=False)
    trial(lambda w: (w.data / "runs").mkdir(mode=0o000), "no run in progress", "cannot be read")
    trial(lambda w: event_log(w.data / "events.db", version=28), "way back", "newer than version 27")
    # Whether the prior engine could open the log once the new one has written to it.
    old = lambda w: event_log(w.data / "events.db", version=26)
    trial(old, "way back", "older than version 27")
    trial(lambda w: event_log(w.data / "events.db", kinds=()), "way back", "older than version 27")
    w = current = world()
    w.switch(w.old)
    old(w)
    expect(case, w.upgrade("--confirmed", "one-way").returncode == 0, "one-way was not accepted")
    # An old log an engine of this version has written to since: the last event tells, not the first.
    w = current = world()
    w.switch(w.old)
    old(w)
    log = sqlite3.connect(w.data / "events.db")
    log.execute("INSERT INTO events (kind, schema_version) VALUES ('job.created', 27)")
    log.commit()
    log.close()
    done = w.upgrade()
    expect(case, done.returncode == 0, done.stderr)
    source = (HERE.parent / "core/types/src/event.rs").read_text()
    expect(case, "pub const SCHEMA_VERSION: u32 = 27;" in source,
           "the engine writes another version: change EVENTS in readiness.py and the guide")
    expect(case, "\nEVENTS = 27 " in (HERE / "readiness.py").read_text(), "EVENTS is not 27")
    w = current = world(links=0)
    w.switch(w.old)
    event_log(w.data / "events.db", anchors=('{"tasks": [], "programs": []}', '{"tasks": []}'))
    expect(case, w.upgrade().returncode == 0, "a compacted log with no program was refused")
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
    unused = lambda: w.run("chain", "record", links, "--unused", "--data", str(w.data))
    refused(case, unused(), "links", "was decided or run")
    # A used ledger whose links and runs were removed: the log still says so.
    shutil.rmtree(w.data / "hyalos-os")
    event_log(w.data / "events.db", kinds=("program.decided",))
    refused(case, unused(), "links", "was decided or run")
    # A decision that is still only in the log's write-ahead file.
    event_log(w.data / "events.db")
    live = sqlite3.connect(w.data / "events.db")
    live.execute("PRAGMA journal_mode = WAL")
    live.execute("PRAGMA wal_autocheckpoint = 0")
    live.execute("INSERT INTO events (kind) VALUES ('program.decided')")
    live.commit()
    refused(case, unused(), "links", "was decided or run")
    live.close()
    (w.data / "events.db").write_text("not a log")
    refused(case, unused(), "links", "the event log cannot be read")
    (w.data / "events.db").unlink()
    refused(case, unused(), "links", "the event log is missing")
    w = current = world()
    done = w.run("chain", "record", str(w.ledger / "ledger"), "--unused", "--data", str(w.data))
    refused(case, done, "links", "so it was used")
    (w.base / "linked").symlink_to(w.ledger / "ledger")
    done = w.run("chain", "compare", str(w.base / "linked"), "--links", str(w.kept / "links.json"),
                 "--links-sha256", w.links_sha)
    refused(case, done, "links", "is not a directory")
    # A later inventory is recorded only over an unchanged start of the chain.
    w = current = world()
    links = w.ledger / "ledger"
    after = lambda: w.run("chain", "record", str(links), "--after", str(w.kept / "links.json"),
                          "--after-sha256", w.links_sha)
    body = {"seq": 3, "prev": sha((links / "00002.json").read_bytes())}
    write(links / "00003.json", json.dumps(body))
    write(links / "00003.rekor.json", "{}")
    done = after()
    expect(case, done.returncode == 0 and json.loads(done.stdout)["links"] == 4, done.stderr)
    write(links / "00001.rekor.json", "{}")
    done = after()
    refused(case, done, "links", "substituted: '00001.rekor.json'")
    expect(case, done.stdout == "", "it printed an inventory it refused")
    w = current = world()
    links = w.ledger / "ledger"
    for name in ("00002.json", "00002.rekor.json"):
        (links / name).unlink()
    refused(case, after(), "links", "truncated: 2 links")
    expect(case, not (HERE / "__pycache__").exists(), "a run left bytecode in preview/")
    # The committed evidence's chain, which the monitor wrote.
    real = str(HERE.parent / "hyalos-os/evidence/ledger")
    done = w.run("chain", "record", real)
    expect(case, done.returncode == 0 and json.loads(done.stdout)["links"] == 12, done.stderr)


def s_03_command_line_is_closed(case):
    w = world()
    for args in (["check"], ["upgrade", *w.set_args(), "--head", HEAD], ["run"], [],
                 ["chain", "record", "/x", "--after", "/y"],
                 ["chain", "record", "/x", "--after", "/y", "--after-sha256", "0", "--unused"]):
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
                left = Path(worlds.pop())
                if (left / "data/runs").is_dir():
                    (left / "data/runs").chmod(0o700)  # one case takes the mode away
                shutil.rmtree(left)
        print(f"{'ok' if failures == before else 'FAILED'} {case.__name__}")
    if failures:
        print(f"test-readiness: {failures} failed")
        return 1
    print(f"test-readiness: every case passed ({cases} runs)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
