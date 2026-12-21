#!/usr/bin/env python3
"""Checks that a hyalOS preview install is ready, and that an existing one may be switched.

    python3 -I preview/readiness.py check SET --pins <file> --enrolled <file>
        --ledger-public <file> --policy <file> --head <seq:hash> [--task advisories]
        --confirmed webhook --confirmed canary --confirmed clients
    python3 -I preview/readiness.py upgrade SET --prior <hyalos> --prior-sha256 <hex>
        --backup <file> --head <seq:hash> --confirmed coding --confirmed keys-backup
        [--confirmed one-way] [--confirmed idle]
        (--coding-only | --ledger-public <file> --links <file> --links-sha256 <hex>
         [--confirmed prior-verification])
    python3 -I preview/readiness.py chain record <links>
        [--unused --data <dir> | --after <file> --after-sha256 <hex>]
    python3 -I preview/readiness.py chain compare <links> --links <file> --links-sha256 <hex>

    SET is --set <dir> --inventory <file> --sha256 <hex> --commit <commit>, as build.py check takes.

Slice 3 of docs/plans/hyalos-preview (S-03.1, S-03.2); the guide is
docs/operations/hyalos-tasks.md. The operator runs it in their own terminal.

It decides nothing and changes nothing: it approves no policy, makes no key, moves no file,
switches no install and starts no run. This script looks at a credential by its metadata only and
never reads one. The programs it starts read their own, as they do when the operator types the same
commands: `attest` the model credential and the transport key, `hyalos policy show` the engine's
key, and `hyalos os ledger public` and `task-kernel ledger-public` the ledger's, to print its public
half. No program of the set starts until the set matches its retained inventory. `upgrade` restores
the backup only into a private temporary directory, which it removes.

Each check that fails prints `refused: <check>: <what> (owner: <who>)`, never a value a file
holds, and the exit is 1. What only a person can know (where the webhook posts, that the canary is
fresh, which engine each client starts, that a coding job ran, that the keys are backed up) is refused until they say so with
--confirmed.
"""

import argparse
import contextlib
import fcntl
import hashlib
import importlib.util
import io
import json
import os
import re
import shutil
import socket
import sqlite3
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

EVENTS = 27  # the event version this commit's engine writes (core/types/src/event.rs)
LINKS_SCHEMA = "hyalos.preview-links/1"
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
HEAD = re.compile(r"[0-9]{1,20}:[0-9a-f]{64}\Z")
LINK_FILE = re.compile(r"([0-9]{5,})(\.json|\.rekor\.json|\.ots)\Z")
PEM = re.compile(r"-----BEGIN PUBLIC KEY-----\n[A-Za-z0-9+/=\n]+-----END PUBLIC KEY-----\n\Z")
LIMIT = 120  # seconds, for each program started

OPERATOR, CUSTOMER = "operator", "customer"

# `task-kernel machine-runner --check`'s exits (hyalos-os/monitor/src/runner.rs, NO_KVM and on).
RUNNER = {
    1: "/dev/kvm is missing or cannot be opened",
    3: "this kernel has no Landlock, or it is turned off",
    4: "the seccomp filter does not install",
}


def sibling(name):
    """preview/build.py, which owns the set's file list and its check. `python3 -I` keeps this
    directory off the import path, so it is loaded by its path."""
    path = Path(__file__).resolve().parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


build = sibling("build")


class Refused(Exception):
    """What a check found wrong, in fixed words and names, never a value."""


class Report:
    """Every check's outcome. A check that raises anything but Refused is refused too: what it
    could not read is unknown, and unknown is never ready."""

    def __init__(self):
        self.failed = set()

    def run(self, name, owner, check, needs=()):
        missing = [need for need in needs if need in self.failed]
        if missing:
            self.failed.add(name)
            print(f"refused: {name}: not checked until {missing[0]} passes (owner: {owner})",
                  file=sys.stderr)
            return None
        try:
            value = check()
        except Refused as refused:
            what = str(refused)
        except (OSError, ValueError, KeyError, TypeError):
            what = "it cannot be read"
        else:
            print(f"ok: {name}", flush=True)
            return value
        self.failed.add(name)
        print(f"refused: {name}: {what} (owner: {owner})", file=sys.stderr)
        return None

    def end(self, passed):
        if self.failed:
            print("not ready: no run was started and nothing was changed", file=sys.stderr)
            return 1
        print(passed)
        return 0


# --- what the engine's own rules say ------------------------------------------------------------


