#!/usr/bin/env python3
"""The record counter's local harness (docs/plans/hyalos-preview, Slice 6, S-06.1).

    python3 -I hyalos-os/tasks/count/test_count.py            # every case; exit 0 if all hold
    python3 -I hyalos-os/tasks/count/test_count.py <fixture>  # run script.py on one fixture

A fixture holds one data record per line, each line ending in a newline. The harness takes every
limit from `generate.parse` on the contract's bytes, never from a copy of its own. It bounds the raw
records first, as the monitor does (`Contract::accepts`): their count, each one's bytes and their
total. Then it runs the script against the SDK generated from the contract, with a stub `_hyalos`
that serves the records from the first data record, keeps the one finish and its size within
`returns`, and refuses inference and effects. A refusal names the limit, as the contract names it.

A pass shows the script keeps within its contract on these fixtures. It proves nothing about what
the monitor enforces in a live run: the stub is not the monitor, and the real guest is MicroPython,
not this Python. Standard library only; nothing here reaches the network or Rust.
"""

import importlib.util
import subprocess
import sys
import tempfile
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
GENERATOR = HERE.parent.parent / "generate" / "generate.py"


def load_generator():
    sys.dont_write_bytecode = True  # leave no __pycache__ beside the generator
    spec = importlib.util.spec_from_file_location("hyalos_generate", GENERATOR)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


generate = load_generator()


class Violation(Exception):
    """A limit the run would cross, or a grant it does not have: `<what>: <detail>`."""


def limits_of(contract):
    """The contract's limits and code count, from `generate.parse` on its bytes."""
    try:
        _, _, code, limits = generate.parse(contract)
    except generate.Refused:
        raise Violation("contract: not a canonical contract") from None
    return limits, code


def records_of(fixture):
    if fixture and not fixture.endswith(b"\n"):
        raise Violation("fixture: its last line does not end in a newline")
    return fixture.split(b"\n")[:-1] if fixture else []


def bound(records, limits):
    """The monitor's input check on the raw records, before any is decoded."""
    if len(records) > limits["records"]:
        raise Violation(f"accepts.records: {len(records)} records, the contract accepts "
                        f"{limits['records']}")
    for number, record in enumerate(records, 1):
        if len(record) > limits["record_bytes"]:
            raise Violation(f"accepts.record_bytes: record {number} has {len(record)} bytes, the "
                            f"contract accepts {limits['record_bytes']}")
    total = sum(map(len, records))
    if total > limits["bytes"]:
        raise Violation(f"accepts.bytes: {total} bytes in all, the contract accepts "
                        f"{limits['bytes']}")


def run(sdk, script, records, limits, code):
    """Runs `script` against `sdk` on `records`; the one result's bytes, or `Violation`."""
    first = 1 + code
    calls = []
    finished = []
    # Every violation is kept as well as raised, so a script that catches the exception still
    # fails: the first one kept decides.
    violations = []

    def violated(what):
        violations.append(what)
        raise Violation(what)

    def read(index):
        calls.append(("read", index))
        if index < first:
            violated(f"read: record {index} is not a data record")
        at = index - first
        return records[at] if at < len(records) else None

    def infer(schema, question):
        violated(f"inference: schema {schema} asked; this harness answers no question")

    def effect(kind, body):
        violated(f"effect: kind {kind}; this harness performs no effect")

    def finish(result):
        calls.append(("finish", bytes(result)))
        if finished:
            violated("finish: called a second time")
        if len(result) > limits["returns"]:
            violated(f"returns.bytes: the result has {len(result)} bytes, the contract "
                     f"returns {limits['returns']}")
        finished.append(bytes(result))

    stub = types.ModuleType("_hyalos")
    stub.read, stub.infer, stub.effect, stub.finish = read, infer, effect, finish
    module = types.ModuleType("hyalos")
    saved = {name: sys.modules.get(name) for name in ("_hyalos", "hyalos")}
    sys.modules["_hyalos"] = stub
    try:
        exec(compile(sdk, "hyalos", "exec"), module.__dict__)
        sys.modules["hyalos"] = module
        exec(compile(script, "script.py", "exec"), {"__name__": "__main__"})
    except Violation:
        pass
    except BaseException as error:  # the script's own fault, named by its type only
        violations.append(f"script: raised {type(error).__name__}")
    finally:
        for name, value in saved.items():
            if value is None:
                sys.modules.pop(name, None)
            else:
                sys.modules[name] = value
    if violations:
        raise Violation(violations[0])
    if not finished:
        raise Violation("finish: the script ended without one")
    return finished[0], calls


