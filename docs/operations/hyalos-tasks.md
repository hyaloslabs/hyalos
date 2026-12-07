# hyalOS tasks: running one from the engine

How to set up the engine to run a hyalOS task as a step, and how to run the first one: the OSV advisory-triage task in `hyalos-os/tasks/advisories/`. The reasons are in [ADR-0148](../adr/0148-schema-27-signed-programs-and-linked-records.md) (signed programs and linked records), [ADR-0149](../adr/0149-the-run-program-action-and-the-program-signature-rule.md) (the `run_program` action), [ADR-0150](../adr/0150-hyalos-is-set-up-in-v1s-config-directory.md) (setup in the config directory) and [ADR-0151](../adr/0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md) (credentials by descriptor). What the engine now trusts is in [hyalos-engine-trust.md](../security/hyalos-engine-trust.md). This page is the procedure.

`<config>` is the engine's config directory (`$HYALOS_CONFIG_DIR`, else `$XDG_CONFIG_HOME/hyalos`, else `~/.config/hyalos`) and `<data>` its data directory (`$HYALOS_DATA_DIR`, else `$XDG_DATA_HOME/hyalos`, else `~/.local/share/hyalos`). `<install>` is the directory you install the hyalOS programs into.

## Who does what

Three kinds of step. Do each in your own terminal. Never give the driving agent a step that needs a passphrase, a credential or a decision.

| Who | Steps |
| --- | --- |
| **The operator, decisions** (each asks for your passphrase and is signed by `operator.key`) | `hyalos policy approve` of a policy that permits `run_program`; `hyalos os sign <program>`; `hyalos cancel <task>` for a held run |
| **The operator, setup and runs** (no decision) | building the install, `hyalos log backup`, writing `settings`, moving the `hyalos-spike` files, `hyalos os ledger init` and `public`, `hyalos os fetch`, `hyalos os run`, `hyalos os show` |
| **The customer** | keeping a fresh canary pass on their notary, running the notary, `notary authorize` of the task `hyalos os fetch` printed, and verifying the record with their own `hyalos-verify` ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)) |

When no outside customer is available, the operator may run the notary and authorise as the customer. The record then shows the mechanism, not independence, and its evidence must say so.

## 1. Build the install

Build the hyalOS programs in release mode, with no `--features`, into a target directory of their own:

```
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml --target-dir <build dir>
rustup target add x86_64-unknown-none
(cd hyalos-os/kernel-image && cargo build --release --locked --target-dir <build dir>/kernel)
```

Never point `install` at `hyalos-os/target/release`, and never copy from it: the test commands build there with test features (`test-trust`, `test-switches`), and a monitor or verifier built that way trusts a stand-in log. Use a `<build dir>` no test command uses.

Copy the programs into `<install>`, owned by you or root and writable by neither group nor others:

```
install -d -m 755 <install>
cd <build dir>/release
install -m 755 task-kernel attest hyalos-source-osv hyalos-task-start hyalos-effect-discord hyalos-effect-github hyalos-verify <install>/
install -m 755 <build dir>/kernel/x86_64-unknown-none/release/hyalos-kernel <install>/hyalos-kernel
```

The engine starts `task-kernel`, `attest`, `hyalos-kernel`, `hyalos-source-osv` and `hyalos-task-start` from `<install>` only, never from `PATH`. `hyalos-task-start`, which checks a task an agent starts and fetches its data, starts `hyalos-source-osv` and `task-kernel` from its own directory, so the three go side by side. The monitor takes each effect tool only from its own directory, so `hyalos-effect-discord` (kind 1) and `hyalos-effect-github` (kind 0) go beside it. A missing program is refused `os.binary_missing`, and one with the wrong owner or mode `os.install_unsafe`, before anything is written.

## 2. Back up the log

The first `hyalos os run` writes schema 27 events. A `hyalos` binary built before them refuses a log that holds one, so rolling back means keeping the new binary or restoring a backup taken before the first run. Take one now:

```
hyalos log backup <new-file>
```

Keep it where the engine host cannot write, as [keys-and-recovery.md](keys-and-recovery.md) says.

## 3. Write the settings file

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

No run step reads either key back from the notary. Any other line, a key given twice or a value outside its form is refused `os.settings_invalid`, naming the key or the line's number and never its value. A missing notary key is `os.notary_unset`. Check the file with `hyalos os ledger public` (step 5), which loads it first.

## 4. Move the `hyalos-spike` files

If you ran hyalOS by hand, your files are in `~/.config/hyalos-spike/`. The engine never reads that directory, and a bindings line that names a file there is refused. Move each file yourself. No agent reads, prints or moves a credential.

```
mkdir -p -m 700 <config>/hyalos-os <config>/hyalos-ledger
```

| `~/.config/hyalos-spike/` | Goes to | The command that checks it |
| --- | --- | --- |
| `anthropic.key` | `<config>/hyalos-os/model.key` | `<install>/attest pinned < <config>/hyalos-os/model.key; echo $?` prints `0`, and the length check below prints 106 or 108 |
| `operator-transport.key` | `<config>/hyalos-os/transport.key` | `stat -c '%U %a %s' <config>/hyalos-os/transport.key` shows you, `600` and at most 4,096 bytes; `attest` reads the key during `hyalos os run` |
| `bindings` | `<config>/hyalos-os/bindings`, with only its third field rewritten (below) | `hyalos os run`, which refuses `os.bindings_unusable` |
| each credential file `bindings` names, such as `discord.webhook` | `<config>/hyalos-os/<the same file name>` | `hyalos os run`, which refuses `os.effect_credential_missing` or `os.effect_credential_unusable` |
| `ledger-key.pem` | `<config>/hyalos-ledger/ledger-key.pem`, moved together with `ledger/` | `hyalos os ledger public` prints its public half (step 5) |
| `ledger/` | `<config>/hyalos-ledger/ledger/` | the same; `hyalos-verify` takes this directory as the record's links |
| `notary.pub` | Nowhere in `<config>`: it is the customer's, the notary's signing key from their own record, given to `hyalos-verify --notary-public` | none on the engine's side |