def directories():
    """The engine's config and data directories, by its rule (core/hyalos/src/paths.rs)."""
    found = []
    for own, xdg, under in (("HYALOS_CONFIG_DIR", "XDG_CONFIG_HOME", ".config"),
                            ("HYALOS_DATA_DIR", "XDG_DATA_HOME", ".local/share")):
        if os.environ.get(own):
            path = Path(os.environ[own])
            if not path.is_absolute():
                raise SystemExit(f"refused: {own} is not an absolute path")
        elif os.path.isabs(os.environ.get(xdg, "")):
            path = Path(os.environ[xdg]) / "hyalos"
        elif os.path.isabs(os.environ.get("HOME", "")):
            path = Path(os.environ["HOME"]) / under / "hyalos"
        else:
            raise SystemExit(f"refused: set HOME or {own}")
        found.append(path)
    return found


def look(path, what):
    try:
        return path.lstat()
    except FileNotFoundError:
        raise Refused(f"{what} is missing") from None
    except OSError:
        raise Refused(f"{what} cannot be looked at") from None


def private_file(path, what, limit=4096):
    """The engine's rule for a credential (`credential` in core/hyalos/src/run_cmd/os.rs), by
    metadata alone: the file is never opened here."""
    info = look(path, what)
    if not stat.S_ISREG(info.st_mode):
        raise Refused(f"{what} is not a regular file")
    if info.st_uid != os.geteuid():
        raise Refused(f"{what} is not owned by you")
    if info.st_mode & 0o077:
        raise Refused(f"{what} is open to group or others")
    if stat.S_IMODE(info.st_mode) not in (0o600, 0o400):
        raise Refused(f"{what} does not have mode 600 or 400")
    if not 1 <= info.st_size <= limit:
        raise Refused(f"{what} is empty or over {limit} bytes")


def private_dir(path, what):
    info = look(path, what)
    if not stat.S_ISDIR(info.st_mode):
        raise Refused(f"{what} is not a directory")
    if info.st_uid != os.geteuid() or info.st_mode & 0o077:
        raise Refused(f"{what} is not yours alone (mode 700)")


def public_text(path, what, limit=65536):
    """A file that holds no secret: read whole, if it is a regular file others cannot change. Its
    bytes are taken as they are, since the engine's own readers do not forgive a carriage return."""
    info = look(path, what)
    if not stat.S_ISREG(info.st_mode):
        raise Refused(f"{what} is not a regular file")
    if info.st_uid not in (os.geteuid(), 0) or info.st_mode & 0o022:
        raise Refused(f"{what} can be changed by others")
    if info.st_size > limit:
        raise Refused(f"{what} is over {limit} bytes")
    try:
        return path.read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError):
        raise Refused(f"{what} cannot be read") from None


def kept_apart(path, what, *places):
    """An independent record is one the install does not hold."""
    real = Path(os.path.realpath(path))
    for place in places:
        place = Path(os.path.realpath(place))
        if real == place or place in real.parents:
            raise Refused(f"{what} is inside the install it is meant to check")


def call(argv, config, data, stdin=None):
    """Starts a program with an environment of its own. Returns its exit code and output, which no
    caller prints; no code when it could not start or outlived its limit."""
    env = {"PATH": "/usr/bin:/bin", "HOME": os.environ.get("HOME", "/nonexistent"),
           "HYALOS_CONFIG_DIR": str(config), "HYALOS_DATA_DIR": str(data)}
    try:
        done = subprocess.run([str(a) for a in argv], env=env, cwd="/", capture_output=True,
                              stdin=stdin or subprocess.DEVNULL, timeout=LIMIT)
    except (OSError, subprocess.TimeoutExpired):
        return None, ""
    return done.returncode, done.stdout.decode("utf-8", "replace")


def check_set(args):
    """build.py's own check, with its lines kept out of the way of this report's."""
    said = io.StringIO()
    try:
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(said):
            build.check(args.set, args.inventory, args.sha256, args.commit)
    except build.Refused as refused:
        raise Refused(str(refused)) from None
    except SystemExit:
        lines = [line.removeprefix("refused: ") for line in said.getvalue().splitlines()]
        more = f" and {len(lines) - 1} more" if len(lines) > 1 else ""
        raise Refused((lines or ["it does not match"])[0] + more) from None


def head_form(head):
    if not HEAD.match(head):
        raise Refused("--head is not <seq>:<64 hex>")


# --- check --------------------------------------------------------------------------------------


def on_path(engine):
    found = shutil.which("hyalos")
    if not found:
        raise Refused("no hyalos is on PATH")
    if os.path.realpath(found) != os.path.realpath(engine):
        raise Refused("hyalos on PATH is not the set's engine/hyalos")


def host(install, config, data):
    code, _ = call([install / "task-kernel", "machine-runner", "--check"], config, data)
    if code != 0:
        raise Refused(RUNNER.get(code, "the machine runner failed its check"))


