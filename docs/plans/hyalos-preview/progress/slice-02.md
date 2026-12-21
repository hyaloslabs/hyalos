# Slice 2 — Build and verify one local release set

| | |
|---|---|
| **Status** | done |
| **Issue** | #648 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-21 |

## Preflight

Checked on `issue/648`, forked from `main` at `6be186c`.

| Citation | Holds |
|---|---|
| `hyalos-os/Cargo.toml:1-6`: its own workspace; `kernel-image` and `guest` keep their own manifests and lockfiles | yes |
| `core/hyalos/src/os_settings.rs:8-12`: `install` is the absolute directory the engine starts hyalOS binaries from, never `PATH` | yes |
| `docs/operations/hyalos-tasks.md:19-50`: release builds by hand into a target of their own, never `hyalos-os/target/release`; the install list; the backup before schema 27 | yes (build 19–40, backup 42–50) |
| `docs/operations/hyalos-tasks.md:226-238`: the task setup file names the guest and the advisories files in the checkout | yes |
| `hyalos-os/CHANGES.md:5-18`: `notary` and `canary` build from `hyalos-notary` | yes |
| `docs/operations/verify-a-hyalos-record.md:5-27`: the customer takes the verifier from a release or builds it, never from the operator | yes |
| `spikes/438/guests/micropython.wasm`, `hyalos-os/tasks/advisories/{contract,sdk.py,script.py,packages}` | yes |
| `hyalos-os/kernel-image/.cargo/config.toml`: target `x86_64-unknown-none`, static relocation, small code model | yes |
| `.github/scripts/build-verifier.sh:14`: the commit is named only at the top of a clone | yes |
| `.github/workflows/ci.yml:296`: the hyalos-os job's release tests | yes, now at 302–327 after Slice 1's step |
| context.md §3 and the slice's Contracts: "`release.yml` publishes only the engine and the verifier" | differs: see Deviations |

No difference touches this slice's Contracts.

## Acceptance

| ID | How it was shown |
|---|---|
| S-02.1 | `preview/build.py` (stage and check), `preview/test_build.py` in CI's lint job, `docs/operations/hyalos-tasks.md` step 1, and one real stage and check on bot1 (below) |
| S-02.1.e1 | `s02_1_e1_stage_copy_and_check`: three builds, each `--release --locked` with no `--features`, `--config` or `--profile`, in its own fresh target under the work directory, the kernel in its own directory; the build environment is `PATH`, `HOME`, `CARGO_HOME` and `HYALOS_BUILD_COMMIT` = HEAD only; the inventory names the commit, the toolchain, the committed Cargo configs and the verifier's `commit <HEAD>` line; the set is exactly the 16 fixed files with their modes; the guest and contract are the committed bytes; the inventory is outside the set; a copy of the set checked against a separately kept inventory and its digest prints `checked 16 files`. Refused before any build, with the variable or path named: an injected test flag (`RUSTFLAGS='--cfg feature="test-switches"'`, `CARGO_ENCODED_RUSTFLAGS`), `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS`, `CARGO_TARGET_DIR`, `RUSTUP_TOOLCHAIN`, `CFLAGS`, an inherited `HYALOS_BUILD_COMMIT`, a relative `CARGO_HOME` or `RUSTUP_HOME`, no `HOME`, an untracked or a changed file, a change hidden from `git status` by assume-unchanged or skip-worktree, a sparse checkout, a config in `CARGO_HOME`, above the checkout, ignored in the checkout or committed but not one of the two, another rustc release, a work directory that exists or is inside the checkout. Refused after building, with no inventory written: a verifier that names no commit, a build that wrote into the checkout, a failed build |
| S-02.1.e2 | Each on its own copy, each exit 1 with `refused: <check>: <path>`, nothing on stdout and the copy unchanged afterwards (no activation): `s02_1_e2_missing_helper` (and `s02_1_e2_helper_not_built` at stage), `s02_1_e2_missing_directory`, `s02_1_e2_unreadable_directory` (a top directory that cannot be listed, hiding two extra files and a world-writable `install/`), `s02_1_e2_unreadable_file` (refused, not a traceback), `s02_1_e2_swapped_kernel`, `s02_1_e2_test_monitor`, `s02_1_e2_extra_file`, `s02_1_e2_loose_file`, `s02_1_e2_loose_directory`, `s02_1_e2_symlink`, `s02_1_e2_mixed_task_files`, `s02_1_e2_inventory_digest`, `s02_1_e2_other_revision`, `s02_1_e2_test_enabled_inventory` (an inventory whose builds name `--features task-kernel/test-trust,…`), `s02_1_e2_incomplete_inventory`, `s02_1_e2_not_a_commit` |

