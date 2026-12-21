#!/usr/bin/env python3
"""Stages the hyalOS preview's release set from a clean checkout, and checks a copy of it.

    python3 -I preview/build.py stage <work>
    python3 -I preview/build.py check <set> --inventory <file> --sha256 <hex> --commit <commit>

Slice 2 of docs/plans/hyalos-preview (S-02.1). The set is built locally because no hyalOS
program has a release: `release.yml` publishes the engine's binary and its sandbox image, and
`release-verifier.yml` the verifier (ADR-0111, ADR-0131).

`stage` refuses before any build unless the checkout is clean at a full commit, the platform is
x86-64 Linux, the toolchain is the one `rust-toolchain.toml` pins, no inherited variable or Cargo
configuration outside the checkout can change a build, and `<work>` is new and outside the
checkout. It then runs the fixed builds in BUILDS, in fresh target directories under `<work>`,
with no `--features` and an environment of its own making, and copies FILES into `<work>/set`:
the programs from those targets, the guest and the advisories task as committed at HEAD. It
writes `<work>/inventory.json` beside the set, never in it, prints the inventory's SHA-256, and
checks the set against it.

`check` compares a set with a retained inventory: the inventory's own digest, its commit, its
builds (a build with a feature or another option is refused), and then every path, type, mode,
owner and SHA-256 in the set. Anything missing, extra, changed or unsafe exits 1 and names the
check and the path. It reads only; it writes, moves and runs nothing.
"""

import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
from pathlib import Path

SCHEMA = "hyalos.preview-inventory/1"
ROOT = Path(__file__).resolve().parent.parent

# Each build's directory, relative to the checkout, and its arguments. `{work}` is the stage's
# work directory. Nothing else is ever passed: no `--features`, no `--config`, no profile.
BUILDS = {
    "engine": (".", ["cargo", "build", "--release", "--locked", "-p", "hyalos", "--bin", "hyalos",
                     "--target-dir", "{work}/target/engine"]),
    "os": (".", ["cargo", "build", "--release", "--locked",
                 "--manifest-path", "hyalos-os/Cargo.toml", "-p", "task-kernel", "-p", "attest",
                 "-p", "hyalos-connect", "-p", "hyalos-notary", "-p", "hyalos-verify", "--bins",
                 "--target-dir", "{work}/target/os"]),
    # The kernel image keeps its checked-in target and flags (hyalos-os/kernel-image/.cargo).
    "kernel": ("hyalos-os/kernel-image", ["cargo", "build", "--release", "--locked",
                                          "--target-dir", "{work}/target/kernel"]),
}

# The only Cargo configuration a build may read: the alias, and the kernel image's target and flags.
CONFIGS = (".cargo/config.toml", "hyalos-os/kernel-image/.cargo/config.toml")

# The set: its path, its mode, and where it comes from: a build's target directory, or a file as
# committed at HEAD.
FILES = [
    ("engine/hyalos", 0o755, "engine", "release/hyalos"),
    ("install/task-kernel", 0o755, "os", "release/task-kernel"),
    ("install/attest", 0o755, "os", "release/attest"),
    ("install/hyalos-kernel", 0o755, "kernel", "x86_64-unknown-none/release/hyalos-kernel"),
    ("install/hyalos-source-osv", 0o755, "os", "release/hyalos-source-osv"),
    ("install/hyalos-task-start", 0o755, "os", "release/hyalos-task-start"),
    ("install/hyalos-effect-discord", 0o755, "os", "release/hyalos-effect-discord"),
    ("install/hyalos-effect-github", 0o755, "os", "release/hyalos-effect-github"),
    ("customer/notary", 0o755, "os", "release/notary"),
    ("customer/canary", 0o755, "os", "release/canary"),
    ("customer/hyalos-verify", 0o755, "os", "release/hyalos-verify"),
    ("guest/micropython.wasm", 0o644, "git", "spikes/438/guests/micropython.wasm"),
    ("tasks/advisories/contract", 0o644, "git", "hyalos-os/tasks/advisories/contract"),
    ("tasks/advisories/sdk.py", 0o644, "git", "hyalos-os/tasks/advisories/sdk.py"),
    ("tasks/advisories/script.py", 0o644, "git", "hyalos-os/tasks/advisories/script.py"),
    ("tasks/advisories/packages", 0o644, "git", "hyalos-os/tasks/advisories/packages"),
]

