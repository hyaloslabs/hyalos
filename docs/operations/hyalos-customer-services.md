# Keeping the customer's notary and canary running on Linux

This guide is for **the customer**: the person who runs the notary, keeps its canary fresh,
authorises tasks and verifies records ([hyalos-tasks.md](hyalos-tasks.md), "Who does what"). It
puts the notary and the canary check under systemd, so they keep running after you log out and
come back after a reboot, with the same keys and the same authorisations
([ADR-0162](../adr/0162-the-supervised-notary-starts-only-on-existing-state.md)).

It covers Linux with systemd only, and the units are system units: installing them needs root. They
do not work under `systemctl --user`, which can neither run them as another account nor apply their
sandbox. Every command that holds a key, a credential or a decision is
yours, run in your own terminal. The units never authorise a task, never reset the canary and never
issue budget.

## What you need

- `notary` and `canary`, built from the same commit as the operator's set
  ([hyalos-tasks.md](hyalos-tasks.md) step 1, `customer/`), installed at absolute paths outside the
  notary's directory, for example `/opt/hyalos-notary/notary` and `/opt/hyalos-notary/canary`.
- An account the services run as, not root, for example `hyalos-customer`.
- The notary's directory, owned by that account with mode `0700`, for example
  `/var/lib/hyalos-notary`. It will hold the signing key, the transport key, the run sequences, your
  authorisations, the canary state and the session lines.
- Your provider credential in a file outside that directory, owned by the account with mode `0600`,
  for example `/etc/hyalos-canary/credential`. Only `canary check` reads it.
- The operator's transport public key, the hex `attest link-key` printed for them, and the address
  the notary will listen on (`<host>:<port>`), which the operator puts in `notary_address`.

Make the account and both directories once:

```bash
sudo useradd --system --home-dir /var/lib/hyalos-notary --shell /usr/sbin/nologin hyalos-customer
sudo install -d -o hyalos-customer -g hyalos-customer -m 0700 /var/lib/hyalos-notary
sudo install -d -o hyalos-customer -g hyalos-customer -m 0700 /etc/hyalos-canary
```

Then put your credential in `/etc/hyalos-canary/credential` yourself, owned by `hyalos-customer`
with mode `0600`.

## 1. Enrol once, in the foreground

**Already running a notary by hand?** Do not enrol again: a new enrolment makes new keys, which the
operator would have to pin again, and your authorisations would not carry over. Stop the notary you
run by hand, back up its directory with it stopped, and use that directory as it is: either give
its path and its account to `render.py` in step 3 (`--dir`, `--user`), or, with the notary still
stopped, move it to `/var/lib/hyalos-notary` and `sudo chown -R hyalos-customer:hyalos-customer` it.
Then skip to step 2. The keys `notary public --dir <dir>` prints must be the ones the operator
already pins.

Enrolment makes the notary's keys. Do it once, by hand, in a terminal you keep open, as the service
account and without `--existing`:

```bash
sudo -u hyalos-customer /opt/hyalos-notary/notary --listen <host>:<port> \
  --dir /var/lib/hyalos-notary --operator-transport-public <operator hex>
```

It prints `signing <hex>`, `transport <hex>` and `listening <address>`. Keep the first two in your
own record: they are your notary's public keys, which you give the operator for
`notary_signer_public` and `notary_transport_public`, and `signing` is the key you verify records
with. Then stop it with Ctrl-C.

Back up the directory, privately, before you go on. It is the only copy of your keys and of what
has been spent. The units cannot rebuild it, and neither can the operator.

The two keys never change after enrolment, so any backup holds them, and a lost key can always come
back from it. The run sequences are different: they count what each authorisation has spent, and a
session spends before it writes its line in `sessions.log`, so no file dates the last spend. A copy
of the run sequences, or of the whole directory, is safe to restore only if it was taken with the
notary stopped and the notary has not been started since. Any other copy may hand back attempts
already spent and reuse run numbers. In practice, once the notary has served, a lost run sequences
file means a new enrolment.

## 2. Check the canary by hand

```bash
sudo -u hyalos-customer /opt/hyalos-notary/canary check --dir /var/lib/hyalos-notary \
  --credential /etc/hyalos-canary/credential
```

Exit 0 is a pass. Exit 1 means the provider accepted the forged shape, or the state is latched.
Exit 2 is inconclusive or a refusal to start. Fix anything but a pass before you enable the timer.

## 3. Render, check and enable the units

From a checkout at the set's commit:

```bash
python3 -I hyalos-os/notary/systemd/render.py \
  --notary /opt/hyalos-notary/notary --canary /opt/hyalos-notary/canary \
  --dir /var/lib/hyalos-notary --credential /etc/hyalos-canary/credential \
  --listen <host>:<port> --operator-transport-public <operator hex> \
  --user hyalos-customer --out ~/hyalos-units
systemd-analyze verify ~/hyalos-units/*
sudo install -m 0644 ~/hyalos-units/* /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now hyalos-notary.service hyalos-canary.timer
```

`render.py` refuses a relative path, a path with a space, `%`, `$` or a quote, a credential inside
the notary's directory, and the root account, and writes nothing then. It names the option, never
the value.

The three units:

