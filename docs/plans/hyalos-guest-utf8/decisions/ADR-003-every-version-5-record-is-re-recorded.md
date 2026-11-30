# ADR-003: Every version 5 record is re-recorded; no copy of the old guest is kept

**Status:** accepted (developer, 2026-11-29)

**Proposed by:** author (spec); accepted for the developer by the Facilitator at the spec ADR checkpoint, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

The verifier refuses a guest whose hash differs from the record's (`hyalos-os/audit/src/audit.rs:99-101`). Eight evidence records and the golden triage record name the old guest, and so do eleven version 4 spike records that no build can replay (`context.md` §2, Area E).

## Options

1. **Keep the old guest at a second path** as the verifier input for old records. Rejected: two MicroPython guests in the tree invite loading the wrong one, and no committed record needs the old one once the version 5 records are re-recorded.
2. **Delete the spike records.** Rejected: they are the spike's history, and `capsules_s_01_4_e1` lists them.
3. **Re-record every version 5 record; leave the version 4 spike records as history.** Chosen. `spikes/438/README.md` names the commit whose tree holds the old guest's bytes.

## Decision

Every committed version 5 record that names the old guest is re-recorded with the new one. The eleven version 4 spike records stay byte-for-byte unchanged, and the old guest's bytes are reachable only through git history.

## Consequences

A record written by the old guest outside the repository verifies only with the old bytes, fetched from history. A re-recorded case whose output changes under unicode `str` is listed in the progress file (S-03.5).