# Variables that change what Cargo, rustc or a C compiler builds, or what git reports. Inherited,
# any of them refuses the stage, so a builder learns of it rather than having it silently dropped.
REFUSED = {
    "RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
    "RUSTC_BOOTSTRAP", "RUSTUP_TOOLCHAIN", "CC", "CXX", "AR", "LD", "CFLAGS", "CXXFLAGS",
    "CPPFLAGS", "LDFLAGS", "LD_PRELOAD", "LD_LIBRARY_PATH", "HYALOS_BUILD_COMMIT", "GIT_DIR",
    "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_CONFIG_PARAMETERS",
}
REFUSED_PREFIXES = ("CARGO_", "CC_", "CXX_", "AR_", "CFLAGS_", "CXXFLAGS_", "TARGET_", "HOST_",
                    "GIT_CONFIG_")
ALLOWED = ("CARGO_HOME", "CARGO_TERM_")
# What a build sees, besides HYALOS_BUILD_COMMIT; each only if set.
PASSED = ("PATH", "HOME", "CARGO_HOME", "RUSTUP_HOME")

COMMIT = re.compile(r"[0-9a-f]{40}")
DIGEST = re.compile(r"[0-9a-f]{64}")


class Refused(Exception):
    """A check that failed: what was checked, and the path or name it is about."""

    def __init__(self, check, what):
        super().__init__(f"{check}: {what}")


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def run(argv, cwd, env, check="command"):
    try:
        done = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True)
    except OSError:
        raise Refused(check, argv[0] + " could not be started") from None
    if done.returncode != 0:
        raise Refused(check, " ".join(argv[:3]) + f" exited {done.returncode}")
    return done.stdout


def git(*args):
    return run(["git", "-C", str(ROOT), *args], ROOT, dict(os.environ), "git")


# --- stage -------------------------------------------------------------------------------------


def refuse_overrides(environ):
    for name in sorted(environ):
        if name.startswith(ALLOWED):
            continue
        if name in REFUSED or name.startswith(REFUSED_PREFIXES):
            raise Refused("inherited override", name)


def cargo_home(environ):
    if environ.get("CARGO_HOME"):
        return Path(environ["CARGO_HOME"])
    return Path(environ.get("HOME", "/nonexistent")) / ".cargo"


def refuse_cargo_config(environ):
    """Cargo reads `.cargo/config[.toml]` in each build directory and every directory above it,
    and in CARGO_HOME. Only the files in CONFIGS may be read, as committed (the checkout is
    clean); any other, committed or not, refuses the stage. Returns each one's SHA-256."""
    names = ("config", "config.toml")
    for name in names:
        if os.path.lexists(cargo_home(environ) / name):
            raise Refused("cargo configuration", str(cargo_home(environ) / name))
    for parent in ROOT.parents:
        for name in names:
            if os.path.lexists(parent / ".cargo" / name):
                raise Refused("cargo configuration", str(parent / ".cargo" / name))
    for directory, _ in BUILDS.values():
        here = ROOT / directory
        while True:
            for name in names:
                found = here / ".cargo" / name
                relative = found.relative_to(ROOT).as_posix()
                if os.path.lexists(found) and relative not in CONFIGS:
                    raise Refused("cargo configuration", relative)
            if here == ROOT:
                break
            here = here.parent
    return {path: hashlib.sha256(committed(path)).hexdigest() for path in CONFIGS}


def clean_head():
    if Path(git("rev-parse", "--show-toplevel").strip()).resolve() != ROOT:
        raise Refused("checkout", "preview/build.py is not at the top of a clone")
    commit = git("rev-parse", "--verify", "HEAD^{commit}").strip()
    if not COMMIT.fullmatch(commit):
        raise Refused("checkout", "HEAD is not a full commit")
    changed = git("status", "--porcelain", "--untracked-files=all")
    if changed:
        raise Refused("checkout", "not clean: " + changed.splitlines()[0][3:])
    # `git status` does not look at an entry marked assume-unchanged (a lowercase tag) or
    # skip-worktree (`S`), nor outside a sparse checkout, so a change there would build unseen.
    for line in git("ls-files", "-v").splitlines():
        if line[:1] == "S" or line[:1].islower():
            raise Refused("checkout", "not clean: " + line[2:] + " is hidden from git status")
    if git("config", "--bool", "--default", "false", "core.sparseCheckout").strip() != "false":
        raise Refused("checkout", "not clean: it is a sparse checkout")
    return commit


def channel():
    text = (ROOT / "rust-toolchain.toml").read_text()
    found = re.search(r'^channel\s*=\s*"([^"]+)"\s*$', text, re.M)
    if not found:
        raise Refused("toolchain", "rust-toolchain.toml names no channel")
    return found.group(1)