def settings(store, install):
    """The four settings, by the engine's rule (core/hyalos/src/os_settings.rs)."""
    hexes = re.compile(r"(?:[0-9a-f]{2})+\Z")
    forms = {
        "install": os.path.isabs,
        "notary_address": lambda v: bool(re.match(r"[A-Za-z0-9.-]+:[0-9]{1,5}\Z", v))
        and 1 <= int(v.rsplit(":", 1)[1]) <= 65535,
        "notary_transport_public": lambda v: bool(hexes.match(v)) and len(v) <= 1024,
        "notary_signer_public": lambda v: bool(hexes.match(v)) and len(v) == 66,
    }
    values = {}
    for number, line in enumerate(public_text(store / "settings", "settings").split("\n"), 1):
        if not line.strip():
            continue
        key, _, value = (part.strip() for part in line.partition("="))
        if key not in forms or key in values or not forms[key](value):
            raise Refused(f"settings line {number} is not one of the four keys in its form")
        values[key] = value
    for key in forms:
        if key not in values:
            raise Refused(f"settings does not set {key}")
    if values["install"] != str(install):
        raise Refused("install is not the checked set's install directory")
    return values


def pins(path, values, config, data):
    """The customer's own record, the two lines their notary printed at enrolment."""
    kept_apart(path, "the customer's record of their notary", config, data)
    words = [line.split() for line in
             public_text(path, "the customer's record of their notary").splitlines() if line.strip()]
    found = {word[0]: word[1] for word in words if len(word) == 2}
    if len(words) != 2 or sorted(found) != ["signing", "transport"]:
        raise Refused("the customer's record is not one signing and one transport line")
    if found["signing"] != values["notary_signer_public"]:
        raise Refused("notary_signer_public is not the customer's signing key")
    if found["transport"] != values["notary_transport_public"]:
        raise Refused("notary_transport_public is not the customer's transport key")


def listener(values):
    name, port = values["notary_address"].rsplit(":", 1)
    try:
        socket.create_connection((name, int(port)), timeout=10).close()
    except OSError:
        raise Refused("nothing answers at notary_address") from None


def model(store, install, config, data):
    private_file(store / "model.key", "model.key")
    with open(store / "model.key", "rb") as key:  # handed to attest, never read here
        code, _ = call([install / "attest", "pinned"], config, data, stdin=key)
    if code != 0:
        raise Refused("attest does not send a credential of this form (ADR-0141)")


def enrolment(path, store, install, config, data):
    """`attest link-key` makes a key where there is none, so it starts only on one that is there."""
    private_file(store / "transport.key", "transport.key")
    kept_apart(path, "the enrolled key", config, data)
    enrolled = public_text(path, "the enrolled key").strip()
    code, out = call([install / "attest", "link-key", store / "transport.key"], config, data)
    if code != 0 or not out.strip():
        raise Refused("attest cannot use transport.key")
    if out.strip() != enrolled:
        raise Refused("transport.key is not the key the customer enrolled")


def bindings(store):
    """The bindings file names paths, not secrets; what it names is looked at, never read."""
    private_file(store / "bindings", "bindings")
    try:
        text = (store / "bindings").read_bytes().decode("utf-8")
    except UnicodeDecodeError:
        raise Refused("bindings is not text") from None
    bad = Refused("a bindings line is not <kind> <place> <credential path>, each kind once")
    if not text.endswith("\n") or "\r" in text:
        raise bad
    seen = {}
    for line in text[:-1].split("\n"):
        parts = line.split(" ")
        if len(parts) != 3 or parts[0] not in ("0", "1") or parts[0] in seen:
            raise bad
        if not parts[2].startswith("/"):
            raise bad
        seen[parts[0]] = parts[1:]
    if "1" not in seen:
        raise Refused("bindings has no line for kind 1, the test Discord")
    place, path = seen["1"]
    if place != "discord":
        raise Refused("the kind 1 line's place is not discord")
    path = Path(path)
    if store not in path.parents or ".." in path.parts:
        raise Refused("the kind 1 credential is not under hyalos-os in the config directory")
    private_file(path, "the kind 1 credential")


def ledger_dir(ledger):
    """`<config>/hyalos-ledger` holds the key and its links and nothing else (ADR-0150)."""
    private_dir(ledger, "hyalos-ledger")
    if sorted(os.listdir(ledger)) != ["ledger", "ledger-key.pem"]:
        raise Refused("hyalos-ledger does not hold exactly ledger-key.pem and ledger")
    key = look(ledger / "ledger-key.pem", "ledger-key.pem")
    if not stat.S_ISREG(key.st_mode) or key.st_uid != os.geteuid() \
            or stat.S_IMODE(key.st_mode) != 0o600:
        raise Refused("ledger-key.pem is not a regular file of yours with mode 600")
    if not stat.S_ISDIR(look(ledger / "ledger", "the links directory").st_mode):
        raise Refused("the links directory is not a directory")


