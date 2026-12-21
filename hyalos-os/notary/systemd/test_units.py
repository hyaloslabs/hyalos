"""Tests the customer's notary and canary units as render.py renders them (ADR-0162).

    python3 -I hyalos-os/notary/systemd/test_units.py

The rendered units must name absolute paths only, start the notary with --existing and without
--stop-on-stdin-close, run `canary check` and nothing else, restart the notary on failure until a
start limit, and schedule the check every 12 hours. No unit may authorise, reset, read tickets or
take a setting from the environment. render.py must refuse anything else and write nothing.

When systemd-analyze is installed, the rendered units are also given to `systemd-analyze verify`.
Under CI (CI is set) it is required, so a missing tool fails rather than skips. Standard library
only; it starts no service and needs no root.
"""

import os
import pwd
import shlex
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True

HERE = os.path.dirname(os.path.abspath(__file__))
RENDER = os.path.join(HERE, "render.py")
KEY = "3059301306072a8648ce3d020106082a8648ce3d03010703420004" + "ab" * 64
GOOD = {
    "notary": "/opt/hyalos-preview/customer/notary",
    "canary": "/opt/hyalos-preview/customer/canary",
    "dir": "/var/lib/hyalos-notary",
    "credential": "/etc/hyalos-canary/credential",
    "listen": "0.0.0.0:7047",
    "operator-transport-public": KEY,
    "user": "hyalos-customer",
}
UNITS = ("hyalos-notary.service", "hyalos-canary.service", "hyalos-canary.timer")
# Commands and options that are the customer's decisions, or a start that may make keys.
NEVER = {"reset", "authorize", "tickets", "--again", "--stop-on-stdin-close", "public", "report"}

# Every setting each rendered unit may hold, by section, once each. A new trigger, dependency,
# failure action or environment is a change to this list, so it is seen in review (the review of
# #660 found `OnUnitActiveSec=5min`, `OnFailure=` and `StartLimitAction=reboot` passing).
SANDBOX = [
    "UMask", "NoNewPrivileges", "PrivateTmp", "ProtectSystem", "ProtectHome", "ReadWritePaths",
    "ProtectKernelTunables", "ProtectKernelModules", "ProtectControlGroups", "RestrictSUIDSGID",
    "LockPersonality",
]
# The sandbox's values, the same in both services (the review of #660 found `ProtectSystem=false`
# passing). ReadWritePaths is checked against the notary's directory below.
SANDBOX_VALUES = {
    "UMask": "0077",
    "NoNewPrivileges": "yes",
    "PrivateTmp": "yes",
    "ProtectSystem": "strict",
    "ProtectHome": "read-only",
    "ProtectKernelTunables": "yes",
    "ProtectKernelModules": "yes",
    "ProtectControlGroups": "yes",
    "RestrictSUIDSGID": "yes",
    "LockPersonality": "yes",
}
SETTINGS = {
    "hyalos-notary.service": {
        "Unit": ["Description", "Documentation", "Wants", "After", "StartLimitIntervalSec",
                 "StartLimitBurst"],
        "Service": ["Type", "User", "Group", "ExecStart", "Restart", "RestartSec", *SANDBOX,
                    "InaccessiblePaths"],
        "Install": ["WantedBy"],
    },
    "hyalos-canary.service": {
        "Unit": ["Description", "Documentation", "Wants", "After"],
        "Service": ["Type", "User", "Group", "ExecStart", *SANDBOX],
    },
    "hyalos-canary.timer": {
        "Unit": ["Description", "Documentation"],
        "Timer": ["OnCalendar", "Persistent", "AccuracySec", "Unit"],
        "Install": ["WantedBy"],
    },
}

failures = []


def check(condition, what):
    if not condition:
        failures.append(what)


def render(scratch, overrides=None, drop=()):
    given = dict(GOOD, **(overrides or {}))
    out = given.pop("out", os.path.join(scratch, "units"))
    argv = [sys.executable, "-I", RENDER]
    for name, value in given.items():
        if name not in drop:
            argv += [f"--{name}", value]
    if "out" not in drop:
        argv += ["--out", out]
    done = subprocess.run(argv, capture_output=True, text=True)
    return done, out