def toolchain(env):
    pinned = channel()
    seen = {}
    for directory in sorted({d for d, _ in BUILDS.values()}):
        rustc = run(["rustc", "-vV"], ROOT / directory, env, "toolchain")
        release = re.search(r"^release: (\S+)$", rustc, re.M)
        if not release or release.group(1) != pinned:
            raise Refused("toolchain", f"rustc in {directory} is not {pinned}")
        cargo = run(["cargo", "-V"], ROOT / directory, env, "toolchain").strip()
        seen[directory] = {"rustc": rustc.strip(), "cargo": cargo}
    if len({json.dumps(v, sort_keys=True) for v in seen.values()}) != 1:
        raise Refused("toolchain", "the build directories use different toolchains")
    return {"channel": pinned, **next(iter(seen.values()))}


def build_env(environ, commit):
    env = {name: environ[name] for name in PASSED if environ.get(name)}
    env["HYALOS_BUILD_COMMIT"] = commit
    return env


def committed(path):
    try:
        return subprocess.run(["git", "-C", str(ROOT), "cat-file", "blob", "HEAD:" + path],
                              capture_output=True, check=True).stdout
    except subprocess.CalledProcessError:
        raise Refused("missing", path + " is not committed at HEAD") from None


def stage(work_arg):
    environ = dict(os.environ)
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        raise Refused("platform", f"{platform.system()} {platform.machine()} is not Linux x86_64")
    refuse_overrides(environ)
    # Cargo resolves a relative CARGO_HOME against each build's directory, and without HOME it
    # takes the home directory from the user database: either way, not the one checked here.
    for name in ("HOME", "CARGO_HOME", "RUSTUP_HOME"):
        if (name == "HOME" or environ.get(name)) and not os.path.isabs(environ.get(name, "")):
            raise Refused("inherited override", name + " is not an absolute path")
    commit = clean_head()
    configs = refuse_cargo_config(environ)
    if os.path.lexists(work_arg):
        raise Refused("work directory", f"{work_arg} already exists")
    work = Path(work_arg).resolve()
    if work == ROOT or ROOT in work.parents:
        raise Refused("work directory", f"{work} is inside the checkout")
    env = build_env(environ, commit)
    tools = toolchain(env)

    work.mkdir(parents=True, mode=0o755)
    for name, (directory, argv) in BUILDS.items():
        print(f"build {name}: {' '.join(argv)}", file=sys.stderr)
        argv = [arg.replace("{work}", str(work)) for arg in argv]
        try:
            done = subprocess.run(argv, cwd=ROOT / directory, env=env)
        except OSError:
            raise Refused("build", f"{name}: cargo could not be started") from None
        if done.returncode != 0:
            raise Refused("build", f"{name} exited {done.returncode}")
    if clean_head() != commit:  # clean_head refuses a checkout the build changed
        raise Refused("checkout", "HEAD moved during the build")

    verify = work / "target/os/release/hyalos-verify"
    if not verify.is_file():
        raise Refused("missing build output", "release/hyalos-verify")
    version = run([str(verify), "--version"], work, {}, "verifier version")
    lines = version.splitlines()
    if len(lines) < 2 or lines[1] != "commit " + commit:
        raise Refused("verifier version", "it does not name commit " + commit)

    out = work / "set"
    files = []
    for path, mode, source, origin in FILES:
        target = out / path
        target.parent.mkdir(parents=True, exist_ok=True, mode=0o755)
        if source == "git":
            target.write_bytes(committed(origin))
        else:
            built = work / "target" / source / origin
            if not built.is_file() or built.is_symlink():
                raise Refused("missing build output", f"{source}/{origin}")
            shutil.copyfile(built, target)
        os.chmod(target, mode)
        files.append({"path": path, "mode": f"{mode:04o}", "sha256": sha256(target)})
    for directory in [out, *[p for p in out.rglob("*") if p.is_dir()]]:
        os.chmod(directory, 0o755)

    inventory = {
        "schema": SCHEMA,
        "commit": commit,
        "platform": {"system": "Linux", "machine": "x86_64"},
        "toolchain": tools,
        "builds": {name: {"dir": d, "argv": a} for name, (d, a) in BUILDS.items()},
        "cargo_config": configs,
        "environment": sorted(env),
        "verifier": version.strip(),
        "files": files,
    }
    path = work / "inventory.json"
    path.write_text(json.dumps(inventory, indent=2, sort_keys=True) + "\n")
    digest = sha256(path)
    check(out, path, digest, commit)
    print(f"staged {len(files)} files at {commit} in {out}")
    print(f"inventory {path}")
    print(f"inventory sha256 {digest}")
    print("Keep a copy of the inventory and this digest away from the set before copying it.")


# --- check -------------------------------------------------------------------------------------