def ledger_key(argv, pinned, ledger, config, data):
    ledger_dir(ledger)
    kept_apart(pinned, "the pinned ledger key", config, data)
    pin = public_text(pinned, "the pinned ledger key")
    if not PEM.match(pin):
        raise Refused("the pinned ledger key is not one PEM public key")
    code, out = call(argv, config, data)
    if code != 0:
        raise Refused("the ledger's public key cannot be printed")
    if out != pin:
        raise Refused("the ledger's key is not the pinned one")


def log_head(engine, head, config, data):
    head_form(head)
    code, _ = call([engine, "log", "verify", "--expect-head", head], config, data)
    if code != 0:
        raise Refused("the log does not verify against the recorded head")


TOKEN = re.compile(r'"(?:\\.|[^"\\])*"|//[^\n\r]*|\s+|\w+|::|==|!=|<=|>=|\|\||&&|.', re.DOTALL)
ACTION = r'Action :: "(\w+)"'
NAMED = r'resource \. name == "([^"]*)"'


def statements(text):
    """A Cedar policy's statements, each as (effect, scope, conditions) with one space between
    tokens and no comment. Only the shape is read: `hyalos policy approve` already checked it. A
    string is kept only if it is plain: one with an escape could spell any name, so nothing here
    can read it, and any other is some name that is none of those looked for."""
    parts = [[]]
    for token in TOKEN.findall(text):
        if token == ";":
            parts.append([])
        elif not token.isspace() and not token.startswith("//"):
            if token.startswith('"') and not re.match(r'"[\w.>/-]*"\Z', token):
                token = "?" if "\\" in token else '"?"'
            parts[-1].append(token)
    for tokens in parts:
        while tokens[:1] == ["@"]:  # an annotation: @name or @name("text")
            tokens = tokens[5:] if tokens[2:3] == ["("] else tokens[2:]
        if not tokens:
            continue
        found = re.match(r"(permit|forbid) \( ([^()]*) \) ?(.*)\Z", " ".join(tokens))
        yield found.groups() if found else ("unread", "", "")


def covers(scope, conditions):
    """What a statement says of `run_program`: the target names it covers for every job, None for
    none, or "unread" when it is not in a form this reads."""
    found = re.match(r"principal , action(?: (==|in) (.+?))? , resource\Z", scope)
    if not found:
        # Another principal or resource. It still says nothing of run_program if its action does not.
        found = re.search(r", action (==|in) (.+?) , resource", scope)
        plain = False
    else:
        plain = True
    if found and found[1]:
        names = re.findall(ACTION, found[2])
        if re.sub(ACTION, "", found[2]).strip("[], ") or not names:
            return "unread"
        reach = {"run_program"} if found[1] == "==" else {"run_program", "routine"}
        if not reach & set(names):
            return None
    if not plain:
        return "unread"
    if not conditions:
        return {"program", "effect.1"}
    when = re.match(rf"when {{ ({NAMED}(?: \|\| {NAMED})*) }}\Z", conditions)
    if when:
        return set(re.findall(NAMED, when[1]))
    return "unread"


def permits(text):
    """Whether the policy lets the advisories program run and post, as far as its text shows. No
    command asks Cedar without a job, so a form this cannot read is refused, never taken as a yes."""
    allowed = set()
    for effect, scope, conditions in statements(text):
        names = covers(scope, conditions) if effect != "unread" else "unread"
        if effect == "permit":
            allowed |= names if isinstance(names, set) else set()
        elif names == "unread" or names and names & {"program", "effect.1"}:
            raise Refused("the approved policy has a forbid that covers run_program, or that this "
                          "cannot read")
    if not {"program", "effect.1"} <= allowed:
        raise Refused("the approved policy has no run_program permit for program and effect.1 in "
                      "a form the guide gives")


def policy(engine, path, config, data):
    kept = public_text(path, "your policy file").rstrip()
    code, out = call([engine, "policy", "show"], config, data)
    if code != 0:
        raise Refused("the approved policy cannot be read")
    first, _, approved = out.partition("\n")
    if not re.match(r"# approved at event [0-9]+\Z", first):
        raise Refused("no policy is approved")
    if approved.rstrip() != kept:
        raise Refused("the approved policy is not your policy file")
    permits(kept)