`provider.keys` is not touched: it stays the broker's. Leave the customer's own notary files where the customer keeps them.

```
mv ~/.config/hyalos-spike/anthropic.key <config>/hyalos-os/model.key
mv ~/.config/hyalos-spike/operator-transport.key <config>/hyalos-os/transport.key
mv ~/.config/hyalos-spike/bindings <config>/hyalos-os/bindings
mv ~/.config/hyalos-spike/discord.webhook <config>/hyalos-os/discord.webhook
mv ~/.config/hyalos-spike/ledger-key.pem <config>/hyalos-ledger/ledger-key.pem
mv ~/.config/hyalos-spike/ledger <config>/hyalos-ledger/ledger
chmod 600 <config>/hyalos-os/* <config>/hyalos-ledger/ledger-key.pem
```

Moving `transport.key` keeps the key, so a notary that already enrolled it (`--operator-transport-public`) still knows you. On a new host, run `<install>/attest link-key <config>/hyalos-os/transport.key` and give its output to the customer for their notary's `--operator-transport-public`.

**The model credential must be 106 or 108 bytes.** `attest` sends only the bearer credential at a length it is pinned to ([ADR-0141](../adr/0141-the-provider-credential-has-two-pinned-lengths.md)). Measure the value `attest` reads, the first non-blank line after any `=`, with quotes and spaces trimmed, by a command that prints only its length:

```
awk 'NF { sub(/^[^=]*=/, ""); gsub(/^[ \t"\047]+|[ \t"\047]+$/, ""); print length($0); exit }' <config>/hyalos-os/model.key
```

If it prints anything but 106 or 108, stop: the pinned lengths would need a new ADR. `attest pinned` refuses such a key, and `hyalos os run` ends the job `failed os.model_credential_refused` before the monitor starts.

**Rewrite the bindings.** Each line is `<kind> <place> <credential path>`. After the move, rewrite only the third field of each line to `<config>/hyalos-os/<the same file name>`, and leave the kind and the place as they are:

```
cd <config>/hyalos-os
(umask 077 && awk -v store="$PWD" '{ n = split($3, part, "/"); print $1, $2, store "/" part[n] }' bindings > bindings.new) && mv bindings.new bindings
awk '{ print $3 }' bindings | xargs stat -c '%n %U %a %s'
```

The last line prints each credential's path, owner, mode and size, never its contents. A path outside `<config>/hyalos-os/`, or with a `..`, is refused `os.bindings_unusable`, so a file left in `~/.config/hyalos-spike/` is never used.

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

If you moved `ledger-key.pem` and `ledger/` in step 4, skip `init`: your chain continues, and the key the customer already pinned stays the same. On a host with no ledger:

```
hyalos os ledger init
```

It makes the key once, and refuses `os.ledger_exists` if `<config>/hyalos-ledger` is not empty. Then print the public half for the customer's `hyalos-verify --operator-public`, before any run it will verify:

```
hyalos os ledger public > operator.pub
```

Give it to the customer through a channel of their choosing, never inside a record's folder. If you moved a ledger, `cmp` it with the `operator.pub` the customer already holds: a difference means the wrong key was moved.

## 6. Permit `run_program` in your policy

The engine asks Cedar whether a program may run: one request with action `run_program` for the program, whose resource's `name` is `program`, and one for each effect kind its contract may touch, named `effect.<kind>`. Each request's principal is the job and its resource's `repo` is empty. Policies approved before this had no permit for `run_program`, so the run would end `failed os.policy_forbids`. Add this to your policy file:

```cedar
permit (principal, action == Action::"run_program", resource)
when { resource.name == "program" || resource.name == "effect.1" };
```

That permits the advisory-triage program, which posts through effect kind 1 (Discord). A permit of `Action::"routine"` covers `run_program` too. Whatever you permit, the shipped baseline still forbids a program whose digest you have not signed (`baseline.program_needs_signature`). Then, in your own terminal (a decision):

```
hyalos policy approve <policy file>
```

## 7. Run it

Each command below is run in your terminal from the repository root. **Decision** marks a step only the operator runs, with the passphrase; **Customer** marks the customer's step.

1. Fetch the inputs. `<out>` must not exist yet: the connector refuses a path that does.

   ```
   hyalos os fetch hyalos-os/tasks/advisories/packages <out> hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py --guest spikes/438/guests/micropython.wasm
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
   hyalos os run spikes/438/guests/micropython.wasm <out> --authorisation <identifier>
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

   `os show` prints the task's status, each job's outcome and reason with `descriptor_held`, and the link: the task identity, the program, the record's SHA-256 and the link's outcome. The hash equals `sha256sum`'s. It never opens the record. `hyalos status` and `hyalos result` do not show a hyalOS task.

6. **Customer.** The customer verifies the record with their own `hyalos-verify`, never one you hand them ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)). The record and its links are `<data>/hyalos-os/runs/<job id>/record` (with `record.salt` and `record.attest/` beside it) and `<config>/hyalos-ledger/ledger`:

   ```
   env -i PATH=/usr/bin:/bin hyalos-verify <run dir>/record <config>/hyalos-ledger/ledger --operator-public operator.pub --notary-public notary.pub --guest spikes/438/guests/micropython.wasm
   ```

   `env -i` keeps every `HYALOS_TRUST_*` variable out. The verifier never needs the engine's `events.db`.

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
| `engine.restarted` | A run whose engine was killed was ended by the next `hyalos os run` |