Verify, run locally from the worktree:

```
$ git rev-parse HEAD
a846d158d73d324ba870e20ede8c34d8dea7c492
$ python3 -I preview/test_build.py
test-build: every case passed
```

The test tells a working `build.py` from a broken one: each of ten single changes to `build.py` (dropping `RUSTFLAGS` from the refused names, the builds check, the file mode check, the extra-file check, the directory mode check, the Cargo config check, the verifier's commit check, the clean-checkout check, `HYALOS_BUILD_COMMIT`, the inventory digest check) fails between 2 and 9 assertions.

The review of the pull request found four faults in the first version, each now a case that fails 1 to 4 assertions against it: `check` passed a set whose top directory it could not list (it skipped what it could not read, so an extra file or a loose directory behind it went unseen); an unreadable file gave a traceback; `git status` does not see a change to an assume-unchanged or skip-worktree entry, so a hidden `default = ["test-switches"]` would have built; and a relative `CARGO_HOME`, or no `HOME`, made stage check a different Cargo home than cargo reads.

The Verify's three `cargo test --release` commands are CI's hyalos-os job steps "Test the release build's switches", "Test the connectors' release build" and "Test the audit's default build"; this project runs no cargo on the maintainer's machine. On this pull request's run at `57d1d83` (run 50728696847) they gave `release_switches` 9 passed, `release` 3 passed, and `no_stand_in`, `no_stand_in_v5`, `no_spike_profile` 1, 1 and 2 passed, none ignored, with `HYALOS_REQUIRE_KVM` and `HYALOS_REQUIRE_LANDLOCK` set so a skip would fail. The lint job's "The preview's build and check" step printed `test-build: every case passed`.

The real builds, on bot1 (x86-64 Linux, 4 cores, rustc 1.99.1, no Cargo config in `CARGO_HOME`), from a fresh clone of `issue/648` at `a846d15`, with dependencies cached:

```
$ python3 -I preview/build.py stage $d/work            # 519 s
build engine: cargo build --release --locked -p hyalos --bin hyalos --target-dir {work}/target/engine
build os: cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -p attest -p hyalos-connect -p hyalos-notary -p hyalos-verify --bins --target-dir {work}/target/os
build kernel: cargo build --release --locked --target-dir {work}/target/kernel
checked 16 files at a846d158d73d324ba870e20ede8c34d8dea7c492
staged 16 files at a846d158d73d324ba870e20ede8c34d8dea7c492 in $d/work/set
inventory sha256 06aa26951ed865b7000509040883fc125689da84a146a73e41d195452c7f23fd
$ cp -R --preserve=mode $d/work/set $d/copy
$ python3 -I preview/build.py check $d/copy --inventory $d/kept.json --sha256 06aa2695… --commit a846d158…
checked 16 files at a846d158d73d324ba870e20ede8c34d8dea7c492          # exit 0
$ # another copy: hyalos-task-start removed, attest's bytes as hyalos-kernel, attest mode 775
refused: mode: install/attest
refused: sha256: install/hyalos-kernel
refused: missing: install/hyalos-task-start                             # exit 1
$ $d/copy/customer/hyalos-verify --version
hyalos-verify 0.2.0
commit a846d158d73d324ba870e20ede8c34d8dea7c492
```

The inventory records the build environment `HOME`, `HYALOS_BUILD_COMMIT`, `PATH`, and the two Cargo configs' SHA-256s. `install/hyalos-kernel` is a static x86-64 ELF executable. The work directory was removed afterwards.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| `release.yml` publishes only the engine and the verifier (context.md §3, the slice's Contracts) | `release.yml` publishes the engine's binary and its sandbox image; `release-verifier.yml` publishes the verifier | Two workflows, one per ADR. The conclusion holds: no hyalOS program has a release, so the set is built locally. The guide and `build.py` say it the accurate way | n |
| Verify runs the three `cargo test --release` commands | CI's hyalos-os job runs them; the pull request's run is read for their counts | Project rule: no local cargo | n |
| S-02.1.e1: stage locked release builds | Proven in CI with stub `cargo` and `rustc`; the real builds ran once on bot1 | A release build of the engine and of hyalOS does not fit the lint job's budget, and the hyalos-os job already builds and tests the same packages' release builds | n |
| S-02.1.e2: substitute a monitor built with test features | The test puts other bytes at `install/task-kernel`; a monitor is not compiled with the features | `check` refuses any byte that is not the inventory's, test-enabled or not. What names a test-enabled build is the inventory's builds, which `s02_1_e2_test_enabled_inventory` covers | n |