def expected_files():
    return [(path, f"{mode:04o}") for path, mode, _, _ in FILES]


def read_inventory(path, digest, commit):
    if not DIGEST.fullmatch(digest):
        raise Refused("inventory", "--sha256 is not 64 lowercase hex")
    if not COMMIT.fullmatch(commit):
        raise Refused("inventory", "--commit is not a full commit")
    try:
        if sha256(path) != digest:
            raise Refused("inventory", f"{path} does not have the SHA-256 given")
        inventory = json.loads(Path(path).read_text())
    except (OSError, ValueError):
        raise Refused("inventory", f"{path} is unreadable") from None
    if not isinstance(inventory, dict) or inventory.get("schema") != SCHEMA:
        raise Refused("inventory", "not a " + SCHEMA)
    if inventory.get("commit") != commit:
        raise Refused("revision", "the inventory was not built from " + commit)
    if inventory.get("platform") != {"system": "Linux", "machine": "x86_64"}:
        raise Refused("platform", "the inventory is not for Linux x86_64")
    builds = {name: {"dir": d, "argv": a} for name, (d, a) in BUILDS.items()}
    if inventory.get("builds") != builds:
        raise Refused("builds", "the inventory's builds are not the fixed release builds")
    files = inventory.get("files")
    if not isinstance(files, list) or not all(isinstance(f, dict) for f in files):
        raise Refused("inventory", "its file list is unreadable")
    listed = [(f.get("path"), f.get("mode")) for f in files]
    if listed != expected_files():
        raise Refused("inventory", "its file list is not the fixed list")
    if not all(isinstance(f.get("sha256"), str) and DIGEST.fullmatch(f["sha256"]) for f in files):
        raise Refused("inventory", "a file's SHA-256 is not 64 lowercase hex")
    return {f["path"]: f for f in files}


def walk(root, problems):
    """Every path under root, relative, without following a symbolic link. A directory that
    cannot be listed is a problem: what it holds is unknown, so the set cannot pass."""
    found = []

    def unlisted(error):
        problems.append(("unreadable", os.path.relpath(error.filename or root, root)))

    for directory, dirs, names in os.walk(root, onerror=unlisted, followlinks=False):
        for name in dirs + names:
            found.append(os.path.relpath(os.path.join(directory, name), root))
    return sorted(found)


def check(set_arg, inventory_arg, digest, commit):
    out = Path(set_arg)
    listed = read_inventory(inventory_arg, digest, commit)
    owners = {os.getuid(), 0}
    problems = []
    try:
        top = out.lstat()
    except OSError:
        raise Refused("missing", str(out)) from None
    if not stat.S_ISDIR(top.st_mode):
        raise Refused("not a directory", str(out))
    directories = {str(Path(p).parent) for p in listed} - {"."}
    directories |= {str(p) for d in list(directories) for p in Path(d).parents} - {"."}
    present = walk(out, problems)
    for path in present:
        if path not in listed and path not in directories:
            problems.append(("extra", path))
    for path in sorted(directories) + [""]:
        try:
            info = (out / path).lstat()
        except OSError:
            problems.append(("missing", path))
            continue
        if not stat.S_ISDIR(info.st_mode):
            problems.append(("not a directory", path or "."))
        elif info.st_mode & 0o022 or info.st_uid not in owners:
            problems.append(("unsafe", path or "."))
    for path, entry in listed.items():
        full = out / path
        try:
            info = full.lstat()
        except OSError:
            problems.append(("missing", path))
            continue
        if not stat.S_ISREG(info.st_mode):
            problems.append(("not a regular file", path))
            continue
        if f"{stat.S_IMODE(info.st_mode):04o}" != entry["mode"]:
            problems.append(("mode", path))
        if info.st_uid not in owners:
            problems.append(("unsafe", path))
        try:
            if sha256(full) != entry["sha256"]:
                problems.append(("sha256", path))
        except OSError:
            problems.append(("unreadable", path))
    if problems:
        for what, path in problems:
            print(f"refused: {what}: {path}", file=sys.stderr)
        raise SystemExit(1)
    print(f"checked {len(listed)} files at {commit}")


def main(argv):
    try:
        if len(argv) == 2 and argv[0] == "stage":
            stage(argv[1])
            return 0
        if len(argv) == 8 and argv[0] == "check":
            options = dict(zip(argv[2::2], argv[3::2]))
            if sorted(options) == ["--commit", "--inventory", "--sha256"]:
                check(argv[1], options["--inventory"], options["--sha256"], options["--commit"])
                return 0
    except Refused as refused:
        print(f"refused: {refused}", file=sys.stderr)
        return 1
    print(__doc__.split("\n\n")[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