| Unit | What it does |
|---|---|
| `hyalos-notary.service` | Runs `notary --existing`. It restarts on failure, every 10 seconds, until five starts in ten minutes have failed. Then it stays failed until you act |
| `hyalos-canary.service` | One run of `canary check` with your credential file. A failed check is not retried |
| `hyalos-canary.timer` | Starts the check at midnight and noon, and at boot when one was missed |

`--existing` makes the notary start only on the directory you enrolled. If the signing key, the
transport key or the run sequences file is missing, it exits nonzero, names the file and writes
nothing. It never makes a new key.

## 4. Check that it is running

```bash
systemctl is-active hyalos-notary.service          # active
systemctl is-active hyalos-canary.timer            # active
systemctl show hyalos-canary.timer -p LastTriggerUSec
systemctl show hyalos-canary.service -p Result -p ExecMainStatus \
  -p ExecMainStartTimestamp -p ExecMainExitTimestamp
sudo journalctl -u hyalos-notary.service -n 20     # the signing and transport lines
sudo -u hyalos-customer /opt/hyalos-notary/notary public --dir /var/lib/hyalos-notary
sudo -u hyalos-customer /opt/hyalos-notary/canary status --dir /var/lib/hyalos-notary
```

Compare the `signing` and `transport` lines in the journal, and the key `notary public` prints,
with your record. A running service with
other keys is not your notary: stop it.

Read the check and the state separately:

- **The last check** is `Result` and `ExecMainStatus` of `hyalos-canary.service`. It tells you only
  how the last run ended, and only once `ExecMainExitTimestamp` is after `LastTriggerUSec`. An exit
  of 2 can mean the check never got to the provider, such as a missing credential file.
- **Whether the notary will serve** is `canary status`: `fresh` (exit 0) when a pass is at most
  24 hours old, `not fresh` (exit 1) otherwise. Only a recorded pass is fresh. A restart, a failed
  check or an enabled timer gives none.

Do this once after you log out and back in, and once after a reboot, to see the units outlive both.

## What stays yours

These are never in a unit. Run them yourself, as the service account, while the notary runs:

- `notary authorize --dir <dir> --task <task> --attempts <n> [--again]`: your decision for a task
  ([hyalos-tasks.md](hyalos-tasks.md) step 7).
- `notary tickets --dir <dir>`: what has been spent.
- `canary reset --dir <dir>`: the only way out of a latch or a lost state. A reset writes `held`,
  which is not a pass. The next check that passes makes the notary fresh again.

## When the notary will not start

`systemctl status hyalos-notary.service` shows it failed, and the journal shows why:

```
refused: --existing: the transport key (transport.key) is missing from the notary's directory, so nothing was started or written. ...
```

If the whole directory is missing, systemd cannot set up the service's file access and the notary
never runs: the status shows `226/NAMESPACE` instead of this line. Either way the service stops
after five tries and makes nothing. The limit counts every failed start, not only these refusals: a
listen address that is not up yet after a reboot fails the same way. Listen on an address that
exists at boot, or check `systemctl status` after each reboot; `reset-failed` and `start` below
bring it back.

What to put back depends on what the line names, and only that:

| The line names | Put back |
|---|---|
| `signing.key` or `transport.key` | That one file, from any backup of this directory. Leave every other file as it is: the keys never change, and the live run sequences are newer than any backup |
| `sequences`, or that the directory is missing | The file, or the whole directory, only from a backup taken with the notary stopped, if the notary has not been started since. After a whole directory that holds a canary state (`canary` or `canary.init`), also run `canary reset` and a passing `canary check` before you start the service: the restored state can be a pass from before a latch. Without one, the next check is a first check |
| `--existing: … cannot be read` or `cannot be reached`, or `the key file's access is too open` | Nothing. Fix the owner and mode: the service's account owns the directory and its files, with no access for others (`0700` for the directory, `0600` for its files) |
| `cannot use the signing key file`, `cannot use a transport key`, or `the run sequences cannot be read` | The file is there but damaged. Treat it as missing: put back the key from any backup, or the run sequences only from a safe copy, as above |

Then:

```bash
sudo systemctl reset-failed hyalos-notary.service
sudo systemctl start hyalos-notary.service
```

Never start the notary without `--existing` on that directory to get it running: that start makes a
new key, which the operator's pins and your records do not name. Never restore run sequences from
a copy taken before the notary last started, alone or in a whole directory: they may hand back spent
attempts. Without a safe copy, enrol a new notary in a new directory (step 1), give the operator its
new keys, and tell them the old notary's attempts may have been spent.

## Replacing the units or the programs, and going back

Do this with the same directory. Nothing here touches the keys or the sequences.

1. Keep the units and programs you have, for example `/etc/systemd/system/hyalos-*.bak` and the old
   `/opt/hyalos-notary/`.
2. `sudo systemctl stop hyalos-notary.service hyalos-canary.timer`.
3. Install the new programs or the newly rendered units, then `sudo systemctl daemon-reload`.
4. `sudo systemctl start hyalos-notary.service hyalos-canary.timer`, and check step 4 again: the same
   `signing` and `transport` lines, and the same `notary tickets` as before.

To go back, stop both, put the kept units and programs back, `daemon-reload` and start them again.
If you do not know whether a program can read the directory a newer one wrote, leave the services
stopped and ask the operator before you start either.

To stop supervising, `sudo systemctl disable --now hyalos-notary.service hyalos-canary.timer`. The
directory stays as it is.
