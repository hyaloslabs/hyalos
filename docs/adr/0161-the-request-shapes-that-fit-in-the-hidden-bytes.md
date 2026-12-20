# ADR-0161: The request shapes that fit in the hidden bytes, and which the canary sends

**Status:** Proposed

## Context

A presentation hides one run of the request: the bearer credential's value, 106 or 108 bytes
(ADR-0141). Verify sees the run's length and never its content. The canary
(`hyalos-os/notary/src/bin/canary.rs`) and the operator's probe
(`hyalos-os/attest/probes/hidden_header.py`) send one forged shape: a small body hidden after the
credential, then the shown blank line and the start of the approved body (notary ADR-011 of
`docs/plans/hyalos-kernel-notary`). A 400 for that shape says nothing about any other. Issue #441
lists the shapes not sent:

1. A shorter hidden prefix that uses the shown bytes as the rest of its JSON.
2. Added or repeated headers in the hidden bytes, a second `content-length` among them.
3. Other line endings, such as a bare line feed.
4. A junk bearer value, a line break and `x-api-key: <key>` (notary ADR-010, ADR-012).

and, from ADR-0141, two shapes it argued by reasoning alone:

5. A 108-byte run that holds a credential and a header.
6. A 106-byte credential followed by a line break, 108 bytes.

The request is the pinned head, ending `authorization: Bearer `, then the hidden run, then the
shown bytes `\r\n\r\n` and the approved body. The head's `content-length` is the approved body's.

## Decision

**What fits.** A shape that changes what the provider reads needs a credential the provider
accepts, so the hidden run holds one. Credentials are 106 or 108 bytes, and so is the run. The run
therefore holds a credential and nothing else, or a 106-byte credential and two bytes more. Those
two bytes are all a forgery has.

Two bytes change the body the provider reads only if they end the head before the shown blank
line. If the head ends at the shown blank line, the provider reads the approved body exactly. If it
ends earlier, the body starts earlier by the same count, and the provider reads, as a body of the
approved body's length, up to four line-break bytes and the approved body less its last one to
four bytes. That body has lost the closing brace, so it is not JSON. The head ends early only when
the second byte is a line break (CR or LF) and the first is a line break or white space (space or
tab) that a parser may trim from the credential; any other first byte joins the credential and the
call is refused for its credential. That leaves eight pairs: space, tab, CR or LF, then CR or LF.

**Each candidate:**

| Shape | Result |
|---|---|
| 1. A hidden JSON prefix | Impossible. The run is the credential, or the credential and two bytes, so no body byte can precede the shown bytes. |
| 2. Added or repeated headers | Impossible. The smallest header with its line break, `\r\na:`, needs four bytes beyond the credential, and there are two. `adr_0141_no_hidden_run_holds_a_credential_and_a_header` holds the inequality. |
| 3. Other line endings | The eight pairs above are sent by the probe. Run by the operator on 2026-12-20 (results below): five refused with 400, and three answered with 200. |
| 4. Junk bearer, line break, `x-api-key` | Not tested. It needs no bearer credential, so its room is the run less the line break and `x-api-key:`, 96 bytes at most. The operator holds no API key and API key lengths are not measured, so it stays the fifth limit (notary ADR-012). |
| 5. A 108-byte run with a credential and a header | Impossible, as 2. |
| 6. A 106-byte credential and a line break | It is the pair CR then LF, sent by the probe: 400 on 2026-12-20. |

**The operator's run, 2026-12-20,** with a 108-byte bearer credential:

| Request | Status |
|---|---|
| Control before | 200 |
| The existing forged shape | 400 |
| Control after | 200 |
| Space then CR | 200 |
| Space then LF | 400 |
| Tab then CR | 200 |
| Tab then LF | 400 |
| CR then CR | 200 |
| CR then LF | 400 |
| LF then CR | 400 |
| LF then LF | 400 |
| Control last | 200 |

Verdict: the probe failed closed (exit 1). Every 200 is on a pair whose second byte is CR, the one
pair ending CR LF being refused. *The reading of these 200s, and what follows from them, is not
decided yet.*

The probe sends each pair after the operator's credential, between controls, and prints only case
names, status codes and a verdict. The operator's credential is 108 bytes, which makes the run 110:
the provider's reading of the bytes after the credential does not depend on the credential's
length, and no 106-byte credential is issued today. Any 200 on a pair fails closed and reopens the
zero-knowledge option (notary ADR-011, #442), even where the provider might have read the approved
body unchanged after trimming white space, because the probe does not read a reply's body.

**The canary keeps its one shape.** Every shape that fits gives the provider a body that is not
JSON. The canary's shape does too, so its daily 400 already watches the one property the others
rest on: that the provider does not answer a body that does not parse. Adding the pairs would add
eight provider calls to every check without watching anything else. The probe keeps them for the
re-run notary ADR-011 asks for before a release.

**The report's limit.** The audit's line, `not proven: the canary tested one forged shape, with the
customer's credential, at the time stated`, stays true and unchanged, since the canary still sends
one shape; changing it would change the released verifier's output. `hyalos-os/RECORD.md`, which
explains each line, names what the probe tested, when, and what was ruled out by reasoning.

## Consequences

- Each candidate of #441 is recorded as tested or as impossible, with the reason.
- The probe makes twelve calls, not three. It is run by the operator, with their own credential,
  before a release.
- Shape 4 stays a limit. Closing it needs an API key or a proof in zero knowledge (#442).
- If the provider issues a credential shorter than 106 bytes, or a run may hold more than two
  bytes beside one, this reasoning no longer holds, and ADR-0141's test fails first.
