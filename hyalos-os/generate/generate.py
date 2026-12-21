"""Turns a task contract into its Python SDK (docs/plans/hyalos-kernel-capsules, design.md §2.10).

    python3 -I generate.py <contract> <out>            # writes the SDK to <out>
    python3 -I generate.py --check <contract> <sdk>    # exit 0 only if <sdk> is that SDK

The SDK is a pure function of the contract's bytes: a fixed layout, with members in the contract's
own order. Only the canonical byte form of a contract is accepted, exactly what the monitor's
`Contract::parse` accepts (`hyalos-os/audit/src/contract.rs`), held so by the shared corpus under
`hyalos-os/tasks/corpus/`. Exit 1 refuses a contract or a `--check` mismatch and writes nothing;
exit 2 is a usage error. Standard library only. The monitor never reads this file or its output.
"""

import sys

MAX_CONTRACT = 4096
QUESTION_CEILING = 200
MAX_SCHEMAS = 16
MAX_ID = 255
MAX_CHOICES = 16
# The most values an int type may hold, since its request lists every one (ADR-0142).
MAX_INT_VALUES = 100
MAX_CODE = 2
MAX_ACCEPTED_RECORDS = 4092
MAX_DATA_BYTES = 16777216
MAX_RESULT = 4096
MAX_PROMPT = 512
DEFAULT_INSTRUCTION = b"Answer the question with one value of the given type."
# The effect kinds the host performs, and each one's group and method in the SDK (`EFFECTS.md`).
KINDS = {0: ("notify", "team"), 1: ("chat", "post")}
# CPython 3.12's `keyword.kwlist`, written here so the host's Python cannot change the SDK.
KEYWORDS = (
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
    "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try",
    "while", "with", "yield",
)

INT32_MIN = -(2**31)
INT32_MAX = 2**31 - 1


class Refused(Exception):
    pass


class _Cursor:
    def __init__(self, data):
        self.data = data
        self.at = 0

    def eat(self, literal):
        if self.data.startswith(literal, self.at):
            self.at += len(literal)
            return True
        return False

    def expect(self, literal):
        if not self.eat(literal):
            raise Refused()

    def integer(self):
        """A strict decimal integer, a `-` only before a negative one: no `-0`, no leading zero."""
        negative = self.eat(b"-")
        end = self.at
        while end < len(self.data) and 0x30 <= self.data[end] <= 0x39:
            end += 1
        digits = self.data[self.at:end]
        if not digits or len(digits) > 10 or (len(digits) > 1 and digits[0] == 0x30):
            raise Refused()
        if negative and digits == b"0":
            raise Refused()
        self.at = end
        value = int(digits)
        return -value if negative else value

    def unsigned(self, most):
        value = self.integer()
        if value < 0 or value > 2**32 - 1 or value > most:
            raise Refused()
        return value

    def string(self, least, most, allowed):
        """A string of `least` to `most` bytes, each one `allowed`. Nothing in it needs escaping."""
        self.expect(b'"')
        end = self.data.find(b'"', self.at)
        if end < 0:
            raise Refused()
        text = self.data[self.at:end]
        if not least <= len(text) <= most or not all(allowed(b) for b in text):
            raise Refused()
        self.at = end + 1
        return text.decode("ascii")

    def schema(self):
        self.expect(b'{"id":')
        sid = self.integer()
        if not 0 <= sid <= MAX_ID:
            raise Refused()
        self.expect(b',"name":')
        name = self.string(1, 32, _name_byte)
        if not 0x61 <= ord(name[0]) <= 0x7A:
            raise Refused()
        self.expect(b",")
        if self.eat(b'"prompt":'):
            prompt = self.string(1, MAX_PROMPT, _prompt_byte)
            if prompt.encode("ascii") == DEFAULT_INSTRUCTION:
                raise Refused()
            self.expect(b",")
        self.expect(b'"type":')
        if self.eat(b'"bool"'):
            answer = ("bool",)
        elif self.eat(b'"int","min":'):
            lo = self.integer()
            self.expect(b',"max":')
            hi = self.integer()
            if not INT32_MIN <= lo <= INT32_MAX or not INT32_MIN <= hi <= INT32_MAX or lo > hi:
                raise Refused()
            if hi - lo >= MAX_INT_VALUES:
                raise Refused()
            answer = ("int", lo, hi)
        elif self.eat(b'"choice","choices":['):
            choices = []
            while True:
                choice = self.string(1, 32, _choice_byte)
                if choice in choices:
                    raise Refused()
                choices.append(choice)
                if self.eat(b"]"):
                    break
                self.expect(b",")
            if len(choices) > MAX_CHOICES:
                raise Refused()
            answer = ("choice", tuple(choices))
        else:
            raise Refused()
        self.expect(b"}")
        return sid, name, answer


def _name_byte(b):
    return 0x61 <= b <= 0x7A or 0x30 <= b <= 0x39 or b == 0x5F


def _choice_byte(b):
    return _name_byte(b) or b == 0x2D


def _prompt_byte(b):
    return (0x61 <= b <= 0x7A or 0x41 <= b <= 0x5A or 0x30 <= b <= 0x39) or b in b" ,.?'()_-"