def parse(path):
    """A unit as {section: [(key, value), ...]}, refusing what this test cannot read plainly."""
    sections, current = {}, None
    with open(path, encoding="utf-8") as file:
        for number, line in enumerate(file.read().splitlines(), 1):
            text = line.strip()
            if not text or text[0] in "#;":
                continue
            check(not text.endswith("\\"), f"{path}:{number} continues a line")
            if text.startswith("[") and text.endswith("]"):
                current = sections.setdefault(text[1:-1], [])
                continue
            key, equals, value = text.partition("=")
            check(bool(equals) and current is not None, f"{path}:{number} is not a setting")
            if current is not None:
                current.append((key.strip(), value.strip()))
    return sections


def values(unit, section, key):
    return [value for name, value in unit.get(section, []) if name == key]


def one(unit, section, key, label):
    found = values(unit, section, key)
    check(len(found) == 1, f"{label}: [{section}] {key} is set {len(found)} times, not once")
    return found[0] if found else None


def test_rendered_units():
    with tempfile.TemporaryDirectory() as scratch:
        done, out = render(scratch)
        check(done.returncode == 0, f"render refused good values: {done.stderr.strip()}")
        if done.returncode != 0:
            return
        check(sorted(os.listdir(out)) == sorted(UNITS), "render wrote other files")
        units = {}
        for name in UNITS:
            path = os.path.join(out, name)
            with open(path, encoding="utf-8") as file:
                check("@" not in file.read(), f"{name} keeps a placeholder")
            check(os.stat(path).st_mode & 0o777 == 0o644, f"{name} is not mode 0644")
            units[name] = parse(path)
        notary, canary, timer = (units[name] for name in UNITS)

        for name, unit in units.items():
            check(
                sorted(unit) == sorted(SETTINGS[name]),
                f"{name} has the sections {sorted(unit)}",
            )
            for section, keys in SETTINGS[name].items():
                found = [key for key, _ in unit.get(section, [])]
                check(
                    sorted(found) == sorted(keys),
                    f"{name} [{section}] holds {sorted(set(found) ^ set(keys))} unexpectedly"
                    f" or not at all, or a setting twice",
                )
        for name in ("hyalos-notary.service", "hyalos-canary.service"):
            for key in ("Wants", "After"):
                check(
                    values(units[name], "Unit", key) == ["network-online.target"],
                    f"{name}: {key} names another unit",
                )

        for name in ("hyalos-notary.service", "hyalos-canary.service"):
            unit = units[name]
            execs = [key for key, _ in unit.get("Service", []) if key.startswith("Exec")]
            check(execs == ["ExecStart"], f"{name} runs {execs}, not one ExecStart")
            for key, _ in unit.get("Service", []):
                check(
                    key not in ("Environment", "EnvironmentFile", "PassEnvironment"),
                    f"{name} takes a setting from the environment ({key})",
                )
            check(one(unit, "Service", "User", name) == GOOD["user"], f"{name}: User")
            check(one(unit, "Service", "Group", name) == GOOD["user"], f"{name}: Group")
            for key, value in SANDBOX_VALUES.items():
                check(one(unit, "Service", key, name) == value, f"{name}: {key} is not {value}")
            check(
                one(unit, "Service", "ReadWritePaths", name) == GOOD["dir"],
                f"{name} may write somewhere other than the notary's directory",
            )
            command = shlex.split(one(unit, "Service", "ExecStart", name) or "")
            for word in command:
                check(word not in NEVER, f"{name} runs {word}")
                if "/" in word:
                    check(os.path.isabs(word), f"{name} names a relative path {word}")

        start = shlex.split(one(notary, "Service", "ExecStart", "notary") or "")
        check(start[:1] == [GOOD["notary"]], "the notary is not started by its absolute path")
        check(start.count("--existing") == 1, "the notary is started without --existing")
        words = [word for word in start[1:] if word != "--existing"]
        pairs = dict(zip(words[0::2], words[1::2]))
        check(len(words) == 2 * len(pairs), "the notary's options are not in pairs")
        check(
            pairs
            == {
                "--listen": GOOD["listen"],
                "--dir": GOOD["dir"],
                "--operator-transport-public": KEY,
            },
            f"the notary's options are {sorted(pairs)}",
        )
        check(one(notary, "Service", "Restart", "notary") == "on-failure", "notary: Restart")
        check(one(notary, "Service", "Type", "notary") == "exec", "notary: Type")
        check(
            one(notary, "Service", "InaccessiblePaths", "notary") == "-" + GOOD["credential"],
            "the notary can read the canary's credential",
        )
        burst = one(notary, "Unit", "StartLimitBurst", "notary")
        interval = one(notary, "Unit", "StartLimitIntervalSec", "notary")
        pause = one(notary, "Service", "RestartSec", "notary")
        numbers = [value or "" for value in (burst, interval, pause)]
        check(all(value.isdigit() for value in numbers), "the start limit is not in seconds")
        if all(value.isdigit() for value in numbers):
            # A burst or an interval of 0 turns systemd's start limit off.
            check(
                int(numbers[0]) >= 1 and int(numbers[1]) >= 1,
                "the notary's start limit is turned off",
            )
            check(
                int(numbers[0]) * int(numbers[2]) < int(numbers[1]),
                "the notary's restarts never reach the start limit",
            )
        for section, settings in notary.items():
            for key, _ in settings:
                check(
                    not key.startswith("StartLimit") or section == "Unit",
                    f"the notary sets {key} in [{section}], which overrides [Unit]",
                )
        check(
            values(notary, "Install", "WantedBy") == ["multi-user.target"],
            "the notary is not started at boot",
        )

        command = shlex.split(one(canary, "Service", "ExecStart", "canary") or "")
        check(
            command
            == [GOOD["canary"], "check", "--dir", GOOD["dir"], "--credential", GOOD["credential"]],
            f"the canary runs {command}",
        )
        check(one(canary, "Service", "Type", "canary") == "oneshot", "the canary is not one run")
        check(
            values(canary, "Service", "Restart") in ([], ["no"]),
            "a failed check is retried",
        )
        check("Install" not in canary, "the canary service starts other than by its timer")

        check(
            one(timer, "Timer", "OnCalendar", "timer") == "*-*-* 00/12:00:00",
            "the check is not every 12 hours",
        )
        check(one(timer, "Timer", "Persistent", "timer") == "true", "a missed check is skipped")
        check(one(timer, "Timer", "AccuracySec", "timer") == "1min", "a check may slip")
        check(
            one(timer, "Timer", "Unit", "timer") == "hyalos-canary.service",
            "the timer starts another unit",
        )
        check(values(timer, "Install", "WantedBy") == ["timers.target"], "the timer: WantedBy")


