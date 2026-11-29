# ADR-0141: The provider's credential has two pinned lengths, 106 and 108

**Status:** Proposed

## Context

A presentation hides exactly one run of the request it proves: the value of its last header, the
provider's bearer credential. Verify sees that run's length and never its content. So the attest
tool pins the length (`CREDENTIAL_LENGTH`, `hyalos-os/attest/src/lib.rs`, set in issue #394). A
hidden run longer than a credential could carry a line break, a header and a body of the
operator's after the credential, which the provider would read and verify would not show (the
probe `hyalos-os/attest/probes/hidden_header.py`, issue #396). The pin was one number, 106, the
length of the bearer credential when it was measured. Four places hold it:

- the attest tool's check before it sends (`pinned_credential`) and its verify;
- `attest-check`, the reviewer's checker;
- `canary`'s credential check;
- the probe's `HIDDEN`.

The provider now issues bearer credentials (`sk-ant-oat01-…`) of 108 characters. With the one
number, a current credential is refused by `canary check` and by the attest tool, and a
presentation made with one could not verify. Slice 10 of `docs/plans/hyalos-kernel-capsules`
(#517, PR #535) cannot take its measurement until this changes. Every presentation and fixture
already committed was made with a 106-character credential, so moving the one number from 106 to
108 would stop those from verifying.

## Decision

The pin becomes a closed set of lengths, `CREDENTIAL_LENGTHS = [106, 108]`, in
`hyalos-os/attest/src/lib.rs`, with `credential_length(n)` as its test. Each of the four places
takes the set in place of the one number:

- The attest tool sends a bearer credential of either length, and verify accepts a hidden run of
  either length.
- `attest-check` keeps its own copy of the set, since it does not depend on the attest tool. A test
  (`adr_0141_the_lengths_are_the_attest_tools`) holds it equal to the attest tool's, and accepts a
  hidden run of either length.
- `canary` takes a credential of either length.
- The probe's `HIDDEN` is the list `[106, 108]`, which the existing test holds equal to the set.

Any other length is refused, as before, by the same messages. The set is not a setting: whoever is
being checked must not be able to choose it.

The set keeps what the single length gave. To smuggle anything after a credential, a hidden run
must hold a credential, then a line break, then at least a header name and its colon (`a:`): four
bytes more than the credential. The set's largest length, 108, is less than its smallest plus
four, 110. So no hidden run of an allowed length can hold a credential of an allowed length and a
header. The test `adr_0141_no_hidden_run_holds_a_credential_and_a_header` pins that inequality, so
a later length that breaks it fails the build rather than weakening verify.

The set also allows one shape the single length did not: a 106-byte credential followed by a line
break, 108 bytes. The shown blank line then follows it, so the provider ends the head early. It
reads, as a body of the approved body's content-length, a line break and the approved body less its
last two bytes. That is not valid JSON, since it loses the approved body's closing `"}`, so the
provider answers with an error, which verify refuses, never with an answer. Both cases assume, as
the single length did, that no credential the provider accepts is shorter than the set's smallest
length.

The audit report's
`not proven` line already says that the hidden bytes may hold another credential. That is
unchanged: verify could never tell which credential was used, only that the run had a credential's
length.

## Consequences

- A current 108-character credential runs the canary, the attest tool and the probe. Its
  presentations verify, and so does every presentation made with a 106-character credential.
- Verify now accepts a hidden run of two lengths, not one. The ADR's inequality is what keeps that
  from opening the smuggling the pin exists to stop, and a test holds it.
- When the provider changes the length again, the set gains the new length in a new ADR. If the
  inequality then fails, the old length has to be dropped, along with the evidence that depends on
  it, rather than the set simply growing.
- `attest-check` and the attest tool still each carry the set. The test that holds them equal
  replaces nothing else and catches a copy that drifts.