def task_files(store, name, out):
    """The task setup file, by the start helper's rule (hyalos-task-start.rs), and that what it
    names is the checked set's guest and advisories files, in the order the connector frames."""
    if not re.match(r"[a-z0-9-]{1,32}\Z", name):
        raise Refused("--task is not a task name")
    tasks = look(store / "tasks", "the tasks directory")
    if not stat.S_ISDIR(tasks.st_mode) or tasks.st_uid != os.geteuid() or tasks.st_mode & 0o022:
        raise Refused("the tasks directory is not yours, or others can change it")
    private_file(store / "tasks" / name, "the task setup file")
    text = public_text(store / "tasks" / name, "the task setup file")
    want = [f"guest {out / 'guest/micropython.wasm'}"]
    want += [f"file {out / 'tasks/advisories' / part}" for part in ("contract", "sdk.py", "script.py")]
    if text != "".join(line + "\n" for line in want):
        raise Refused("the task setup file does not name the checked set's guest, contract, "
                      "sdk.py and script.py, in that order")
    for line in want:
        if look(Path(line.split(" ", 1)[1]), "a task file").st_uid != os.geteuid():
            raise Refused("a task file is not owned by you, which the start helper refuses")


def confirmed(args, name, what):
    if name not in args.confirmed:
        raise Refused(f"{what}: pass --confirmed {name} once it is so")


def check(args):
    config, data = directories()
    out = Path(os.path.abspath(args.set))
    engine, install, store = out / "engine/hyalos", out / "install", config / "hyalos-os"
    ledger = config / "hyalos-ledger"
    report = Report()
    run = report.run
    run("set", OPERATOR, lambda: check_set(args))
    run("PATH", OPERATOR, lambda: on_path(engine))
    run("clients", OPERATOR, lambda: confirmed(
        args, "clients", "you have not said every MCP client starts the set's engine"))
    run("host", OPERATOR, lambda: host(install, config, data), ["set"])
    run("directories", OPERATOR, lambda: (private_dir(config, "the config directory"),
                                          private_dir(store, "hyalos-os")))
    values = run("settings", OPERATOR, lambda: settings(store, install))
    run("customer pins", CUSTOMER, lambda: pins(args.pins, values, config, data), ["settings"])
    run("notary listener", CUSTOMER, lambda: listener(values), ["settings"])
    run("canary", CUSTOMER, lambda: confirmed(
        args, "canary", "the customer has not said canary status is fresh"))
    run("model credential", OPERATOR, lambda: model(store, install, config, data), ["set"])
    run("transport enrolment", OPERATOR,
        lambda: enrolment(args.enrolled, store, install, config, data), ["set"])
    run("bindings", OPERATOR, lambda: bindings(store))
    run("webhook destination", OPERATOR, lambda: confirmed(
        args, "webhook", "you have not said the webhook posts to the test channel"))
    run("ledger key", OPERATOR, lambda: ledger_key(
        [engine, "os", "ledger", "public"], args.ledger_public, ledger, config, data),
        ["set", "settings"])
    run("log head", OPERATOR, lambda: log_head(engine, args.head, config, data), ["set"])
    run("policy", OPERATOR, lambda: policy(engine, args.policy, config, data), ["set", "log head"])
    run("task files", OPERATOR, lambda: task_files(store, args.task, out), ["set"])
    return report.end(f"ready at {args.commit}: task {args.task}")


# --- the ledger's links ---------------------------------------------------------------------------


def digest(path):
    return build.sha256(path)


def scan(links):
    """The links directory's files, as one unbroken chain and nothing else (`read_links` and the
    chain rule in hyalos-os/audit/src/chain.rs). Whatever else is there is ambiguous."""
    info = look(links, "the links directory")
    if not stat.S_ISDIR(info.st_mode):
        raise Refused("the links directory is not a directory")
    kinds = {}
    for name in sorted(os.listdir(links)):
        found = LINK_FILE.match(name)
        if not found or f"{int(found[1]):05}" != found[1]:
            raise Refused(f"ambiguous: {ascii(name)} is not a link's file")
        if not stat.S_ISREG(look(links / name, name).st_mode):
            raise Refused(f"ambiguous: {name} is not a regular file")
        kinds.setdefault(int(found[1]), set()).add(found[2])
    previous = ""
    for seq in range(max(kinds, default=-1) + 1):
        for kind in (".json", ".rekor.json"):
            if kind not in kinds.get(seq, ()):
                raise Refused(f"missing: {seq:05}{kind}")
        try:
            link = json.loads((links / f"{seq:05}.json").read_bytes())
        except ValueError:
            raise Refused(f"damaged: {seq:05}.json is not a link") from None
        if not isinstance(link, dict) or type(link.get("seq")) is not int \
                or link["seq"] != seq or link.get("prev") != previous:
            raise Refused(f"the chain is broken at link {seq}")
        previous = digest(links / f"{seq:05}.json")
    names = [f"{seq:05}{kind}" for seq in sorted(kinds) for kind in sorted(kinds[seq])]
    return {"schema": LINKS_SCHEMA, "links": len(kinds),
            "files": [{"name": name, "sha256": digest(links / name)} for name in names]}


