# hyalOS tasks: running one from the engine

How to set up the engine to run a hyalOS task as a step, and how to run the first one: the OSV advisory-triage task in `hyalos-os/tasks/advisories/`. The reasons are in [ADR-0148](../adr/0148-schema-27-signed-programs-and-linked-records.md) (signed programs and linked records), [ADR-0149](../adr/0149-the-run-program-action-and-the-program-signature-rule.md) (the `run_program` action), [ADR-0150](../adr/0150-hyalos-is-set-up-in-v1s-config-directory.md) (setup in the config directory) and [ADR-0151](../adr/0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md) (credentials by descriptor). What the engine now trusts is in [hyalos-engine-trust.md](../security/hyalos-engine-trust.md). This page is the procedure.

`<config>` is the engine's config directory (`$HYALOS_CONFIG_DIR`, else `$XDG_CONFIG_HOME/hyalos`, else `~/.config/hyalos`) and `<data>` its data directory (`$HYALOS_DATA_DIR`, else `$XDG_DATA_HOME/hyalos`, else `~/.local/share/hyalos`). `<set>` is the checked release set of step 1, and `<install>`, the directory the engine starts the hyalOS programs from, is `<set>/install`. `<kept>` is a directory of yours outside `<config>` and `<data>` for the records you check the install against; keep a copy of it on another machine.

## Who does what

Three kinds of step. Do each in your own terminal. Never give the driving agent a step that needs a passphrase, a credential or a decision.

| Who | Steps |
| --- | --- |
| **The operator, decisions** (each asks for your passphrase and is signed by `operator.key`) | `hyalos policy approve` of a policy that permits `run_program`; `hyalos os sign <program>`; `hyalos cancel <task>` for a held run or a waiting agent-started task |
| **The operator, setup and runs** (no decision) | building the install, `hyalos log backup`, writing `settings`, putting the credentials in place, `hyalos os ledger init` and `public`, `hyalos os fetch`, `hyalos os run`, `hyalos os show` |
| **The customer** | keeping a fresh canary pass on their notary, running the notary (on Linux, under systemd: [hyalos-customer-services.md](hyalos-customer-services.md)), `notary authorize` of the task `hyalos os fetch` printed, and verifying the record with their own `hyalos-verify` ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)) |

When no outside customer is available, the operator may run the notary and authorise as the customer. The record then shows the mechanism, not independence, and its evidence must say so.

## Which steps are yours

