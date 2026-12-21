#!/usr/bin/env python3
"""Tests preview/build.py against stubbed `cargo` and `rustc` on PATH: nothing is compiled and
nothing reaches the network. Each case runs a copy of build.py at the top of a throwaway git
repository holding the committed files the set pins, and names the docs/plans/hyalos-preview
criterion or example it proves (S-02.1 and its rows). CI's lint job runs it as

    python3 -I preview/test_build.py

The real builds, and what the release builds refuse, are CI's hyalos-os job's `release_switches`,
`release` and `no_stand_in*` tests. Exits 0 only if every assertion holds.
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REAL = HERE.parent
PINNED = [
    ".cargo/config.toml",
    "hyalos-os/kernel-image/.cargo/config.toml",
    "rust-toolchain.toml",
    "spikes/438/guests/micropython.wasm",
    "hyalos-os/tasks/advisories/contract",
    "hyalos-os/tasks/advisories/sdk.py",
    "hyalos-os/tasks/advisories/script.py",
    "hyalos-os/tasks/advisories/packages",
]
SET = [
    "engine/hyalos", "install/task-kernel", "install/attest", "install/hyalos-kernel",
    "install/hyalos-source-osv", "install/hyalos-task-start", "install/hyalos-effect-discord",
    "install/hyalos-effect-github", "customer/notary", "customer/canary", "customer/hyalos-verify",
    "guest/micropython.wasm", "tasks/advisories/contract", "tasks/advisories/sdk.py",
    "tasks/advisories/script.py", "tasks/advisories/packages",
]

# The stub `cargo`: logs each call, and for `build` writes a small program at every path the real
# build would, under --target-dir. Files in its directory change what it does: `omit` names an
# output to leave out, `unknown` makes the verifier name no commit, `scribble` writes into the
# checkout, `fail` exits 101.
CARGO = r'''#!{python}
import json, os, sys
from pathlib import Path
stub = Path({stub!r})
args = sys.argv[1:]
with open(stub / "log", "a") as log:
    log.write(json.dumps({{"argv": args, "cwd": os.getcwd(), "env": dict(os.environ)}}) + "\n")
if args == ["-V"]:
    print("cargo 1.99.1 (stub)")
    sys.exit(0)
if (stub / "fail").exists():
    sys.exit(101)
target = Path(args[args.index("--target-dir") + 1])
if os.getcwd().endswith("hyalos-os/kernel-image"):
    outputs = ["x86_64-unknown-none/release/hyalos-kernel"]
elif "--manifest-path" in args:
    outputs = ["release/" + n for n in ["task-kernel", "attest", "hyalos-source-osv",
               "hyalos-task-start", "hyalos-effect-discord", "hyalos-effect-github", "notary",
               "canary", "hyalos-verify"]]
else:
    outputs = ["release/hyalos"]
omit = (stub / "omit").read_text().strip() if (stub / "omit").exists() else None
commit = os.environ.get("HYALOS_BUILD_COMMIT", "")
if (stub / "unknown").exists():
    commit = "unknown"
for out in outputs:
    if out.endswith("/" + str(omit)):
        continue
    path = target / out
    path.parent.mkdir(parents=True, exist_ok=True)
    name = path.name
    if name == "hyalos-verify":
        body = "#!/bin/sh\necho 'hyalos-verify 0.1.0'\necho 'commit " + commit + "'\n"
    else:
        body = "#!/bin/sh\n# stub " + name + " " + commit + "\n"
    path.write_text(body)
    path.chmod(0o755)
if (stub / "scribble").exists():
    Path("scribbled").write_text("a build wrote here\n")
'''

RUSTC = r'''#!{python}
import sys
from pathlib import Path
release = Path({stub!r}, "release")
release = release.read_text().strip() if release.exists() else "1.99.1"
print("rustc " + release + " (stub)\nbinary: rustc\nrelease: " + release +
      "\nhost: x86_64-unknown-linux-gnu")
'''

failures = 0


def expect(case, condition, what):
    global failures
    if not condition:
        failures += 1
        print(f"FAIL {case}: {what}")


def git(repo, *args):
    return subprocess.run(
        ["git", "-C", str(repo), "-c", "user.name=test", "-c", "user.email=test@example.invalid",
         "-c", "commit.gpgsign=false", *args],
        check=True, capture_output=True, text=True).stdout


class World:
    """A throwaway checkout with build.py at its top, stub tools, and a home of its own."""

    def __init__(self, base):
        self.base = Path(base)
        self.repo = self.base / "src" / "hyalos"
        self.stub = self.base / "stub"
        self.home = self.base / "home"
        for d in (self.repo / "preview", self.stub, self.home / "cargo"):
            d.mkdir(parents=True)
        shutil.copyfile(HERE / "build.py", self.repo / "preview/build.py")
        for path in PINNED:
            (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REAL / path, self.repo / path)
        (self.repo / ".gitignore").write_text("/ignored/\n")
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "fixture")
        self.head = git(self.repo, "rev-parse", "HEAD").strip()
        for name, text in (("cargo", CARGO), ("rustc", RUSTC)):
            tool = self.stub / name
            tool.write_text(text.format(python=sys.executable, stub=str(self.stub)))
            tool.chmod(0o755)

    def env(self, **extra):
        env = {"PATH": f"{self.stub}:{os.environ.get('PATH', '/usr/bin:/bin')}",
               "HOME": str(self.home), "CARGO_HOME": str(self.home / "cargo")}
        env.update(extra)
        return {name: value for name, value in env.items() if value is not None}

    def run(self, *args, env=None):
        return subprocess.run([sys.executable, "-I", str(self.repo / "preview/build.py"), *args],
                              env=env or self.env(), capture_output=True, text=True)

    def calls(self):
        log = self.stub / "log"
        if not log.exists():
            return []
        return [json.loads(line) for line in log.read_text().splitlines()]

    def builds(self):
        return [c for c in self.calls() if c["argv"][:1] == ["build"]]


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def snapshot(root):
    found = []
    for path in sorted(Path(root).rglob("*")):
        info = path.lstat()
        found.append((str(path.relative_to(root)), info.st_mode,
                      digest(path) if path.is_file() and not path.is_symlink() else None))
    return found


def refused_before_build(case, world, result, words):
    expect(case, result.returncode == 1, f"exit {result.returncode}, want 1")
    expect(case, all(w in result.stderr for w in words), f"stderr {result.stderr!r} lacks {words}")
    expect(case, world.builds() == [], "a build ran")


def s02_1_e1_stage_copy_and_check(base):
    case = "s02_1_e1_stage_copy_and_check"
    world = World(base)
    work = world.base / "work"
    result = world.run("stage", str(work))
    expect(case, result.returncode == 0, f"stage exit {result.returncode}: {result.stderr}")
    if result.returncode != 0:
        return
    inventory = work / "inventory.json"
    data = json.loads(inventory.read_text())
    expect(case, f"inventory sha256 {digest(inventory)}" in result.stdout, "digest not printed")
    expect(case, data["commit"] == world.head, "inventory names another commit")
    expect(case, data["verifier"].splitlines()[1] == "commit " + world.head, "verifier version")
    expect(case, data["toolchain"]["channel"] == "1.99.1", "toolchain not recorded")
    expect(case, sorted(data["cargo_config"]) == sorted(PINNED[:2]), "cargo configs not recorded")
    expect(case, sorted(str(p.relative_to(work / "set")) for p in (work / "set").rglob("*")
                        if p.is_file()) == sorted(SET), "the set is not the fixed list")
    expect(case, not (work / "set/inventory.json").exists(), "the inventory is inside the set")
    for entry in data["files"]:
        mode = (work / "set" / entry["path"]).stat().st_mode & 0o777
        expect(case, f"{mode:04o}" == entry["mode"], f"mode of {entry['path']}")
    for pinned, staged in (("spikes/438/guests/micropython.wasm", "guest/micropython.wasm"),
                           ("hyalos-os/tasks/advisories/contract", "tasks/advisories/contract")):
        expect(case, digest(REAL / pinned) == digest(work / "set" / staged), f"{staged} pinned")

    builds = world.builds()
    expect(case, len(builds) == 3, f"{len(builds)} builds, want 3")
    targets = set()
    for call in builds:
        argv = call["argv"]
        expect(case, "--release" in argv and "--locked" in argv, f"not locked release: {argv}")
        expect(case, not any(a.startswith(("--features", "-F", "--all-features", "--config",
                                           "--profile")) for a in argv), f"an option: {argv}")
        # LC_CTYPE is the stub's own: Python sets it when it starts in the C locale (PEP 538).
        seen = sorted(set(call["env"]) - {"LC_CTYPE"})
        expect(case, seen == ["CARGO_HOME", "HOME", "HYALOS_BUILD_COMMIT", "PATH"],
               f"build environment {seen}")
        expect(case, call["env"]["HYALOS_BUILD_COMMIT"] == world.head, "HYALOS_BUILD_COMMIT")
        target = Path(argv[argv.index("--target-dir") + 1])
        expect(case, work / "target" in target.parents, f"target {target} outside the work dir")
        targets.add(target)
    expect(case, len(targets) == 3, "the builds share a target directory")
    expect(case, any(c["cwd"].endswith("hyalos-os/kernel-image") for c in builds),
           "the kernel is not built in its own directory")

    # The builder keeps the inventory apart; the set is copied; the copy is checked against it.
    kept = world.base / "kept-inventory.json"
    shutil.copyfile(inventory, kept)
    copy = world.base / "copied-set"
    shutil.copytree(work / "set", copy)
    again = world.run("check", str(copy), "--inventory", str(kept), "--sha256", digest(kept),
                      "--commit", world.head)
    expect(case, again.returncode == 0, f"check of the copy: {again.returncode} {again.stderr}")
    expect(case, f"checked 16 files at {world.head}" in again.stdout, "check summary")
    return world, work, kept


def stage_refusals(base):
    """S-02.1.e1: what stage refuses before it builds anything."""
    cases = [
        ("s02_1_e1_injected_test_flag", {"RUSTFLAGS": '--cfg feature="test-switches"'},
         ["inherited override", "RUSTFLAGS"]),
        ("s02_1_e1_encoded_flags", {"CARGO_ENCODED_RUSTFLAGS": "--cfg\x1ffeature=\"test-trust\""},
         ["inherited override", "CARGO_ENCODED_RUSTFLAGS"]),
        ("s02_1_e1_wrapper", {"RUSTC_WRAPPER": "/usr/bin/env"}, ["RUSTC_WRAPPER"]),
        ("s02_1_e1_workspace_wrapper", {"RUSTC_WORKSPACE_WRAPPER": "x"},
         ["RUSTC_WORKSPACE_WRAPPER"]),
        ("s02_1_e1_cargo_build_override", {"CARGO_BUILD_RUSTFLAGS": "-Cdebuginfo=2"},
         ["CARGO_BUILD_RUSTFLAGS"]),
        ("s02_1_e1_profile_override", {"CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS": "true"},
         ["CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS"]),
        ("s02_1_e1_target_dir_override", {"CARGO_TARGET_DIR": "/tmp/shared"}, ["CARGO_TARGET_DIR"]),
        ("s02_1_e1_toolchain_override", {"RUSTUP_TOOLCHAIN": "nightly"}, ["RUSTUP_TOOLCHAIN"]),
        ("s02_1_e1_c_flags", {"CFLAGS": "-O0"}, ["CFLAGS"]),
        ("s02_1_e1_commit_override", {"HYALOS_BUILD_COMMIT": "0" * 40}, ["HYALOS_BUILD_COMMIT"]),
        ("s02_1_e1_relative_cargo_home", {"CARGO_HOME": "rel"},
         ["CARGO_HOME is not an absolute path"]),
        ("s02_1_e1_relative_rustup_home", {"RUSTUP_HOME": "rel"},
         ["RUSTUP_HOME is not an absolute path"]),
        ("s02_1_e1_no_home", {"HOME": None}, ["HOME is not an absolute path"]),
    ]
    for case, extra, words in cases:
        with tempfile.TemporaryDirectory() as tmp:
            world = World(tmp)
            refused_before_build(case, world, world.run("stage", f"{tmp}/work",
                                                        env=world.env(**extra)), words)
            expect(case, not Path(tmp, "work").exists(), "the work directory was made")

    def each(case, words, prepare, work=None):
        with tempfile.TemporaryDirectory() as tmp:
            world = World(tmp)
            prepare(world)
            target = work(world) if work else f"{tmp}/work"
            refused_before_build(case, world, world.run("stage", str(target)), words)

    each("s02_1_e1_untracked_file", ["checkout", "not clean", "stray"],
         lambda w: (w.repo / "stray").write_text("x"))
    each("s02_1_e1_changed_file", ["checkout", "not clean"],
         lambda w: (w.repo / "hyalos-os/tasks/advisories/contract").write_text("changed\n"))
    def assume_unchanged(w):
        git(w.repo, "update-index", "--assume-unchanged", "hyalos-os/tasks/advisories/contract")
        (w.repo / "hyalos-os/tasks/advisories/contract").write_text("changed\n")
    each("s02_1_e1_assume_unchanged", ["checkout", "contract is hidden from git status"],
         assume_unchanged)

    def skip_worktree(w):
        git(w.repo, "update-index", "--skip-worktree", "rust-toolchain.toml")
        (w.repo / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "nightly"\n')
    each("s02_1_e1_skip_worktree", ["checkout", "rust-toolchain.toml is hidden"], skip_worktree)
    each("s02_1_e1_sparse_checkout", ["checkout", "sparse checkout"],
         lambda w: git(w.repo, "config", "core.sparseCheckout", "true"))
    each("s02_1_e1_cargo_home_config", ["cargo configuration", "config.toml"],
         lambda w: (w.home / "cargo/config.toml").write_text("[build]\nrustflags = []\n"))
    each("s02_1_e1_ancestor_config", ["cargo configuration", "src/.cargo/config.toml"],
         lambda w: ((w.base / "src/.cargo").mkdir(), (w.base / "src/.cargo/config.toml")
                    .write_text("[build]\nrustflags = ['--cfg', 'feature=\"test-trust\"']\n")))

    def ignored_config(w):
        (w.repo / ".gitignore").write_text("/ignored/\n/hyalos-os/.cargo/\n")
        git(w.repo, "commit", "-q", "-am", "ignore")
        (w.repo / "hyalos-os/.cargo").mkdir()
        (w.repo / "hyalos-os/.cargo/config.toml").write_text("[build]\nrustflags = []\n")
    each("s02_1_e1_ignored_config", ["cargo configuration", "hyalos-os/.cargo/config.toml"],
         ignored_config)

    def committed_config(w):
        (w.repo / "hyalos-os/.cargo").mkdir()
        (w.repo / "hyalos-os/.cargo/config.toml").write_text("[build]\nrustflags = []\n")
        git(w.repo, "add", "hyalos-os/.cargo/config.toml")
        git(w.repo, "commit", "-q", "-m", "a config")
    each("s02_1_e1_committed_extra_config", ["cargo configuration",
                                             "hyalos-os/.cargo/config.toml"], committed_config)
    each("s02_1_e1_wrong_toolchain", ["toolchain", "1.99.1"],
         lambda w: (w.stub / "release").write_text("1.98.0\n"))
    each("s02_1_e1_work_exists", ["work directory", "already exists"],
         lambda w: (w.base / "work").mkdir())
    each("s02_1_e1_work_inside_checkout", ["work directory", "inside the checkout"],
         lambda w: None, work=lambda w: w.repo / "ignored/work")


def build_refusals(base):
    """S-02.1.e1: what stage refuses after its builds, before it writes an inventory."""
    for case, knob, words in [
        ("s02_1_e1_verifier_names_no_commit", "unknown", ["verifier version", "commit"]),
        ("s02_1_e1_build_wrote_into_checkout", "scribble", ["checkout", "not clean", "scribbled"]),
        ("s02_1_e1_build_failed", "fail", ["build", "engine exited 101"]),
    ]:
        with tempfile.TemporaryDirectory() as tmp:
            world = World(tmp)
            (world.stub / knob).write_text("x")
            result = world.run("stage", f"{tmp}/work")
            expect(case, result.returncode == 1, f"exit {result.returncode}, want 1")
            expect(case, all(w in result.stderr for w in words), f"stderr {result.stderr!r}")
            expect(case, not Path(tmp, "work/inventory.json").exists(), "an inventory was written")
    with tempfile.TemporaryDirectory() as tmp:
        case = "s02_1_e2_helper_not_built"
        world = World(tmp)
        (world.stub / "omit").write_text("hyalos-task-start")
        result = world.run("stage", f"{tmp}/work")
        expect(case, result.returncode == 1, f"exit {result.returncode}, want 1")
        expect(case, "missing build output: os/release/hyalos-task-start" in result.stderr,
               f"stderr {result.stderr!r}")
        expect(case, not Path(tmp, "work/inventory.json").exists(), "an inventory was written")


def check_refusals(world, work, kept):
    """S-02.1.e2: a changed copy is refused, by check and path, and nothing is written."""
    def altered(case, alter, words, inventory=None, sha=None, commit=None, lock=None):
        """`lock` takes read permission away after the snapshot and gives back what it returns,
        a function that restores it, so the snapshot can read everything."""
        copy = world.base / ("copy-" + case)
        shutil.copytree(work / "set", copy, symlinks=True)
        alter(copy)
        before = snapshot(copy)
        unlock = lock(copy) if lock else None
        inventory = inventory or kept
        result = world.run("check", str(copy), "--inventory", str(inventory),
                           "--sha256", sha or digest(inventory), "--commit", commit or world.head)
        if unlock:
            unlock()
        expect(case, result.returncode == 1, f"exit {result.returncode}, want 1")
        expect(case, all(w in result.stderr for w in words), f"stderr {result.stderr!r}")
        expect(case, "Traceback" not in result.stderr, "a traceback, not a refusal")
        expect(case, result.stdout == "", "a refusal printed to stdout")
        expect(case, snapshot(copy) == before, "check changed the set")

    altered("s02_1_e2_missing_helper", lambda c: (c / "install/hyalos-task-start").unlink(),
            ["refused: missing: install/hyalos-task-start"])
    altered("s02_1_e2_swapped_kernel",
            lambda c: (c / "install/hyalos-kernel").write_bytes(b"\x7fELF another kernel"),
            ["refused: sha256: install/hyalos-kernel"])

    def test_monitor(c):
        # A monitor built with test-switches and test-trust: other bytes at the same path and mode.
        (c / "install/task-kernel").write_text("#!/bin/sh\n# stub task-kernel test-switches\n")
    altered("s02_1_e2_test_monitor", test_monitor, ["refused: sha256: install/task-kernel"])
    altered("s02_1_e2_extra_file", lambda c: (c / "install/extra").write_text("x"),
            ["refused: extra: install/extra"])
    altered("s02_1_e2_loose_file", lambda c: (c / "install/attest").chmod(0o775),
            ["refused: mode: install/attest"])
    altered("s02_1_e2_loose_directory", lambda c: (c / "install").chmod(0o777),
            ["refused: unsafe: install"])

    def link(c):
        (c / "customer/canary").unlink()
        (c / "customer/canary").symlink_to(c / "customer/notary")
    altered("s02_1_e2_symlink", link, ["refused: not a regular file: customer/canary"])

    def mixed(c):
        shutil.copyfile(REAL / "hyalos-os/tasks/advisories/fetched.input",
                        c / "tasks/advisories/packages")
    altered("s02_1_e2_mixed_task_files", mixed, ["refused: sha256: tasks/advisories/packages"])

    altered("s02_1_e2_missing_directory",
            lambda c: shutil.rmtree(c / "tasks/advisories"),
            ["refused: missing: tasks/advisories", "refused: missing: tasks/advisories/contract"])

    # Read permission does not bind root, so these two run only as another user, as CI does.
    if os.geteuid() != 0:
        def hidden(c):
            # Extras and a loose directory, behind a top directory that cannot be listed.
            (c / "install/extra").write_text("x")
            (c / "extra").write_text("x")
            (c / "install").chmod(0o777)

        def unlistable(c):
            c.chmod(0o311)
            return lambda: c.chmod(0o755)

        def unreadable(c):
            (c / "install/attest").chmod(0o311)
            return lambda: (c / "install/attest").chmod(0o755)
        altered("s02_1_e2_unreadable_directory", hidden,
                ["refused: unreadable: .", "refused: unsafe: install"], lock=unlistable)
        altered("s02_1_e2_unreadable_file", lambda c: None,
                ["refused: unreadable: install/attest", "refused: mode: install/attest"],
                lock=unreadable)
    else:
        print("skip s02_1_e2_unreadable_directory and _file: running as root")

    altered("s02_1_e2_inventory_digest", lambda c: None, ["refused: inventory", "SHA-256"],
            sha="0" * 64)
    altered("s02_1_e2_other_revision", lambda c: None, ["refused: revision"], commit="1" * 40)

    def rewritten(case, change):
        data = json.loads(kept.read_text())
        change(data)
        forged = world.base / (case + ".json")
        forged.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
        return forged

    forged = rewritten("test_enabled", lambda d: d["builds"]["os"]["argv"].extend(
        ["--features", "task-kernel/test-trust,task-kernel/test-switches"]))
    altered("s02_1_e2_test_enabled_inventory", lambda c: None,
            ["refused: builds", "fixed release builds"], inventory=forged)
    forged = rewritten("short_list", lambda d: d["files"].pop())
    altered("s02_1_e2_incomplete_inventory", lambda c: None,
            ["refused: inventory", "fixed list"], inventory=forged)
    altered("s02_1_e2_not_a_commit", lambda c: None, ["refused: inventory", "--commit"],
            commit="main")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        staged = s02_1_e1_stage_copy_and_check(tmp)
        if staged:
            check_refusals(*staged)
        stage_refusals(tmp)
        build_refusals(tmp)
    if failures:
        print(f"test-build: {failures} assertion(s) failed")
        return 1
    print("test-build: every case passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