def ask_log(data, *queries):
    """What each query finds in the event log, read in a private copy with its write-ahead file, so
    the live log is not touched."""
    if sqlite3.sqlite_version_info < (3, 37):  # the log's tables are STRICT (core/log/src/store.rs)
        raise Refused("this Python's SQLite is older than 3.37 and cannot read the event log")
    look(data / "events.db", "the event log")
    with tempfile.TemporaryDirectory(prefix="hyalos-readiness-") as private:
        for name in ("events.db", "events.db-wal"):
            if (data / name).exists():
                shutil.copyfile(data / name, Path(private) / name)
        try:
            with contextlib.closing(sqlite3.connect(Path(private) / "events.db")) as log:
                return [log.execute(query).fetchall() for query in queries]
        except sqlite3.Error:
            raise Refused("the event log cannot be read") from None


def refuse_used(data):
    """Refuses if this install ever used hyalOS, whatever the links directory holds. Absent files
    prove nothing, so the event log is asked: the engine runs no program without the operator's
    decision on it (ADR-0149), and a decision stays in the log, or in the state its compaction
    keeps. A hand run wrote no event, but it left its key."""
    home = Path(os.environ.get("HOME", "/")) / ".config"
    for name in ("hyalos-spike", "hyalos-spike.retired"):
        if os.path.lexists(home / name / "ledger-key.pem"):
            raise Refused(f"hyalOS runs made by hand left a ledger key in ~/.config/{name}, so "
                          "nothing shows that this host has no used ledger: see the guide's table")
    used = Refused("the engine's log or data directory shows a hyalOS program was decided or run")
    try:
        if os.listdir(data / "hyalos-os/runs"):
            raise used
    except FileNotFoundError:
        pass
    events, states = ask_log(
        data, "SELECT 1 FROM events WHERE kind IN ('program.decided', 'record.linked') LIMIT 1",
        "SELECT state FROM anchors")
    if events or any(json.loads(state).get("programs") for (state,) in states):
        raise used


def read_links_inventory(path, sha256):
    if not HEX64.match(sha256):
        raise Refused("--links-sha256 is not 64 lowercase hex")
    text = public_text(path, "the link inventory", 1 << 26)
    if hashlib.sha256(text.encode()).hexdigest() != sha256:
        raise Refused("the link inventory does not have the SHA-256 given")
    kept = json.loads(text)
    files = kept.get("files") if isinstance(kept, dict) else None
    if not isinstance(files, list) or kept.get("schema") != LINKS_SCHEMA \
            or type(kept.get("links")) is not int \
            or not all(isinstance(f, dict) and sorted(f) == ["name", "sha256"]
                       and all(isinstance(v, str) for v in f.values()) for f in files):
        raise Refused("the link inventory is not a " + LINKS_SCHEMA)
    return kept


def same_links(links, kept):
    """The links are the inventory's, file for file and byte for byte."""
    have = scan(links)
    if have["links"] < kept["links"]:
        raise Refused(f"truncated: {have['links']} links, and the inventory has {kept['links']}")
    now = {f["name"]: f["sha256"] for f in have["files"]}
    then = {f["name"]: f["sha256"] for f in kept["files"]}
    for name in sorted(now.keys() | then.keys()):
        if name not in now:
            raise Refused(f"missing: {name}")
        if name not in then:
            raise Refused(f"unexpected: {name} is not in the inventory")
        if now[name] != then[name]:
            raise Refused(f"substituted: {name} is not the inventory's")
    if have != kept:
        raise Refused("the link inventory disagrees with itself")
    return kept["links"]


def grown(have, kept):
    """An earlier inventory is the start of the chain found now: nothing it listed has changed."""
    now = {f["name"]: f["sha256"] for f in have["files"]}
    if have["links"] < kept["links"]:
        raise Refused(f"truncated: {have['links']} links, and the inventory has {kept['links']}")
    for file in kept["files"]:
        if now.get(file["name"]) != file["sha256"]:
            raise Refused(f"substituted: {ascii(file['name'])} is not the earlier inventory's")


def record(args):
    found = scan(args.dir)
    if args.after:
        grown(found, read_links_inventory(args.after, args.after_sha256))
    if args.unused:
        if args.data is None:
            raise Refused("--unused needs --data, the engine's data directory")
        if found["links"]:
            raise Refused("this ledger has links, so it was used")
        refuse_used(args.data)
    elif not found["links"]:
        raise Refused("there are no links here; only a ledger just made and never used is "
                      "recorded empty, with --unused")
    text = json.dumps(found, indent=1, sort_keys=True) + "\n"
    sys.stdout.write(text)
    print(f"{found['links']} links; inventory sha256 {hashlib.sha256(text.encode()).hexdigest()}",
          file=sys.stderr)


# --- upgrade --------------------------------------------------------------------------------------


