# ADR-005: The second job is dependency-advisory triage over OSV

**Status:** accepted (developer, 2026-11-30); amended by ADR-012, a data record is one declared entry and one advisory

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The parent lists a second, non-GitHub job as untested and leaves its choice to this pack. The capsules design checked the field list against a support mailbox.

## Options

1. **A support mailbox.** Rejected: mail access reads the whole mailbox and can send as the user, it puts third parties' mail in a record every verifier replays, and real sorting wants one effect per message (README Ruled out).
2. **A model-free job.** Rejected: today's audit refuses a record with no attested answer, and it would not exercise the model path.
3. **Triage of OSV advisories for a customer's declared packages, posting one summary to a chat channel.** Chosen: public data, no source credential, a narrow effect credential, and a vendor-to-customer use that fits the parent's between-organisations claim.

## Decision

The source connector queries OSV for each declared package and version and writes one data record per advisory: its id, package and version, severity or `-`, and summary. The script asks each advisory one `choice` (`patch-now`, `patch-this-week`, `track`) and posts the counts and the `patch-now` ids through kind `1`. With no advisory, the connector writes no file and exits with its own status, so no run starts (prd S-06, S-09).

## Consequences

The declared list stays outside the inputs; a package with no advisory leaves no trace in the record. The customer sees which packages had advisories in what they authorise. Nothing proves OSV served these replies, which the report states (ADR-007).