def check_sdk(contract_path, sdk_path):
    return subprocess.run([sys.executable, "-I", str(GENERATOR), "--check", str(contract_path),
                           str(sdk_path)], capture_output=True, text=True)


def count(contract, sdk, script, fixture):
    """The whole local check of one fixture: the SDK is the contract's, the records are bounded,
    then the script runs. The result, or `Violation`."""
    limits, code = limits_of(contract)
    if generate.generate(contract) != sdk:
        raise Violation("sdk: not the one this contract generates; regenerate it")
    records = records_of(fixture)
    bound(records, limits)
    return run(sdk, script, records, limits, code)


# --- the cases -----------------------------------------------------------------------------------

failures = 0


def expect(case, condition, what):
    global failures
    if not condition:
        failures += 1
        print(f"FAIL {case}: {what}")


def committed(name):
    return (HERE / name).read_bytes()


def finishes(case, contract, sdk, script, fixture, want):
    """The run finishes with `want`; its calls, or [] after a failed assertion."""
    try:
        result, calls = count(contract, sdk, script, fixture)
    except Violation as violation:
        result, calls = f"refused {violation}", []
    expect(case, result == want, f"{result!r}, want {want!r}")
    return calls


def refused(case, contract, sdk, script, fixture, words):
    try:
        result, _ = count(contract, sdk, script, fixture)
        expect(case, False, f"finished {result!r}; want a refusal naming {words}")
    except Violation as violation:
        expect(case, str(violation).startswith(words), f"refused {violation}; want {words}")