def parse(data):
    """The contract's grants and limits, from its canonical bytes, or `Refused`: what
    `Contract::parse` reads. The limits are `questions`, `records`, `record_bytes`, `bytes` and
    `returns`, named as `Contract`'s fields are; the SDK uses none of them, but a local harness
    takes them from here rather than reading the contract again (hyalos-os/tasks/count)."""
    if len(data) > MAX_CONTRACT:
        raise Refused()
    at = _Cursor(data)
    at.expect(b'{"asks":[')
    asks = []
    if not at.eat(b"]"):
        while True:
            sid, name, answer = at.schema()
            if (asks and asks[-1][0] >= sid) or any(s[1] == name for s in asks):
                raise Refused()
            asks.append((sid, name, answer))
            if at.eat(b"]"):
                break
            at.expect(b",")
    if len(asks) > MAX_SCHEMAS:
        raise Refused()
    at.expect(b',"may_touch":[')
    may_touch = []
    if not at.eat(b"]"):
        while True:
            kind = at.unsigned(2**32 - 1)
            if kind not in KINDS or (may_touch and may_touch[-1] >= kind):
                raise Refused()
            may_touch.append(kind)
            if at.eat(b"]"):
                break
            at.expect(b",")
    limits = {}
    at.expect(b',"questions":')
    limits["questions"] = at.unsigned(QUESTION_CEILING)
    at.expect(b',"code":')
    code = at.unsigned(MAX_CODE)
    at.expect(b',"accepts":{"records":')
    limits["records"] = at.unsigned(MAX_ACCEPTED_RECORDS)
    at.expect(b',"record_bytes":')
    limits["record_bytes"] = at.unsigned(MAX_DATA_BYTES)
    at.expect(b',"bytes":')
    limits["bytes"] = at.unsigned(MAX_DATA_BYTES)
    at.expect(b'},"returns":{"bytes":')
    limits["returns"] = at.unsigned(MAX_RESULT)
    at.expect(b"}}")
    if at.at != len(data):
        raise Refused()
    return asks, may_touch, code, limits


def names(asks):
    """Each schema's SDK name: its own, or, for a Python keyword, `_` appended until it is unused."""
    used = set(name for _, name, _ in asks if name not in KEYWORDS)
    out = []
    for _, name, _ in asks:
        if name in KEYWORDS:
            name += "_"
            while name in used or name in KEYWORDS:
                name += "_"
            used.add(name)
        out.append(name)
    return out


PREAMBLE = '''\
# The hyalOS task SDK, generated by hyalos-os/generate/generate.py from the contract
# {contract}
# Do not edit: regenerate it, and check it with `generate.py --check <contract> <sdk>`. Its one
# public name is `task`, and it holds only what the contract grants. The monitor, not this file,
# refuses anything else.

import _hyalos

_FIRST_DATA = {first}
'''

ASK = """

class _Ask:
"""

ASK_BOOL = """\
    def {name}(self, question):
        return _hyalos.infer({schema}, question.encode()) == 1
"""

ASK_INT = """\
    def {name}(self, question):
        return _hyalos.infer({schema}, question.encode())
"""

ASK_CHOICE = """\
    def {name}(self, question):
        return {choices}[_hyalos.infer({schema}, question.encode())]
"""

GROUP = """

class _{group}:
"""

EFFECT_METHOD = """\
    def {name}(self, body):
        _hyalos.effect({kind}, bytes(body))
"""

TASK = '''

class _Task:
    def read_inputs(self):
        records = []
        index = _FIRST_DATA
        while True:
            record = _hyalos.read(index)
            if record is None:
                return records
            # One native decode, strict UTF-8 in the guest (spikes/438/micropython/strict-utf8.patch)
            # as in CPython: a record that is not UTF-8 is left out before any question.
            try:
                records.append(record.decode())
            except UnicodeError:
                pass
            index += 1

    def finish(self, text):
        _hyalos.finish(text.encode())


task = _Task()
'''


def generate(data):
    """The SDK's bytes for a contract's bytes, or `Refused`."""
    asks, may_touch, code, _ = parse(data)
    out = [PREAMBLE.format(contract=data.decode("ascii"), first=1 + code)]
    if asks:
        out.append(ASK)
        for (schema, _, answer), name in zip(asks, names(asks)):
            if answer[0] == "bool":
                out.append(ASK_BOOL.format(name=name, schema=schema))
            elif answer[0] == "int":
                out.append(ASK_INT.format(name=name, schema=schema))
            else:
                choices = "(" + "".join('"' + c + '", ' for c in answer[1]) + ")"
                out.append(ASK_CHOICE.format(name=name, schema=schema, choices=choices))
    groups = {}
    for kind in may_touch:
        group, method = KINDS[kind]
        groups.setdefault(group, []).append((kind, method))
    for group, methods in groups.items():
        out.append(GROUP.format(group=group[0].upper() + group[1:]))
        for kind, method in methods:
            out.append(EFFECT_METHOD.format(name=method, kind=kind))
    out.append(TASK)
    if asks:
        out.append("task.ask = _Ask()\n")
    for group in groups:
        out.append("task." + group + " = _" + group[0].upper() + group[1:] + "()\n")
    return "".join(out).encode("ascii")


def _read(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except OSError:
        sys.stderr.write("cannot read " + path + "\n")
        sys.exit(2)


def main(argv):
    check = len(argv) == 4 and argv[1] == "--check"
    if not check and (len(argv) != 3 or argv[1].startswith("--")):
        sys.stderr.write("usage: generate.py <contract> <out> | --check <contract> <sdk>\n")
        sys.exit(2)
    contract = _read(argv[2] if check else argv[1])
    try:
        sdk = generate(contract)
    except Refused:
        sys.stderr.write("refused: not a canonical contract\n")
        sys.exit(1)
    if check:
        if _read(argv[3]) != sdk:
            sys.stderr.write("refused: the SDK is not the one this contract generates\n")
            sys.exit(1)
        return
    try:
        with open(argv[2], "wb") as f:
            f.write(sdk)
    except OSError:
        sys.stderr.write("cannot write " + argv[2] + "\n")
        sys.exit(2)


if __name__ == "__main__":
    main(sys.argv)