def test_refusals():
    cases = [
        ("a relative notary", {"notary": "customer/notary"}),
        ("a space", {"notary": "/opt/my notary"}),
        ("a newline", {"canary": "/opt/a\nb"}),
        ("a specifier", {"dir": "/var/lib/%h"}),
        ("a variable", {"dir": "/var/lib/$HOME"}),
        ("a quote", {"dir": "/var/lib/'x'"}),
        ("a dot-dot", {"credential": "/var/lib/../etc/credential"}),
        ("a dot", {"credential": "/etc/./credential"}),
        ("a double slash", {"credential": "/etc//credential"}),
        ("a trailing slash", {"dir": "/var/lib/hyalos-notary/"}),
        ("the root", {"dir": "/"}),
        ("a credential in the directory", {"credential": "/var/lib/hyalos-notary/credential"}),
        ("the credential as the directory", {"credential": "/var/lib/hyalos-notary"}),
        ("a notary in the directory", {"notary": "/var/lib/hyalos-notary/notary"}),
        ("a relative output", {"out": "units"}),
        ("root", {"user": "root"}),
        ("a root group", {"group": "root"}),
        ("an unusual account", {"user": "Customer One"}),
        ("no host", {"listen": "7047"}),
        ("port 0", {"listen": "0.0.0.0:0"}),
        ("port 70000", {"listen": "0.0.0.0:70000"}),
        ("a listen with a space", {"listen": "0.0.0.0 :7047"}),
        ("uppercase hex", {"operator-transport-public": KEY.upper()}),
        ("odd hex", {"operator-transport-public": KEY[:-1]}),
        ("short hex", {"operator-transport-public": "ab" * 15}),
        ("not hex", {"operator-transport-public": "zz" * 40}),
    ]
    for label, overrides in cases:
        with tempfile.TemporaryDirectory() as scratch:
            done, out = render(scratch, overrides)
            check(done.returncode == 1, f"render accepted {label} (exit {done.returncode})")
            check(done.stderr.startswith("refused: "), f"{label}: {done.stderr.strip()}")
            check(done.stdout == "", f"{label}: render printed {done.stdout.strip()}")
            check(not os.path.lexists(out), f"{label}: render wrote {out}")
            check(os.listdir(scratch) == [], f"{label}: render left {os.listdir(scratch)}")
            for value in overrides.values():
                if len(value) > 6 and value not in RENDER:
                    check(value not in done.stderr, f"{label}: the refusal echoes the value")

    for label, drop in (("no credential", ("credential",)), ("no output", ("out",))):
        with tempfile.TemporaryDirectory() as scratch:
            done, _ = render(scratch, drop=drop)
            check(done.returncode == 1, f"render accepted {label}")
            check(os.listdir(scratch) == [], f"{label}: render wrote something")

    with tempfile.TemporaryDirectory() as scratch:
        out = os.path.join(scratch, "units")
        os.mkdir(out)
        done, _ = render(scratch, {"out": out})
        check(done.returncode == 1, "render wrote into a directory that exists")
        check(os.listdir(out) == [], "render wrote into a directory that exists")

    with tempfile.TemporaryDirectory() as scratch:
        argv = [sys.executable, "-I", RENDER]
        for name, value in GOOD.items():
            argv += [f"--{name}", value]
        argv += ["--user", "other", "--out", os.path.join(scratch, "units")]
        done = subprocess.run(argv, capture_output=True, text=True)
        check(done.returncode == 1, "render accepted an option given twice")
        check(os.listdir(scratch) == [], "an option given twice: render wrote something")