def cases(tmp):
    contract, script = committed("contract"), committed("script.py")

    # S-06.1.e1: the SDK generated from the canonical bytes, in temporary storage, is the committed
    # one, and the script finishes once with the count of records the SDK decodes, using no grant.
    case = "s06_1_e1_sdk_generated_and_checked"
    copy = tmp / "contract"
    copy.write_bytes(contract)
    made = subprocess.run([sys.executable, "-I", str(GENERATOR), str(copy), str(tmp / "sdk.py")],
                          capture_output=True, text=True)
    expect(case, made.returncode == 0, f"generate exit {made.returncode}: {made.stderr}")
    sdk = (tmp / "sdk.py").read_bytes() if made.returncode == 0 else b""
    expect(case, sdk == committed("sdk.py"), "the committed SDK is not the generated one")
    checked = check_sdk(HERE / "contract", HERE / "sdk.py")
    expect(case, checked.returncode == 0, f"--check exit {checked.returncode}: {checked.stderr}")

    case = "s06_1_e1_counts_decoded_records"
    fixture = committed("fixtures/packages")
    raw = records_of(fixture)
    expect(case, len(raw) == 9 and sum(1 for r in raw if not _utf8(r)) == 1,
           "the fixture is not nine records with one that is not UTF-8")
    calls = finishes(case, contract, sdk, script, fixture, b"8")
    expect(case, [c[0] for c in calls] == ["read"] * 10 + ["finish"], f"calls {calls}")
    expect(case, [c[1] for c in calls[:10]] == list(range(3, 13)), "reads not from record 3 on")

    case = "s06_1_e1_records_at_the_byte_limits"
    at_limits = records_of(committed("fixtures/at-the-limits"))
    expect(case, {len(r) for r in at_limits} == {64} and sum(map(len, at_limits)) == 512,
           "the fixture is not records of exactly 64 bytes, 512 in all")
    finishes(case, contract, sdk, script, committed("fixtures/at-the-limits"), b"8")

    case = "s06_1_e1_nine_records_fit_the_result"
    finishes(case, contract, sdk, script, committed("fixtures/nine-records"), b"9")

    case = "s06_1_e1_no_other_grant"
    exposed = types.ModuleType("probe")
    sys.modules["_hyalos"] = types.ModuleType("_hyalos")
    try:
        exec(compile(sdk, "hyalos", "exec"), exposed.__dict__)
    finally:
        sys.modules.pop("_hyalos", None)
    public = sorted(n for n in dir(exposed.task) if not n.startswith("_"))
    expect(case, public == ["finish", "read_inputs"], f"the SDK's task holds {public}")
    asker = b"import _hyalos\n_hyalos.infer(0, b'x')\n"
    refused(case, contract, sdk, asker, fixture, "inference:")
    poster = b"import _hyalos\n_hyalos.effect(1, b'x')\n"
    refused(case, contract, sdk, poster, fixture, "effect:")
    twice = b"from hyalos import task\ntask.finish('1')\ntask.finish('2')\n"
    refused(case, contract, sdk, twice, fixture, "finish: called a second time")
    early = b"import _hyalos\n_hyalos.read(1)\n"
    refused(case, contract, sdk, early, fixture, "read: record 1 is not a data record")
    silent = b"from hyalos import task\ntask.read_inputs()\n"
    refused(case, contract, sdk, silent, fixture, "finish: the script ended without one")
    swallowed = (b"import _hyalos\nfrom hyalos import task\ntry:\n    _hyalos.effect(1, b'x')\n"
                 b"except BaseException:\n    pass\ntask.finish('1')\n")
    refused(case, contract, sdk, swallowed, fixture, "effect:")
    broken = b"from hyalos import task\ntask.finish(undefined)\n"
    refused(case, contract, sdk, broken, fixture, "script: raised NameError")

    # S-06.1.e2: one valid bound changed on a canonical copy. The replacement SDK is generated,
    # so the change parses, and the old SDK is then refused as stale.
    case = "s06_1_e2_changed_contract_stale_sdk"
    changed = contract.replace(b'"records":10,', b'"records":11,')
    expect(case, changed != contract, "the bound was not changed")
    (tmp / "changed").write_bytes(changed)
    made = subprocess.run([sys.executable, "-I", str(GENERATOR), str(tmp / "changed"),
                           str(tmp / "changed-sdk.py")], capture_output=True, text=True)
    expect(case, made.returncode == 0, f"the changed contract did not generate: {made.stderr}")
    stale = check_sdk(tmp / "changed", HERE / "sdk.py")
    expect(case, stale.returncode == 1, f"--check of the old SDK exit {stale.returncode}")
    expect(case, stale.stderr == "refused: the SDK is not the one this contract generates\n",
           f"stderr {stale.stderr!r}")
    refused(case, changed, sdk, script, committed("fixtures/packages"), "sdk: not the one")

    # S-06.1.e2: each limit exceeded on its own, and named.
    for case, name, words in [
        ("s06_1_e2_too_many_records", "eleven-records", "accepts.records: 11 records"),
        ("s06_1_e2_record_too_long", "long-record", "accepts.record_bytes: record 1 has 65"),
        ("s06_1_e2_too_many_bytes", "many-bytes", "accepts.bytes: 600 bytes"),
        ("s06_1_e2_result_too_long", "ten-records", "returns.bytes: the result has 2 bytes"),
    ]:
        refused(case, contract, sdk, script, committed("fixtures/" + name), words)

    # The limits are the contract's: raise two of them on a copy and the same fixtures fit.
    case = "s06_1_e2_limits_follow_the_contract"
    wider = contract.replace(b'"records":10,', b'"records":11,').replace(
        b'"returns":{"bytes":1}', b'"returns":{"bytes":2}')
    finishes(case, wider, generate.generate(wider), script, committed("fixtures/eleven-records"),
             b"11")
    refused(case, b"{}", sdk, script, committed("fixtures/packages"), "contract:")


def _utf8(record):
    try:
        record.decode()
        return True
    except UnicodeError:
        return False


def main(argv):
    if len(argv) == 1:
        with tempfile.TemporaryDirectory() as tmp:
            cases(Path(tmp))
        if failures:
            print(f"test-count: {failures} assertion(s) failed")
            return 1
        print("test-count: every case passed")
        return 0
    if len(argv) == 2:
        try:
            fixture = Path(argv[1]).read_bytes()
        except OSError:
            print("cannot read " + argv[1], file=sys.stderr)
            return 2
        try:
            result, _ = count(committed("contract"), committed("sdk.py"),
                              committed("script.py"), fixture)
        except Violation as violation:
            print(f"refused: {violation}", file=sys.stderr)
            return 1
        print("finish: " + result.decode(errors="replace"))
        return 0
    print(__doc__.split("\n\n")[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
