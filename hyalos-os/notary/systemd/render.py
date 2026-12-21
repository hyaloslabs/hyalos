"""Renders the customer's notary and canary units for one host (ADR-0162).

    python3 -I render.py --notary <path> --canary <path> --dir <path> --credential <path>
        --listen <host:port> --operator-transport-public <hex> --user <name> [--group <name>]
        --out <new directory>

Every path must be absolute and plain, so the units name no relative path, no systemd
specifier, no variable and nothing a shell or systemd would split. The credential file must lie
outside the notary's directory, which the units let the services write. The user may not be root.
The output directory must not exist; it is made with the three units in it, or not at all.

Exit 0 prints the rendered files. Exit 1 is a refusal, naming the option and never a value. It
reads no key and no credential: it only writes their paths.
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TEMPLATES = {
    "hyalos-notary.service": "hyalos-notary.service.in",
    "hyalos-canary.service": "hyalos-canary.service.in",
    "hyalos-canary.timer": "hyalos-canary.timer.in",
}
PATHS = ("notary", "canary", "dir", "credential")
OPTIONS = PATHS + ("listen", "operator-transport-public", "user", "group", "out")
PLAIN_PATH = re.compile(r"/[A-Za-z0-9._+/-]*\Z")
NAME = re.compile(r"[a-z_][a-z0-9_-]{0,31}\Z")
HOST_PORT = re.compile(r"(?:[A-Za-z0-9.-]+|\[[0-9A-Fa-f:.]+\]):([0-9]{1,5})\Z")
HEX = re.compile(r"(?:[0-9a-f]{2}){16,512}\Z")


class Refused(Exception):
    pass


def arguments(argv):
    given = {}
    rest = list(argv)
    while rest:
        flag = rest.pop(0)
        name = flag[2:] if flag.startswith("--") else None
        if name not in OPTIONS or name in given or not rest:
            raise Refused("usage: see the top of render.py")
        given[name] = rest.pop(0)
    given.setdefault("group", given.get("user"))
    missing = [name for name in OPTIONS if given.get(name) is None]
    if missing:
        raise Refused(f"--{missing[0]} is required")
    return given


def plain_path(name, value):
    parts = value.split("/")[1:]
    # An empty part is a trailing or doubled slash, or the root itself.
    if not PLAIN_PATH.match(value) or any(part in ("", ".", "..") for part in parts):
        raise Refused(f"--{name} must be a plain absolute path")
    return value


def checked(given):
    for name in PATHS + ("out",):
        plain_path(name, given[name])
    directory = given["dir"]
    if given["credential"] == directory or given["credential"].startswith(directory + "/"):
        raise Refused("--credential must lie outside the notary's directory")
    for name in ("notary", "canary"):
        if given[name] == directory or given[name].startswith(directory + "/"):
            raise Refused(f"--{name} must lie outside the notary's directory")
    port = HOST_PORT.match(given["listen"])
    if not port or not 1 <= int(port.group(1)) <= 65535:
        raise Refused("--listen must be <host>:<port>")
    if not HEX.match(given["operator-transport-public"]):
        raise Refused("--operator-transport-public must be the operator's key in lowercase hex")
    for name in ("user", "group"):
        if not NAME.match(given[name]):
            raise Refused(f"--{name} must be a plain account name")
        if given[name] == "root":
            raise Refused(f"--{name} must not be root")
    if os.path.lexists(given["out"]):
        raise Refused("--out must not exist yet")
    return given


def render(given):
    values = {
        "NOTARY": given["notary"],
        "CANARY": given["canary"],
        "DIR": given["dir"],
        "CREDENTIAL": given["credential"],
        "LISTEN": given["listen"],
        "OPERATOR_TRANSPORT_PUBLIC": given["operator-transport-public"],
        "USER": given["user"],
        "GROUP": given["group"],
    }
    rendered = {}
    for unit, template in TEMPLATES.items():
        with open(os.path.join(HERE, template), encoding="utf-8") as file:
            text = file.read()
        unknown = set(re.findall(r"@([A-Z_]+)@", text)) - set(values)
        if unknown:
            raise Refused(f"{template} holds a placeholder render.py does not fill")
        text = re.sub(r"@([A-Z_]+)@", lambda found: values[found.group(1)], text)
        if "@" in text:
            raise Refused(f"{template} holds an @ render.py does not fill")
        rendered[unit] = text
    return rendered


def write(out, rendered):
    staging = out + ".rendering"
    os.mkdir(staging, 0o755)
    try:
        for unit, text in rendered.items():
            descriptor = os.open(
                os.path.join(staging, unit), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644
            )
            # The mode is set, not left to the umask: systemd units are 0644.
            os.fchmod(descriptor, 0o644)
            with os.fdopen(descriptor, "w", encoding="utf-8") as file:
                file.write(text)
        os.rename(staging, out)
    except BaseException:
        for unit in rendered:
            try:
                os.unlink(os.path.join(staging, unit))
            except FileNotFoundError:
                pass
        os.rmdir(staging)
        raise


def main(argv):
    try:
        given = checked(arguments(argv))
        rendered = render(given)
        write(given["out"], rendered)
    except Refused as refusal:
        print(f"refused: {refusal}", file=sys.stderr)
        return 1
    except OSError as error:
        print(f"refused: cannot write --out ({error.strerror})", file=sys.stderr)
        return 1
    for unit in TEMPLATES:
        print(os.path.join(given["out"], unit))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