| You have | Do |
| --- | --- |
| A host with no Hyalos | Set up the engine first ([getting-started.md](getting-started.md)), with `<set>/engine/hyalos` of step 1 as the `hyalos` on your `PATH` and [the sandbox image](#the-sandbox-image) built from the same clone, tagged `hyalos-sandbox:latest`. Try one coding job. Then steps 1 to 6, with [a new host's files](#a-new-host) in step 4, then [the task setup file](#the-task-setup-file) and [Check that it is ready](#check-that-it-is-ready) |
| Hyalos for coding, and no hyalOS | [Upgrade an existing install](#upgrade-an-existing-install) with `--coding-only`, then steps 3 to 6 with [a new host's files](#a-new-host), [the task setup file](#the-task-setup-file) and [Check that it is ready](#check-that-it-is-ready) |
| Hyalos with a hyalOS ledger in `<config>/hyalos-ledger` | [Upgrade an existing install](#upgrade-an-existing-install), without step 4, then [the task setup file](#the-task-setup-file), which must name the new set's files, and [Check that it is ready](#check-that-it-is-ready). That check also needs `<kept>/pins` (step 3), `<kept>/enrolled` (step 4) and `<kept>/policy.cedar` (step 6): if an earlier setup did not keep them, get them now from the customer and your own records, never from the install. With no `<kept>/links.json`, see [an older ledger's inventory](#an-older-ledgers-inventory) |
| Hyalos, no `<config>/hyalos-ledger`, and hyalOS runs you made by hand from a checkout | [Upgrade an existing install](#upgrade-an-existing-install), with [the hand run's files](#files-from-a-hand-run) of step 4, then steps 3 and 6, [the task setup file](#the-task-setup-file) and [Check that it is ready](#check-that-it-is-ready) |
| Both a `<config>/hyalos-ledger` that has links and a hand run's ledger | The engine's ledger is the one that continues: take the row for it. Never copy a hand run's files over it, and never join two chains. Leave the hand run's where they are, for whoever verifies those old records |
| Both a `<config>/hyalos-ledger` with no links and a hand run's ledger | No path here. Nothing on the host shows that the empty ledger was never used, or which chain the customer pinned, so the checks refuse it. Keep the install you have, leave both ledgers where they are, and settle with the customer which chain continues before you change either |

The host needs x86-64 Linux 5.13 or later with Landlock, `/dev/kvm` open to your account, `openssl` in `/usr/bin` or `/bin`, Python 3 with SQLite 3.37 or later (`python3 -c 'import sqlite3; print(sqlite3.sqlite_version)'`), and what the engine itself needs. Nothing here uses a script that is not in this repository. If a step seems to need one, stop.

Run this first in every shell you use for these steps, and make `<kept>` with `mkdir -p -m 700 <kept>`:

```
umask 022
set -o noclobber
```

Many systems' default lets your group change the files you make, and the checks refuse a setting or a record that anyone else can change. The engine and the sandbox image set the modes of a microVM's disk, a job's skills and the image's settings themselves, so the shell's `umask` no longer decides what a job can read ([#662](https://github.com/hyaloslabs/hyalos/issues/662)). A stricter value for the whole shell can still stop a step here whose files another account reads, so only the commands that write a credential use `umask 077`, as shown. The other files are private by their directory. `noclobber` makes `>` refuse to write over a file that is there, so no command here can empty a record you kept.

## 1. Build the install

No hyalOS program has a release: `release.yml` publishes the engine's binary and its sandbox image, and `release-verifier.yml` the verifier ([ADR-0111](../adr/0111-a-tag-requires-its-evidence-and-a-human-pushes-it.md), [ADR-0131](../adr/0131-a-verifier-release-is-confirmed-two-ways.md)). So you build the set yourself, from one commit, with `preview/build.py`. It needs a clean clone of this repository at the commit you mean to run, the toolchain `rust-toolchain.toml` pins, and the kernel image's target (`rustup target add x86_64-unknown-none`), on x86-64 Linux:

```
git clone https://github.com/hyaloslabs/hyalos <clone> && git -C <clone> checkout --detach <commit>
cd <clone>
python3 -I preview/build.py stage <work>
```

`<work>` is a new directory outside the clone. Before it builds anything, `stage` refuses a clone with any change or untracked file, another toolchain, an inherited variable that changes a build (`RUSTFLAGS`, `RUSTC_WRAPPER`, any `CARGO_` setting but `CARGO_HOME`, a C compiler's flags) and any Cargo configuration but the two this repository commits. Then it builds the engine, the hyalOS programs and the kernel image with `--release --locked` and no `--features`, each into a fresh target directory under `<work>`, and checks that the verifier names the commit. It writes:

| Path | What |
| --- | --- |
| `<work>/set/engine/hyalos` | The engine's binary |
| `<work>/set/install/` | `task-kernel`, `attest`, `hyalos-kernel`, `hyalos-source-osv`, `hyalos-task-start`, `hyalos-effect-discord`, `hyalos-effect-github`: what `<install>` holds |
| `<work>/set/customer/` | `notary`, `canary` and `hyalos-verify`, built from the same commit |
| `<work>/set/guest/`, `<work>/set/tasks/advisories/` | The guest and the advisories task's `contract`, `sdk.py`, `script.py` and `packages`, as committed |
| `<work>/inventory.json` | The commit, the platform, the toolchain, the builds, and each file's path, mode and SHA-256. It is beside the set, never in it |

The last line `stage` prints is the inventory's SHA-256. Keep a copy of the inventory and that digest where the engine host cannot write. They are what you check every copy against, so never make them again from files you copied or installed.

Copy `<work>/set` to where it will run, keeping its modes (`cp -R --preserve=mode`), into a new directory named for the commit, for example `/opt/hyalos-preview/<commit>/`. This is `<set>`, used where it is. Make its parent with `sudo install -d -o "$USER" /opt/hyalos-preview`. You must own the set and everything in it, not root: the helper that starts an agent's task refuses a guest or task file that another account owns. Check the copy there, with `build.py` from your clone, before you use it:

```
python3 -I preview/build.py check /opt/hyalos-preview/<commit> --inventory <kept inventory> --sha256 <digest> --commit <commit>
```

`check` reads and writes nothing else, and starts nothing. It refuses, naming the check and the path, an inventory that is not the one the digest names, was built from another commit or by other builds (a test feature, for instance), and a set with a file missing, extra, changed, not a regular file, or writable by group or others. Use the set only once it prints `checked 16 files at <commit>`, then set `install = /opt/hyalos-preview/<commit>/install` (step 3). The engine you run must be the same set's `engine/hyalos`: on a host with no Hyalos, link it into a directory on your `PATH`, for example `ln -s /opt/hyalos-preview/<commit>/engine/hyalos ~/.local/bin/hyalos`. On a host that has one, the link is the last step of [the upgrade](#upgrade-an-existing-install).

### The sandbox image

Coding jobs run in an image, not in the set. Build it from the root of the same clone, under a name of its own, and check that the account a job runs as can read its settings:

```
docker build -f images/sandbox/Containerfile --target sandbox -t hyalos-sandbox:<commit> .
docker run --rm --network none --user 65534:65534 hyalos-sandbox:<commit> sh -c \
  'cat /etc/gitconfig /etc/hyalos/codex/config.toml /etc/claude-code/managed-settings.json > /dev/null && git config --system -l > /dev/null && echo readable'
```

It must print `readable`. The build gives these files their modes and stops if uid 65534 cannot read them, so `Permission denied` here means an image built some other way: every job's git would fail, and `hyalos doctor` does not see it. Build it again with the command above. An engine built from source runs jobs in `hyalos-sandbox:latest`. On a host with no Hyalos, name it that now: `docker tag hyalos-sandbox:<commit> hyalos-sandbox:latest`. On a host that has one, the upgrade does it at the switch.

### What the engine starts

The engine starts `task-kernel`, `attest`, `hyalos-kernel`, `hyalos-source-osv` and `hyalos-task-start` from `<install>` only, never from `PATH`. `hyalos-task-start`, which checks a task an agent starts and fetches its data, starts `hyalos-source-osv` and `task-kernel` from its own directory, so the three go side by side. The monitor takes each effect tool only from its own directory, so `hyalos-effect-discord` (kind 1) and `hyalos-effect-github` (kind 0) go beside it. A missing program is refused `os.binary_missing`, and one with the wrong owner or mode `os.install_unsafe`, before anything is written.

Never point `install` at `hyalos-os/target/release`, and never copy from it: the test commands build there with test features (`test-trust`, `test-switches`), and a monitor or verifier built that way trusts a stand-in log.

`customer/` is in the set so the operator can name what the customer runs. The customer does not take it from you: they run `stage` at the same commit on their own machine and use their own `customer/`, or take the published verifier ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)).

## 2. Back up the log

This engine writes every event at version 27, whatever the event is, and a `hyalos` binary built before that version cannot open a log that holds one. v0.1.10 is the first release that can. With an older one, the first thing the new engine writes, such as an ordinary coding job's first event, is the end of the way back. With no job running, record the head and take a backup that ends there:

```
hyalos log verify
(umask 077 && hyalos log backup <new-file> --expect-head <seq:hash>)
```

The first prints `ok: <n> events, head <seq:hash>`. Keep the head and the backup where the engine host cannot write, as [keys-and-recovery.md](keys-and-recovery.md) says. The backup holds no key: back up `engine.key`, `operator.key` and the ledger's key yourself, apart from it. That key is `<config>/hyalos-ledger/ledger-key.pem` or, after hand runs, `~/.config/hyalos-spike/ledger-key.pem`.

## 3. Write the settings file

The customer's notary does not start without your transport public key, so make that first, unless you have a hand run's files: then do step 4 before this one, and the command prints the key the notary already knows.

```
mkdir -p -m 700 <config>/hyalos-os
<install>/attest link-key <config>/hyalos-os/transport.key
```

It makes `transport.key` where there is none, and prints its public half. Give that to the customer for their notary's `--operator-transport-public` ([hyalos-customer-services.md](hyalos-customer-services.md)). Then ask them for three things: the two lines their notary prints, its address, and the hex it now runs with, which you keep as `<kept>/enrolled`.

`<config>/hyalos-os/settings` holds exactly four `key = value` lines and no secret:

```
install = <install>
notary_address = <host>:<port>
notary_transport_public = <hex>
notary_signer_public = <66 hex>
```

Both notary keys come from the customer's own record of their notary, made once before any run and kept outside `<config>`:

- `notary_signer_public` is the signing key `notary public --dir <notary directory>` prints, the same line the customer keeps as `notary.pub`.
- `notary_transport_public` is the hex of the `transport <hex>` line the notary prints when it starts. The notary's `--dir` keeps its keys, so the line is the same on every start.

Keep the two lines the customer gives you as `<kept>/pins`, exactly as their notary printed them: `signing <hex>` and `transport <hex>`. The readiness check compares the settings with that file.

No run step reads either key back from the notary. Any other line, a key given twice or a value outside its form is refused `os.settings_invalid`, naming the key or the line's number and never its value. A missing notary key is `os.notary_unset`. Step 5's `hyalos os ledger public` loads the file first, so it is the first command to check it.

## 4. Put the credentials in place

The engine reads its hyalOS credentials from `<config>/hyalos-os/` alone. Put each there yourself. No agent reads, prints or moves a credential. `provider.keys` is not touched: it stays the broker's.

| File in `<config>/hyalos-os/` | What it holds | The command that checks it |
| --- | --- | --- |
| `model.key` | The provider credential the program's questions are sent with | `<install>/attest pinned < <config>/hyalos-os/model.key; echo $?` prints `0`, and the length check below prints 106 or 108 |
| `transport.key` | Your half of the link to the customer's notary | `<install>/attest link-key <config>/hyalos-os/transport.key` prints its public half. Where there is no key it makes one |
| `discord.webhook` | One line, the test channel's webhook URL | `hyalos os run`, which refuses `os.effect_credential_missing` or `os.effect_credential_unusable` |
| `bindings` | One line, `1 discord <config>/hyalos-os/discord.webhook`, with the absolute path. `1` is the Discord effect, and its place is always the word `discord` | `hyalos os run`, which refuses `os.bindings_unusable` |

### A new host

`cat` reads the secret from your terminal, so it is in no command line or shell history. Paste it, press Enter, then Ctrl-D:

```
(umask 077 && cat > <config>/hyalos-os/model.key)
(umask 077 && cat > <config>/hyalos-os/discord.webhook)
(umask 077 && printf '1 discord %s\n' <config>/hyalos-os/discord.webhook > <config>/hyalos-os/bindings)
```

Run them one at a time, and paste only while `cat` waits. If the line says `cannot overwrite existing file`, nothing waits: your shell would take a pasted secret as a command and keep it in its history. To replace a credential, delete the old file first.

`transport.key` is there from step 3. Go on with [the model credential's length](#the-model-credentials-length).

### Files from a hand run

If you ran hyalOS by hand, your credentials and ledger key are in `~/.config/hyalos-spike/`. The links are not: a hand run wrote them to `ledger/` in the directory it was started from, usually `hyalos-os/` in your checkout. Call that directory `<launch>`. If you started runs from more than one, each has a `ledger/`, all signed by the one key; stop, since the engine can continue only one chain and an auditor refuses the others' entries.

**First, the evidence.** You need three things from before today:

- An inventory of the whole chain, `<kept>/links.json`, made with `readiness.py chain record <launch>/ledger` when your last hand run ended, and kept with its SHA-256 away from this host. If you have none, see [an older ledger's inventory](#an-older-ledgers-inventory).
- The ledger's public key from your own record, `<kept>/operator.pub`.
- The customer's verification of your latest record against these links (step 7.6), with exit 0.

If one is missing, stop here, before you copy anything: the ledger stays where it is, and the engine does not use it. An inventory made now would only list what is left. Make no more hand runs from here on.

**Then copy.** Nothing is moved: the originals stay in use until [the upgrade's gate](#upgrade-an-existing-install) passes. Check that no file is in the way, and that the key is backed up (step 2):

```
ls -d <config>/hyalos-ledger <config>/hyalos-os/{model.key,transport.key,bindings,discord.webhook}
```

Every line must say `No such file or directory`. If one of them is there, stop: this host has hyalOS files the engine uses. Otherwise:

```
mkdir -p -m 700 <config>/hyalos-os && mkdir -m 700 <config>/hyalos-ledger &&
cp -pi ~/.config/hyalos-spike/anthropic.key <config>/hyalos-os/model.key &&
cp -pi ~/.config/hyalos-spike/operator-transport.key <config>/hyalos-os/transport.key &&
cp -pi ~/.config/hyalos-spike/bindings <config>/hyalos-os/bindings &&
cp -pi ~/.config/hyalos-spike/discord.webhook <config>/hyalos-os/discord.webhook &&
cp -pi ~/.config/hyalos-spike/ledger-key.pem <config>/hyalos-ledger/ledger-key.pem &&
cp -a <launch>/ledger <config>/hyalos-ledger/ledger &&
chmod 600 <config>/hyalos-os/{model.key,transport.key,bindings,discord.webhook} <config>/hyalos-ledger/ledger-key.pem
```

Copy any other credential file `bindings` names the same way. `notary.pub` goes nowhere in `<config>`: it is the customer's, the notary's signing key from their own record, given to `hyalos-verify --notary-public`. Leave the customer's own notary files where the customer keeps them.

**Prove the copy is the whole chain:**

```
python3 -I preview/readiness.py chain compare <launch>/ledger --links <kept>/links.json --links-sha256 <digest>
python3 -I preview/readiness.py chain compare <config>/hyalos-ledger/ledger --links <kept>/links.json --links-sha256 <digest>
```

Both must print `the same <n> links`. `chain` refuses a directory where a link is missing, changed, out of the chain or beside a file that is not a link's, such as a `pending.json` a run left behind. Do not repair one. On a refusal, here or at the gate, set every copy aside and stop. A `pending.json` is left when a run could not reach the public log. The install that wrote it replaces it with its next link, so it is that install's to clear, by a run that succeeds, and the inventory is made after. The originals are as they were, and you can copy again once you know why:

```
mkdir -m 700 <config>/hyalos-refused && mv <config>/hyalos-ledger <config>/hyalos-os/{model.key,transport.key,bindings,discord.webhook} <config>/hyalos-refused/
```

**Rewrite the bindings.** Each line is `<kind> <place> <credential path>`. Rewrite only the third field of each line to `<config>/hyalos-os/<the same file name>`, and leave the kind and the place as they are:

```
(umask 077 && cd <config>/hyalos-os &&
awk -v store="$PWD" '{ n = split($3, part, "/"); print $1, $2, store "/" part[n] }' bindings > bindings.new && mv bindings.new bindings &&
awk '{ print $3 }' bindings | xargs stat -c '%n %U %a %s')
```

The last line prints each credential's path, owner, mode and size, never its contents. A path outside `<config>/hyalos-os/`, or with a `..`, is refused `os.bindings_unusable`, so a file left in `~/.config/hyalos-spike/` is never used.

The copied `transport.key` is the same key, so a notary that already enrolled it (`--operator-transport-public`) still knows you. Ask the customer to send you the hex their notary runs with, and keep it as `<kept>/enrolled`.

You retire the originals at the upgrade's switch, once the gate has passed.

### The model credential's length

The model credential must be 106 or 108 bytes: `attest` sends only the bearer credential at a length it is pinned to ([ADR-0141](../adr/0141-the-provider-credential-has-two-pinned-lengths.md)). Measure the value `attest` reads, the first non-blank line after any `=`, with quotes and spaces trimmed, by a command that prints only its length:

```
awk 'NF { sub(/^[^=]*=/, ""); gsub(/^[ \t"\047]+|[ \t"\047]+$/, ""); print length($0); exit }' <config>/hyalos-os/model.key
```

If it prints anything but 106 or 108, stop: the pinned lengths would need a new ADR. `attest pinned` refuses such a key, and `hyalos os run` ends the job `failed os.model_credential_refused` before the monitor starts.

### The rules for the files

The engine checks these before it hands anything over, by `fstat` alone, and never reads a credential:

| File | Rule | Refusal |
| --- | --- | --- |
| `bindings`, `model.key`, `transport.key` and each effect credential | A regular file, not a symbolic link, owned by you, with no group or other permission (`600` or `400`), of 1 to 4,096 bytes, under `<config>/hyalos-os/` | `os.bindings_unusable`, or `os.<what>_missing` and `os.<what>_unusable` |
| `bindings` | Three space-separated fields per line, ending in a newline; a kind the engine knows (0 or 1); an absolute path; no kind twice; a line for the kind the contract may touch | `os.bindings_unusable` |
| `hyalos-ledger/ledger-key.pem` | A regular file owned by you with mode exactly `600`. `hyalos-ledger/` holds the key and `ledger/` and nothing else | `os.ledger_unsafe`, `os.ledger_missing` |
| `<install>` and each program in it | A directory or regular file, not a symbolic link, owned by you or root, writable by neither group nor others | `os.install_unsafe`, `os.binary_missing` |
| `settings` | The four keys above, each once and in its form | `os.not_set_up`, `os.settings_invalid`, `os.notary_unset` |

The engine hands the monitor only what the contract needs: with an effect kind, that kind's one bindings line and its credential file; with questions, the model credential and the transport key. Each goes by an open descriptor, never by its path, the environment or an argument.

## 5. The ledger

If you copied a hand run's ledger in step 4, or the engine already has one, skip this step's `init`: your chain continues, and the key the customer already pinned stays the same. Check it with `hyalos os ledger public | cmp - <kept>/operator.pub`, which prints nothing. A difference means it is another key; never write over `<kept>/operator.pub`. Never run `init` to replace a ledger you lost. On a host that never had one:

```
hyalos os ledger init
```

It makes the key once, and refuses `os.ledger_exists` if `<config>/hyalos-ledger` is not empty. Then, before any run, print the public half for the customer's `hyalos-verify --operator-public`, and record that the new ledger has no links:

```
hyalos os ledger public > <kept>/operator.pub
python3 -I preview/readiness.py chain record <config>/hyalos-ledger/ledger --unused --data <data> > <kept>/links.new.json &&
mv <kept>/links.new.json <kept>/links.json
```

`--unused` also asks the engine's log, and refuses if a hyalOS program was ever signed or run here, or if a hand run's key is in `~/.config/hyalos-spike/`: a ledger that was used is not empty, whatever its directory shows. It cannot see a hand run's key that you moved somewhere else, so never record a key you did not just make as unused. If it refuses, delete `links.new.json`, which is empty. Give `operator.pub` to the customer through a channel of their choosing, never inside a record's folder.

**After your runs,** once the customer has verified the latest record, record the longer chain. `--after` refuses unless the inventory you kept is its unchanged start:

```
python3 -I preview/readiness.py chain record <config>/hyalos-ledger/ledger --after <kept>/links.json --after-sha256 <digest> > <kept>/links.new.json &&
mv <kept>/links.new.json <kept>/links.json
```

If it refuses, `links.json` is as it was: stop, and delete only `links.new.json`. Keep the inventory and its SHA-256, which `chain record` prints, off this host. The next upgrade needs them, and a used ledger with no such record cannot be shown to be whole.

### An older ledger's inventory

A ledger made before `readiness.py` has no inventory. Never make one from the ledger you are about to check: it would only list what is left. Where it can come from depends on the ledger:

- **It has no links.** Run the three lines above that make `<kept>/operator.pub` and an `--unused` inventory, with the engine you have. `--unused` asks the engine's log, so an emptied ledger is refused. The public key must be the one you gave the customer: compare it with theirs.
- **It has links.** Ask the customer for the directory of links their last verification passed on, from their own copy, and run `python3 -I preview/readiness.py chain record <their copy>` on that. The gate then compares your ledger with it, file by file. If they kept no copy, or you made runs they never verified, there is no inventory: keep the install you have.

## 6. Permit `run_program` in your policy

The engine asks Cedar whether a program may run: one request with action `run_program` for the program, whose resource's `name` is `program`, and one for each effect kind its contract may touch, named `effect.<kind>`. Each request's principal is the job and its resource's `repo` is empty. Policies approved before this had no permit for `run_program`, so the run would end `failed os.policy_forbids`. An approval replaces the whole policy, so start from the one in force and add to it: a file that held only the permit below would end every coding job.

```
hyalos policy show
```

If its first line begins `# approved at event`, copy the policy without that line:

```
hyalos policy show | tail -n +2 > <kept>/policy.new.cedar
```

If it says that no policy is approved, start from the starter instead: `hyalos policy starter > <kept>/policy.new.cedar`. Read it, since you are about to approve it. Then add this at the end of the file:

```cedar
permit (principal, action == Action::"run_program", resource)
when { resource.name == "program" || resource.name == "effect.1" };
```

That permits the advisory-triage program, which posts through effect kind 1 (Discord). A permit of `Action::"routine"` covers `run_program` too. Whatever you permit, the shipped baseline still forbids a program whose digest you have not signed (`baseline.program_needs_signature`). Check the file, and see what it changes. With a policy in force, `diff` must show only the lines you added, and perhaps a blank one:

```
hyalos policy check <kept>/policy.new.cedar
hyalos policy show | tail -n +2 | diff - <kept>/policy.new.cedar
```

Then, in your own terminal (a decision):

```
hyalos policy approve <kept>/policy.new.cedar && mv <kept>/policy.new.cedar <kept>/policy.cedar
```

The readiness check looks only for the `run_program` permit, and says nothing of what your coding jobs need. No command asks Cedar without a job, so the readiness check reads the file's text. It takes a permit with the scope `(principal, action, resource)`, whose action is `run_program`, a list that names it, or `in Action::"routine"`, and whose condition is none or `resource.name == "..."` joined by `||`, as above. It refuses a `forbid` that covers `run_program`, and any it cannot read. A policy that says the same another way is refused: write it this way.

## Check that it is ready

Run this before the first task, and again after any change to the install. It reports; it decides nothing, starts no run and changes nothing.

```
python3 -I preview/readiness.py check --set <set> --inventory <kept inventory> --sha256 <digest> --commit <commit> \
  --pins <kept>/pins --enrolled <kept>/enrolled --ledger-public <kept>/operator.pub --policy <kept>/policy.cedar \
  --head <seq:hash> --confirmed webhook --confirmed canary --confirmed clients
```

`<seq:hash>` is the head `hyalos log verify` printed after your last change, from your own record. Three facts it cannot see, so it refuses until you state them. Pass `--confirmed clients` once every MCP client starts the set's engine ([below](#which-engine-a-client-starts)). Pass `--confirmed webhook` once you have looked, in Discord, at which channel the webhook in `<config>/hyalos-os/` posts to and it is the test channel. Pass `--confirmed canary` once the customer has told you `canary status` says `fresh`.

It prints `ok: <check>` for each check, then `ready at <commit>: task advisories` and exits 0. A failure prints the check, what is wrong and whose step it is, and never a value from a file:

| Check | What it looks at | Fix in |
| --- | --- | --- |
| `set`, `PATH` | The set against its inventory, and that `hyalos` on `PATH` is its engine. Nothing in the set is started until it matches | Step 1 |
| `clients` | Your word that no client starts another engine | [Which engine a client starts](#which-engine-a-client-starts) |
| `host` | `/dev/kvm`, Landlock and the seccomp filter, asked of `task-kernel` itself | The host |
| `directories`, `settings` | Yours alone, and the four settings, with `install` the checked set's | Step 3 |
| `customer pins`, `notary listener`, `canary` | The two notary keys against `<kept>/pins`, a connection to `notary_address`, and the customer's word on the canary | The customer |
| `model credential`, `transport enrolment` | Each file's owner, mode and size, `attest pinned`, and `attest link-key` against `<kept>/enrolled` | Step 4 |
| `bindings`, `webhook destination` | The kind 1 line and its credential file's owner, mode and size | Step 4 |
| `ledger key` | `<config>/hyalos-ledger` holds the key and links only, and the key is `<kept>/operator.pub`'s | Step 5 |
| `log head`, `policy` | The log ends at the head you recorded, and the approved policy is your file, with a `run_program` permit in the form step 6 gives and no `forbid` over it | Steps 2 and 6 |
| `task files` | `<config>/hyalos-os/tasks/advisories` names the set's own guest, `contract`, `sdk.py` and `script.py`, in order | [The task setup file](#the-task-setup-file) |

Then check by hand that your shell finds the same engine and ledger:

```
command -v hyalos
hyalos log verify --expect-head <seq:hash>
hyalos os ledger public | cmp - <kept>/operator.pub
```

The first prints the link to `<set>/engine/hyalos`, the second `ok:`, and the third nothing.

### Which engine a client starts

An MCP client keeps the command it was registered with. `hyalos setup agent` registers the engine by its own file, not by the link on your `PATH`, so a client registered from an earlier set goes on starting that set's engine after the link has moved. In your own terminal, in the directory you start Claude Code in:

```
claude mcp list
```

This starts each registered server for a moment to see that it answers, and a starting `hyalos mcp` resumes a task a client started whose runner stopped, which can spend. So do it only when no such task is open; the upgrade's item 6 says how to end one. The `hyalos:` line shows the command. It must be `hyalos mcp`, which follows the link, or `<set>/engine/hyalos mcp`. Options may follow, such as `--harness claude-code`. If it is another file, run `hyalos setup agent` again there (**decision:** it revokes the credential in force and issues a new one), or register `hyalos mcp` as [mcp.md](mcp.md#from-a-client-that-starts-it-stdio) shows. Do not use `claude mcp get`, which can print the credential. Look at every other client's own configuration the same way. An agent credential issued or revoked adds events, so record the log's head again.

## 7. Run it

Each command below is run in your terminal. The guest and the task's files are the checked set's. **Decision** marks a step only the operator runs, with the passphrase; **Customer** marks the customer's step.

1. Fetch the inputs. `<out>` must not exist yet: the connector refuses a path that does.

   ```
   hyalos os fetch <set>/tasks/advisories/packages <out> <set>/tasks/advisories/contract <set>/tasks/advisories/sdk.py <set>/tasks/advisories/script.py --guest <set>/guest/micropython.wasm
   ```

   It reaches OSV, writes the framed inputs to `<out>`, writes no event, and prints `task <64 hex>` and `program <64 hex>`.

2. **Customer.** The customer checks the printed `task` and authorises it at their notary, which must hold a canary pass from the last 24 hours (`canary check`), or it refuses every session:

   ```
   notary authorize --dir <notary directory> --task <printed task> --attempts 1
   ```

   The customer gives you the identifier it prints. It is not a secret. A task authorised before, such as the same inputs fetched again, needs `--again` for a new round; the notary then accepts only the newest round. The notary serves a run under this identifier only when the run's intent names this exact task, so a run over any other inputs is refused before its first session and spends nothing ([ADR-0152](../adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md)).

3. **Decision.** Sign the program the fetch printed. This is needed once per program digest; new inputs under the same contract, code and guest keep the digest.

   ```
   hyalos os sign <printed program>
   ```

   It prints the decision's sequence number. `hyalos os revoke <program>` withdraws it.

4. Run it over the fetched inputs, with the customer's identifier:

   ```
   hyalos os run <set>/guest/micropython.wasm <out> --authorisation <identifier>
   ```

   It prints the task and job ids, the outcome, the reason code, `task`, `program` and the record's path, `<data>/hyalos-os/runs/<job id>/record`, and exits 0 when the job succeeded. Only one run holds the ledger at a time; a second is refused `os.busy`. `--minutes <n>` (default 30) is the deadline; Ctrl-C stops the run and ends the job `failed run.interrupted`.

   A program you have not signed is **held**: the output prints its digest, and the monitor never starts. **Decision:** `hyalos cancel <task>` ends the held task. Then sign the program (step 3) and run step 4 again; the held run spent nothing of the authorisation.

5. Read what the log holds about the run:

   ```
   hyalos os show <task>
   sha256sum <data>/hyalos-os/runs/<job id>/record
   hyalos log verify
   hyalos tasks
   ```

   `os show` prints the task's status, each job's outcome and reason with `descriptor_held`, and the link: the task identity, the program, the record's SHA-256 and the link's outcome. The hash equals `sha256sum`'s. It never opens the record. `hyalos status` and `hyalos result` show an agent-started task (see [Tasks the agent starts](#tasks-the-agent-starts)), and `os show` stays the operator's command for any hyalOS task.

6. **Customer.** The customer verifies the record with their own `hyalos-verify`, never one you hand them ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)). The record and its links are `<data>/hyalos-os/runs/<job id>/record` (with `record.salt` and `record.attest/` beside it) and `<config>/hyalos-ledger/ledger`:

   ```
   env -i PATH=/usr/bin:/bin hyalos-verify <run dir>/record <config>/hyalos-ledger/ledger --operator-public operator.pub --notary-public notary.pub --guest <set>/guest/micropython.wasm
   ```

   `env -i` keeps every `HYALOS_TRUST_*` variable out. The verifier never needs the engine's `events.db`.

## Upgrade an existing install

The install you have stays where it is, and stays in use, until every check here passes. Do it with no job running or waiting (`hyalos tasks`), and with every client that runs `hyalos mcp` closed, so nothing adds an event. Look at your other terminals too: a `hyalos run` in one is a running job.

1. **Try the coding path you have.** Run one job on a disposable test issue ([running-a-job.md](running-a-job.md)) and write down how it ended. If it does not work now, fix that first.
2. **Keep the engine you have.** Copy it to a directory of its own and make the `hyalos` on your `PATH` a link to the copy, so that switching, either way, is one link:

   ```
   now="$(readlink -f "$(command -v hyalos)")"
   mkdir -m 700 ~/hyalos-prior && cp -p "$now" ~/hyalos-prior/hyalos && cmp "$now" ~/hyalos-prior/hyalos &&
   { test ! -e <config>/hyalos-os/settings || cp -p <config>/hyalos-os/settings ~/hyalos-prior/settings; } &&
   { test ! -e <config>/hyalos-os/tasks || cp -pR <config>/hyalos-os/tasks ~/hyalos-prior/tasks; } &&
   chmod 755 ~/hyalos-prior/hyalos && ~/hyalos-prior/hyalos log verify && ln -sfn ~/hyalos-prior/hyalos ~/.local/bin/hyalos
   sha256sum ~/hyalos-prior/hyalos
   ```

   Nothing is copied over an earlier upgrade's `~/hyalos-prior`: if it is there, the block stops, and you use another name. The link changes only once the copy is whole and has verified the log. Replace `~/.local/bin/hyalos` with the path `command -v hyalos` prints. Keep any directory `install =` names now, too. Write the digest down in `<kept>`.
3. **Record the head and take a backup** with the engine you have, as in step 2, and back up the keys apart from it.
4. **Build and check the new set** (step 1). Do not link its engine yet. Build and check [the sandbox image](#the-sandbox-image) from the same clone, and let the new engine look at the host with it:

   ```
   <set>/engine/hyalos doctor --image hyalos-sandbox:<commit>
   ```

   `doctor` must exit 0. A release runs jobs in the image it names by digest, so a host installed from one may have no `hyalos-sandbox:latest` yet.
5. **Hand-run files only:** check the evidence and copy them, as [step 4](#files-from-a-hand-run) says. The originals stay where they are.
6. **Pass the gate.** It checks the set, that no run holds one of the engine's locks and the log has no open task, that the engine you kept is the file you recorded and still the one on `PATH`, that the log ends at your recorded head, that the backup, restored into a private temporary directory, verifies there with both engines, and that the engine you kept could still open the log once the new one has written to it. Then it compares the ledger's key with `<kept>/operator.pub` and its links with `<kept>/links.json`, file by file:

   ```
   python3 -I preview/readiness.py upgrade --set <set> --inventory <kept inventory> --sha256 <digest> --commit <commit> \
     --prior ~/hyalos-prior/hyalos --prior-sha256 <digest of item 2> --backup <backup> --head <seq:hash> --confirmed coding --confirmed keys-backup \
     --ledger-public <kept>/operator.pub --links <kept>/links.json --links-sha256 <digest> --confirmed prior-verification
   ```

   With no hyalOS ledger, replace the last line's options with `--coding-only`. It refuses if there is a ledger, a hand run's key, or a hyalOS program in the log after all. `--confirmed coding` says item 1's job ran as it should. `--confirmed keys-backup` says you have the keys backed up. `--confirmed prior-verification` says the customer verified your latest record against these links with exit 0; a ledger never used has none and needs none.

   `refused: no run in progress: tasks open in the log` gives the numbers of the tasks that never ended. Do not look at one with `hyalos status` or `hyalos result`, which resume a task whose runner stopped. End each with the engine you have:

   | The task | How it ends |
   | --- | --- |
   | A run is still working on it | Let it end. If a client started it and it only waits, for a signature or an authorisation, it has no deadline: `hyalos stop <task>`. Until then the gate says `a run is in progress or waiting` |
   | It is held: `hyalos approvals` lists it | `hyalos cancel <task>` (a decision) |
   | A client started it (there is a `<data>/runs/task-<n>.json`), and nothing runs it: its runner stopped or failed, or its job was held and you approved the hold | `hyalos stop <task>`, then `hyalos run --resume <task>`. Stop comes first, so that the resumed run ends the task and starts no new work |
   | You started it in a terminal (`hyalos run`, `hyalos merge` or `hyalos os run`, and there is no such file), and nothing runs it | It may have no way to end. Once you are sure nothing runs it, pass `--confirmed idle` |

   Ending a task adds events, so repeat item 3: the gate wants the new head, and a backup that ends there.

   `refused: way back` means the log's last event is older than version 27, so the engine you kept is too (step 2 explains). Upgrade to the v0.1.10 release first ([releases.md](releases.md)), start again from item 1 with it, and you have a way back. With `--confirmed one-way` you go on without one: after the switch, a fault is fixed with the new engine or not at all.

   It prints `the switch may go ahead: ...` and exits 0. On `refused:`, **do not switch.** The gate changed nothing, the engine you kept is still the one on `PATH`, and a hand run's originals are where they were. A used ledger with no inventory kept from its last run cannot pass: keep it where it is, with the install that made it. A ledger that does not match its record stays as it is: never repair its links, and never run `hyalos os ledger init` over it. Rehearse on copies while you find out why.
7. **Switch.** Keep the image you have under another name, if there is one, and name the new one `latest`. Point the link at the new engine and, if you have a settings file, set `install = <set>/install` in it:

   ```
   docker tag hyalos-sandbox:latest hyalos-sandbox:prior
   docker tag hyalos-sandbox:<commit> hyalos-sandbox:latest
   ln -sfn <set>/engine/hyalos ~/.local/bin/hyalos
   command -v hyalos
   hyalos log verify --expect-head <seq:hash>
   ```

   Check the head before anything adds an event. Then see [which engine each client starts](#which-engine-a-client-starts), before you open one. If you copied a hand run's files, retire the originals now, so that nothing can add to them:

   ```
   mv ~/.config/hyalos-spike ~/.config/hyalos-spike.retired && mv <launch>/ledger <launch>/ledger.retired
   ```

   `hyalos-spike.retired` still holds the credentials and the ledger's key. Delete it once the customer has verified a record the new engine made on the migrated ledger, and your backup of the key is apart from this host.

   Never start a run by hand again: with its key gone, a hand run makes a new key and a second chain. Then write the settings file (step 3) if you have none.
8. **Try the coding path again** on the same kind of test issue, and compare the outcome with item 1's. Then run `hyalos log verify` and record the new head. A first hyalOS setup continues with steps 3 to 6.

**Going back.** With no job running and every `hyalos mcp` client closed:

1. Ask the engine you kept to open the log as it is now. `log verify` does not show this, since it reads only the decisions; `policy show` reads every event and writes none:

   ```
   ~/hyalos-prior/hyalos policy show > /dev/null; echo $?
   ```

   Anything but `0` means there is no way back: keep the new engine, and fix the fault with it. Do not restore the backup over the log. It would drop what happened since, and the history would have two endings.
2. On `0`, record the head with `hyalos log verify`, then put back the link, the image and the settings:

   ```
   ln -sfn ~/hyalos-prior/hyalos ~/.local/bin/hyalos
   docker tag hyalos-sandbox:prior hyalos-sandbox:latest
   cp -pi ~/hyalos-prior/settings <config>/hyalos-os/settings
   cp -pi ~/hyalos-prior/tasks/* <config>/hyalos-os/tasks/
   hyalos log verify --expect-head <seq:hash>
   ```

   Skip the line for an image, a settings file or task setup files you did not have, and remove a task setup file you did not have: it names the new set.
3. See [which engine each client starts](#which-engine-a-client-starts): it must now be the one you kept. Then try the coding path once more.

The ledger stays where it is, as it is now, and never goes back to an older copy. If you copied a hand run's files, their originals stay retired: `<config>/hyalos-ledger` is the one live chain from the switch on, and a hand run from the originals would fork it.

## Tasks the agent starts

The driving agent can start a task you set up, by name, instead of you running step 7 by hand ([ADR-0156](../adr/0156-an-agent-starts-a-hyalos-task-that-waits.md), [ADR-0158](../adr/0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md), [ADR-0160](../adr/0160-the-agent-started-task-runs-once-signed-and-authorised.md)). Its tools and commands are in [mcp.md](mcp.md#hyalos-tasks-the-agent-starts). Steps 1 to 6 are the same, and so is the rule above: the agent never signs, cancels or authorises.

### The task setup file

For each task the agent may start, write `<config>/hyalos-os/tasks/<name>`. `<name>` is 1 to 32 characters of `a` to `z`, `0` to `9` and `-`. The file holds exactly one `guest <absolute path>` line, then one or more `file <absolute path>` lines, the whole files the connector embeds, in order. Every line ends in a newline, and no path holds `..`. It is not signed: what it names is checked when the program is signed and when the run is admitted. For the advisory-triage task:

```
mkdir -p -m 700 <config>/hyalos-os/tasks
(umask 077 && cd <config>/hyalos-os/tasks && printf 'guest %s\nfile %s\nfile %s\nfile %s\n' <set>/guest/micropython.wasm <set>/tasks/advisories/contract <set>/tasks/advisories/sdk.py <set>/tasks/advisories/script.py > advisories.new && mv advisories.new advisories)
```

After an upgrade, write it again: a file made earlier names the old set's files.

The file must be a regular file you own, mode `600` or `400`, of at most 4,096 bytes. The guest and each whole file must be regular files you own, writable by no one else, and not symbolic links. The directory must be yours and writable by no one else. A name with no file is refused `os.task_unknown`, and any other fault `os.task_unusable`, before anything is fetched. No tool lists the names. Tell the agent which names it may start. For this setup, the one task name is `advisories`.

`<install>` must hold `hyalos-task-start` beside `hyalos-source-osv` and `task-kernel` (step 1). The engine starts it to check the setup file and fetch.

### The agent's path

1. The agent starts the task with `start_os_task` or `hyalos start-os <name> <input-line>...`, giving the input lines (for `advisories`, the package lines). Hyalos fetches once and records `task.created`. The task waits, open, with no job. The reply gives the v1 task id, the hyalOS task identity and the program digest. Only one task per identity may wait at a time (`os.task_waiting`).
2. The agent's user relays the task identity to the customer, who checks it and authorises it at their notary as in step 7.2.
3. **Decision.** You sign the program the reply named, as in step 7.3.
4. The agent hands over the customer's identifier with `pass_authorisation` or `hyalos pass-authorisation <task> <identifier>`. The first well-formed identifier kept stands.
5. Once the program stands and the identifier is kept, the task's runner waits for the ledger, with no limit, and runs one job with no further command. The job has a fixed 30-minute deadline. A program you revoke before the job starts puts the task back to waiting on your signature. One you revoke after the job started ends the job `failed os.program_unsigned`. An agent-started job is never held.
6. The agent reads the end with `job_status` or `hyalos status <task>`, and the result with `job_result` or `hyalos result <task>`. A succeeded run gives the record's SHA-256 and path, for the customer to verify as in step 7.6. `hyalos os show <task>` shows the task as it shows one you started.

A run refused before its job started, for example inputs changed since the start (`os.inputs_changed`) or a policy that forbids the program, starts no job. The task ends, and the agent reads `ended failed (<reason>)`.

**While a task waits.** Its runner holds `runs/task-<id>.lock`, so `hyalos log compact` and `hyalos log prune` refuse until the task ends: until it runs, the agent stops it, or you cancel it. While its program is still unsigned, you may end it with `hyalos cancel <task>` (a decision). After a reboot, a waiting task resumes on the next `hyalos mcp` start or the next status call that names it. The task waits again from where it was, and nothing is fetched again.

**After the customer's `--again`.** A waiting task keeps the first identifier it was given, and the notary accepts only the newest round, so the run would be refused before any session. Cancel the task, or have the agent stop it, and have the agent start it again.

## What the notary checks, and what it does not

At each of a run's sessions the monitor's `attest` sends the notary the run's intent link, the bytes the ledger logged. The notary refuses the session, with the word `task`, unless the link's hash is the run and the task it names is the one the identifier authorises. Then it checks the authorisation: that its identifier is known and is this run's, that it is the task's newest round, and that its budget is not spent ([ADR-0152](../adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md)). So a run over inputs other than those the customer authorised is refused before any session is served: no ticket is spent, no effect is sent, and the run ends `refused:NoAuthorisation` with no record. The notary never sees an input, only the hashes in the intent link.

What the notary cannot check is an operator who lies about the intent: one that sends a link naming the authorised task while running other inputs is served. The audit refuses its record (`the notary was told another run`, or `the ticket's task is not this record's`), so keep the order of the steps anyway: fetch, the customer's check of the printed `task`, then the run over the same `<out>`. Do not change `<out>` between the fetch and the run. The engine copies the guest and inputs before it reads their facts and gives the monitor those copies, so a file changed after the run starts is not the one that runs.

## Run directories

Each run's directory, `<data>/hyalos-os/runs/<job id>/`, holds the copies of the guest and inputs that ran and, after the run, the record. The engine never removes one: they are kept until you remove them. Keep a run's directory until the customer has verified its record and has what they need from it.

## When a run fails

The job ends with a reason code in the log, never the monitor's text, which goes to your terminal only. A refusal before `task.created` writes nothing.

| Code | What to do |
| --- | --- |
| `os.not_set_up`, `os.settings_invalid`, `os.notary_unset` | Fix `settings` (step 3) |
| `os.binary_missing`, `os.kernel_missing`, `os.install_unsafe` | Fix `<install>` (step 1) |
| `os.no_kvm` | Run on a host where `/dev/kvm` opens |
| `os.ledger_missing`, `os.ledger_unsafe` | Move or make the ledger (steps 4 and 5) |
| `os.policy_forbids` | Permit `run_program` and the effect kind (step 6) |
| `os.program_unsigned` (held) | Cancel, sign and run again (step 4) |
| `os.bindings_unusable`, `os.*_credential_missing`, `os.*_credential_unusable`, `os.transport_key_*` | Fix the file (step 4 and its rules) |
| `os.model_credential_refused` | The model credential is not one `attest` sends: measure it (step 4) |
| `os.monitor_failed` | Read the monitor's output in your terminal: a notary that refused or could not be reached, a malformed transport key, or a bad bindings place. `NoAuthorisation` means the notary holds no authorisation for this run: a wrong identifier, an older round, or inputs other than the ones the customer authorised (ADR-0152) |
| `os.deadline`, `run.interrupted` | The deadline passed or you stopped it; every process of the run was stopped |
| `os.monitor_signalled` | The monitor was stopped by the engine's interrupt or deadline, or by a signal; its record is not linked |
| `os.record_unreadable` | The monitor wrote a record the engine cannot read, so it is not linked. Read the run directory |
| `engine.restarted` | A run whose engine was killed was ended by the next `hyalos os run`, or by an agent-started task's runner when it resumed |
| `os.inputs_changed` | An agent-started task's waiting files no longer give the identity it was started with. The task ended with no job: have the agent start it again |