def test_systemd_analyze():
    tool = shutil.which("systemd-analyze")
    if tool is None:
        check(not os.environ.get("CI"), "systemd-analyze is required under CI")
        print("test-units: systemd-analyze verify skipped: systemd-analyze is not installed")
        return
    user = pwd.getpwuid(os.getuid()).pw_name
    if user == "root":
        check(not os.environ.get("CI"), "under CI the test must not run as root")
        print("test-units: systemd-analyze verify skipped: render.py refuses root")
        return
    with tempfile.TemporaryDirectory() as scratch:
        programs = {}
        for name in ("notary", "canary"):
            path = os.path.join(scratch, name)
            with open(path, "w", encoding="utf-8") as file:
                file.write("#!/bin/sh\nexit 0\n")
            os.chmod(path, 0o755)
            programs[name] = path
        state = os.path.join(scratch, "state")
        os.mkdir(state, 0o700)
        done, out = render(
            scratch,
            {**programs, "dir": state, "credential": os.path.join(scratch, "credential"),
             "user": user},
        )
        check(done.returncode == 0, f"render refused the verify fixture: {done.stderr.strip()}")
        if done.returncode != 0:
            return
        verified = subprocess.run(
            [tool, "verify", "--man=no", *(os.path.join(out, name) for name in UNITS)],
            capture_output=True,
            text=True,
        )
        check(
            verified.returncode == 0,
            f"systemd-analyze verify: {(verified.stderr or verified.stdout).strip()}",
        )
        print("test-units: systemd-analyze verify ran")


def main():
    test_rendered_units()
    test_refusals()
    test_systemd_analyze()
    if failures:
        for failure in failures:
            print(f"FAIL {failure}")
        print(f"test-units: {len(failures)} failure(s)")
        return 1
    print("test-units: every case passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
