# ADR-004: The chat effect kind is a Discord incoming webhook

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The second job needs a non-GitHub channel whose credential is narrow, whose reply identifies the message, and whose template stops mentions and links.

## Options

1. **A Slack incoming webhook.** Rejected: it replies only `ok`, so the receipt identifies no message.
2. **A Microsoft Teams webhook.** Rejected: its connectors are being retired in favour of workflows, and its reply identifies no message either.
3. **A Discord incoming webhook, posted with `wait=true`.** Chosen: the reply carries the message id, `allowed_mentions` can turn every mention off, and a code block renders no link.

## Decision

Kind `1` posts one Discord message: a fixed header and the body in a code block, with `allowed_mentions` set to an empty `parse` list. A body holding the fence, not UTF-8, or making the message longer than 2,000 characters is refused `EffectFailed` before any request. The receipt is `discord:` and the message's `id`, digits only. Redirects are refused, and nothing is retried (prd S-04).

## Consequences

The summary must fit in 2,000 characters, so the second job's script keeps it short (prd S-09.1). Whether Discord's rendering really suppresses mentions and links is probed by the developer before the slice that relies on it (prd S-10.1).