## Decisions

- The set's layout: `engine/hyalos`; `install/` with the seven programs the engine and its helpers start, used in place as `<install>` from a directory named for the commit; `customer/` with `notary`, `canary` and `hyalos-verify`; `guest/micropython.wasm`; `tasks/advisories/` with `contract`, `sdk.py`, `script.py` and `packages`. `hyalos-verify` is no longer copied into `<install>`: the engine never starts it, and the customer's verifier is their own.
- `check` requires the inventory's SHA-256 and the commit: without either it cannot tell the trusted inventory or the revision, so it refuses rather than trusting the file beside it. It reads only.
- Inherited overrides refuse the stage by name, and the builds also get an environment of only `PATH`, `HOME`, `CARGO_HOME`, `RUSTUP_HOME` and `HYALOS_BUILD_COMMIT`, so an unlisted variable is dropped as well.
- Cargo configuration is a fixed list, the root's alias and the kernel image's target and flags, read as committed. Any other config on a build's path, in `CARGO_HOME` or above the checkout refuses the stage, committed or not. Their SHA-256s are in the inventory.
- The toolchain check is rustc's `release:` against `rust-toolchain.toml`'s channel in each build directory, which also catches a `rustup override`.
- The guest and task files are read with `git cat-file blob HEAD:<path>`, so they are the committed bytes whatever the working tree holds.
- No scan of the binaries for test-only variable names: release builds of `attest` (`hyalos-os/attest/src/main.rs:346`) and `canary` (`hyalos-os/notary/src/bin/canary.rs:283`) hold `HYALOS_TEST_` names, so a scan would refuse good builds. The recorded builds and the hashes decide.
- `check` treats what it cannot read as a refusal: a directory it cannot list is `unreadable`, as is a file it cannot hash, and an expected directory it cannot find is `missing`.
- An owner of the current user or root is accepted, as the engine's `os.install_unsafe` check does.

## Discoveries

- Slice 3: point `install =` at `<set>/install` and the engine at `<set>/engine/hyalos`, and run `check` again on the host after copying, before activation. The set's directory must be owned by the operator or root and writable by neither group nor others, which `check` enforces.
- The builds do not remap paths, so two machines' builds of one commit need not have the same bytes. A customer compares with their own build only, never with the operator's inventory; the published verifier is the one bit-for-bit reproducible tool (ADR-0131).
- Slice 3: the guide's task setup file and run steps still name the guest and task files in the clone (`docs/operations/hyalos-tasks.md` §7 and "The task setup file"), so the bytes `check` verified in `<set>/guest` and `<set>/tasks/advisories` are not yet the ones a run reads. Point them at the checked set when the install guide is written.
- `test_build.py` runs as an ordinary user, so the owner-is-root branch is not exercised, and the two unreadable cases skip under root, where read permission does not bind; a set copied by root then checked by the operator is accepted by design.