def prior(args, out):
    """The install in use now, kept where it is: the file recorded before anything changed."""
    path = Path(os.path.realpath(args.prior))
    if not HEX64.match(args.prior_sha256):
        raise Refused("--prior-sha256 is not 64 lowercase hex")
    if out == path or out in path.parents:
        raise Refused("the prior engine is inside the new set")
    info = look(path, "the prior engine")
    if not stat.S_ISREG(info.st_mode) or info.st_uid not in (os.geteuid(), 0) \
            or info.st_mode & 0o022:
        raise Refused("the prior engine is not a regular file only you or root can change")
    if digest(path) != args.prior_sha256:
        raise Refused("the prior engine is not the file recorded")
    found = shutil.which("hyalos")
    if not found or os.path.realpath(found) != str(path):
        raise Refused("hyalos on PATH is not the prior engine: this gate comes before the switch")
    return path


def backup(args, old, new, config, data):
    """The backup, restored where no live log is and verified against the externally kept head by
    the engine that wrote it, which must be able to go back to it, and by the new one."""
    head_form(args.head)
    kept_apart(args.backup, "the backup", config, data)
    if not stat.S_ISREG(look(args.backup, "the backup").st_mode):
        raise Refused("the backup is not a regular file")
    public = ["--public-key-file", config / "engine.pub"]
    with tempfile.TemporaryDirectory(prefix="hyalos-readiness-") as private:
        copy = Path(private) / "events.db"
        code, _ = call([new, "log", "restore", os.path.abspath(args.backup), "--db", copy, *public,
                        "--expect-head", args.head], config, private)
        if code != 0:
            raise Refused("the backup does not restore at the recorded head")
        for name, engine in (("prior", old), ("new", new)):
            code, _ = call([engine, "log", "verify", "--db", copy, *public,
                            "--expect-head", args.head], config, private)
            if code != 0:
                raise Refused(f"the {name} engine does not verify the restored copy")


def upgrade(args):
    config, data = directories()
    out = Path(os.path.realpath(args.set))
    ledger = config / "hyalos-ledger"
    new = out / "engine/hyalos"
    report = Report()
    run = report.run
    run("set", OPERATOR, lambda: check_set(args))
    old = run("prior install", OPERATOR, lambda: prior(args, out))
    run("no run in progress", OPERATOR, lambda: quiet(args, config, data))
    run("log head", OPERATOR, lambda: log_head(old, args.head, config, data), ["prior install"])
    run("backup", OPERATOR, lambda: backup(args, old, new, config, data),
        ["set", "prior install"])
    run("way back", OPERATOR, lambda: way_back(args, data))
    run("coding", OPERATOR, lambda: confirmed(
        args, "coding", "you have not said a coding job ran with the install you have"))
    run("keys backup", OPERATOR, lambda: confirmed(
        args, "keys-backup", "you have not said the keys are backed up apart from the log"))
    if args.coding_only:
        run("no ledger", OPERATOR, lambda: no_ledger(ledger, data))
        return report.end("the switch may go ahead: coding only, no hyalOS ledger")
    run("ledger key", OPERATOR, lambda: ledger_key(
        [out / "install/task-kernel", "ledger-public", ledger],
        args.ledger_public, ledger, config, data), ["set"])
    kept = run("link inventory", OPERATOR, lambda: (
        kept_apart(args.links, "the link inventory", config, data),
        read_links_inventory(args.links, args.links_sha256))[1])
    count = run("links", OPERATOR, lambda: same_links(ledger / "ledger", kept), ["link inventory"])
    if count == 0:
        run("unused ledger", OPERATOR, lambda: refuse_used(data))
    elif count:
        run("prior verification", CUSTOMER, lambda: confirmed(
            args, "prior-verification",
            "the customer has not said the latest record verifies against these links"))
    return report.end(f"the switch may go ahead: the ledger continues at {count} links")


