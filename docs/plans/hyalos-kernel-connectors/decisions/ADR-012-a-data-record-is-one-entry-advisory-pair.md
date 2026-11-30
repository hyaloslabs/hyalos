# ADR-012: A data record is one declared entry and one advisory

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (cold-read); accepted by the Facilitator for the developer, who delegated planning checkpoints, in cold-read round 1

## Context

This ADR amends ADR-005. ADR-005 says the connector writes one data record per advisory. Design §2.10 writes one record per (declared entry, advisory) pair, and the cold read (round 1) found the two disagree when one advisory matches two declared entries: the question count, the summary's counts and the 200-record ceiling all depend on which unit is meant.

## Options

1. **One record per distinct advisory, naming the first matching entry.** Rejected: the customer would not see every package the advisory touches.
2. **One record per distinct advisory, listing every matching entry in one field.** Rejected: it adds a list form to the record and to the script for a rare case.
3. **One record per (declared entry, advisory) pair.** Chosen: each record names one package and version the customer declared, as S-06.8 asks.

## Decision

The source connector writes one data record per (declared entry, advisory) pair. The task asks one question per record, and the summary counts records. The connector fails before writing when the records would pass 200 (`QUESTION_CEILING`), as well as when distinct ids pass 200 (design §2.16 A8).

## Consequences

An advisory that matches two declared entries is asked about twice, once per package. The ceiling is stated in one unit, records.
