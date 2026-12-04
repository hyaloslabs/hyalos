# The advisories task, run live

This folder is the evidence of one live run of the dependency-advisory triage task
(`hyalos-os/tasks/advisories/`) on a KVM host, with a real model, a real notary and the real Discord
binding (Slice 11 of `docs/plans/hyalos-kernel-connectors`). The run read the committed
`tasks/advisories/fetched.input`, copied here byte for byte as `advisories.input`, asked one
`priority` question per (declared entry, advisory) pair, and posted one summary through effect
kind `1`.

The developer held both the operator's and the customer's roles for this run.
The developer wrote the bindings for this run.
The developer authorised the task identity that task printed.
This record shows the mechanism, not independence.
A verifier must confirm operator.pub through a separate channel, never from this folder.

| File | What it is |
|---|---|
| `live.record`, `live.record.salt`, `live.record.attest/` | The record, its salt and the notary's presentations |
| `ledger/` | The run's chain links, each with the public log's reply and any timestamp |
| `advisories.input` | The run's inputs: the committed `fetched.input` |
| `packages` | The declared package list |
| `notary.pub` | The notary's public key, as `notary public` printed it |
| `operator.pub` | The operator's public key, derived from the run's own `ledger-key.pem` |
| `live.record.report` | The audit report |