def quiet(args, config, data):
    """No run is in progress or waiting. A run a client started or resumed holds a lock for as long
    as its runner lives (core/hyalos/src/runs.rs), and a hyalOS run the ledger directory's
    (run_cmd/os.rs). Each is tried shared and let go at once, so nothing is changed, and one that
    cannot be tried counts as held. A run started in a terminal holds none, so the log is asked too:
    a task it does not show as completed or cancelled may be running, or be resumed."""
    try:
        locks = [data / "runs" / n for n in sorted(os.listdir(data / "runs"))
                 if n.endswith((".lock", ".held"))]
    except FileNotFoundError:
        locks = []
    if os.path.lexists(config / "hyalos-ledger"):
        locks.append(config / "hyalos-ledger")
    for path in locks:
        try:
            held = os.open(path, os.O_RDONLY | os.O_CLOEXEC)
        except FileNotFoundError:
            continue
        try:
            fcntl.flock(held, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except OSError:
            raise Refused("a run is in progress or waiting: let it end, or cancel it, first") from None
        finally:
            os.close(held)
    made, closed, states = ask_log(
        data, "SELECT seq FROM events WHERE kind = 'task.created'",
        "SELECT payload FROM events WHERE kind IN ('task.completed', 'task.cancelled')",
        "SELECT state FROM anchors ORDER BY seq DESC LIMIT 1")
    tasks = {seq for (seq,) in made}
    for (state,) in states:
        tasks |= {t["id"] for t in json.loads(state)["tasks"]
                  if t["completed_at"] is None and t["cancelled"] is None}
    tasks -= {json.loads(payload)["task"] for (payload,) in closed}
    if tasks:
        numbers = ", ".join(str(int(task)) for task in sorted(tasks))
        confirmed(args, "idle", f"tasks open in the log: {numbers}. Let each end, or cancel it. If "
                  "one cannot end, be sure that nothing runs it and no client is open")


def way_back(args, data):
    """An engine opens a log only if it can read every event in it, and `log verify` does not show
    that: it decodes decisions alone. So the prior engine must write the version the new one does,
    seen in the last event, which the coding job just run with it wrote."""
    (last,) = ask_log(data, "SELECT schema_version FROM events ORDER BY seq DESC LIMIT 1")
    if last and last[0][0] > EVENTS:
        raise Refused(f"the log's last event is newer than version {EVENTS}, so the new engine "
                      "cannot open the log")
    if not last or last[0][0] < EVENTS:
        confirmed(args, "one-way", f"the log's last event is older than version {EVENTS}, so after "
                  "the new engine's first event the prior one cannot open the log. Upgrade to the "
                  "v0.1.10 release first, or accept that there is no way back")


def no_ledger(ledger, data):
    if os.path.lexists(ledger):
        raise Refused("this install has a hyalOS ledger: check it, not --coding-only")
    refuse_used(data)


# --- the command line -----------------------------------------------------------------------------


def parser():
    top = argparse.ArgumentParser(prog="readiness.py", allow_abbrev=False)
    commands = top.add_subparsers(dest="command", required=True)

    def command(name, confirmations):
        sub = commands.add_parser(name, allow_abbrev=False)
        for option in ("--set", "--inventory", "--sha256", "--commit", "--head"):
            sub.add_argument(option, required=True)
        sub.add_argument("--confirmed", action="append", default=[], choices=confirmations)
        return sub

    ready = command("check", ["webhook", "canary", "clients"])
    for option in ("--pins", "--enrolled", "--ledger-public", "--policy"):
        ready.add_argument(option, required=True, type=Path)
    ready.add_argument("--task", default="advisories")

    switch = command("upgrade", ["coding", "idle", "keys-backup", "one-way",
                                 "prior-verification"])
    switch.add_argument("--prior", required=True)
    switch.add_argument("--prior-sha256", required=True)
    switch.add_argument("--backup", required=True, type=Path)
    switch.add_argument("--coding-only", action="store_true")
    switch.add_argument("--ledger-public", type=Path)
    switch.add_argument("--links", type=Path)
    switch.add_argument("--links-sha256")

    chain = commands.add_parser("chain", allow_abbrev=False)
    verbs = chain.add_subparsers(dest="verb", required=True)
    make = verbs.add_parser("record", allow_abbrev=False)
    make.add_argument("dir", type=Path)
    make.add_argument("--unused", action="store_true")
    make.add_argument("--data", type=Path)
    make.add_argument("--after", type=Path)
    make.add_argument("--after-sha256")
    compare = verbs.add_parser("compare", allow_abbrev=False)
    compare.add_argument("dir", type=Path)
    compare.add_argument("--links", required=True, type=Path)
    compare.add_argument("--links-sha256", required=True)
    return top


def main(argv):
    top = parser()
    args = top.parse_args(argv)
    if args.command == "check":
        return check(args)
    if args.command == "upgrade":
        ledger = [args.ledger_public, args.links, args.links_sha256]
        if args.coding_only and any(ledger) or not args.coding_only and not all(ledger):
            top.error("upgrade takes --coding-only, or --ledger-public, --links and --links-sha256")
        return upgrade(args)
    if args.verb == "record" and (bool(args.after) != bool(args.after_sha256)
                                  or args.after and args.unused):
        top.error("chain record takes --unused, or --after with --after-sha256")
    try:
        if args.verb == "record":
            record(args)
        else:
            count = same_links(args.dir, read_links_inventory(args.links, args.links_sha256))
            print(f"the same {count} links")
    except Refused as refused:
        print(f"refused: links: {refused} (owner: {OPERATOR})", file=sys.stderr)
        return 1
    except (OSError, ValueError, KeyError, TypeError):
        print(f"refused: links: they cannot be read (owner: {OPERATOR})", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
