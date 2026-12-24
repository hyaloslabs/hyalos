#!/usr/bin/env python3
"""Checks a Hermes Agent profile and the evidence of its check against Hyalos, before a submission.

    python3 -I preview/hermes_check.py profile <config.yaml>
    python3 -I preview/hermes_check.py probe --version <file> --sdk <x.y.z> --test <file>
        [--log <agent.log> [--log-from <bytes>]]
    python3 -I preview/hermes_check.py absent <value-file> <path>... [--skip <path>]...

Slice 5 of docs/plans/hyalos-preview (S-05.1); the guide is docs/operations/hermes.md. The
operator runs it in their own terminal. It decides nothing, starts nothing and changes nothing.

`profile` reads the profile's config.yaml, which Hermes rewrites itself, so it needs PyYAML: run it
with Hermes's own Python. It refuses unless the model is offered `start_os_task`, `job_status` and
`job_result` from the `hyalos` server and nothing else: no built-in toolset (no terminal, no file
tools) on any platform Hermes 1.0.8 knows, no plugin, no tool search bridge, no sampling, no
setting it does not know, and never `pass_authorisation`. The server
speaks MCP 2026-07-28 only (`protocol: stateless`), on loopback or as `hyalos mcp`, and the
credential is named as `${NAME}`, never written in.

`probe` reads what `hermes --version` and `hermes -p <profile> mcp test hyalos` printed, the MCP
SDK version in Hermes's Python, and, if given, the part of the profile's `logs/agent.log` the test
wrote. It prints one line, `Hermes Agent <v> (upstream <c>), MCP SDK <v>, <n> of <n> tools:
<verdict>`, and exits 0 only for `supported`: 1 for `unsupported` (the client opened with
`initialize`, which the server refuses, ADR-0073), 2 for `stop` (the evidence does not say).

`absent` looks for a dummy value, read from a file so it is never on a command line, in every file
under the paths, as raw bytes, and names the files that hold it, never the value. A link or a file
it cannot read is refused, not vouched for. Exit 0 only when every file was read and none holds it.

Each refusal is `refused: <check>: <what>`, never a value a file holds.
"""

import argparse
import os
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True

# The engine's tools (core/hyalos/src/tools_cmd.rs, COMMANDS); test_hermes.py holds the two equal.
SERVER_TOOLS = frozenset({
    "list_tasks", "start_job", "job_status", "job_result", "list_approvals", "list_learnings",
    "start_os_task", "pass_authorisation",
})
# What the profile offers the model: start, status and result (design.md §2, Client actions).
ALLOWED = frozenset({"start_os_task", "job_status", "job_result"})
TOOLSET = "mcp-hyalos"
# Hermes 1.0.8's platforms: the 14 in hermes_cli/platforms.py and the 11 more its bundled platform
# plugins register (get_all_platforms() in the published image). A platform with no row in
# platform_toolsets gets its default toolset, hermes-<platform>, with the terminal and file tools,
# so every one needs a row. Hermes has no catch-all row.
PLATFORMS = ("cli", "telegram", "discord", "slack", "whatsapp", "whatsapp_cloud", "signal",
             "bluebubbles", "email", "mattermost", "matrix", "webhook", "api_server", "cron",
             "a2a", "buzz", "google_chat", "irc", "line", "ntfy", "photon", "raft", "simplex", "sms",
             "teams")
# Plugins Hermes 1.0.8 puts into plugins.enabled when plugins.disabled does not name them.
DISABLED_PLUGINS = frozenset({"hermes-mobile-app-connector", "qqbot", "weixin"})
# The settings the server's entry may hold, and its `tools` map. Anything else is refused, so a
# setting that would widen what the model is offered fails until this check knows it.
SERVER_KEYS = frozenset({"url", "headers", "command", "args", "env", "protocol", "sampling",
                         "tools", "enabled", "events", "auth", "timeout", "connect_timeout"})
TOOLS_KEYS = frozenset({"include", "prompts", "resources"})
REFERENCE = re.compile(r"\$\{[A-Z_][A-Z0-9_]*\}\Z")
URL = re.compile(r"http://(127\.0\.0\.1|\[::1\]):[0-9]{1,5}/mcp\Z")
ENGINE = re.compile(r"(hyalos|/.+/engine/hyalos)\Z")
PATH_ENV = frozenset({"HYALOS_DATA_DIR", "HYALOS_CONFIG_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
                      "HOME", "PATH"})
VERSION = re.compile(r"Hermes Agent v([0-9]+\.[0-9]+\.[0-9]+) .*?upstream ([0-9a-f]{7,40})\b")
SEMVER = re.compile(r"([0-9]+)\.([0-9]+)\.([0-9]+)\Z")
ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
FALLBACK = ("falling back to legacy initialize", "completing handshake at")
REFUSED = "this server speaks the stateless revision only"
DUMMY = re.compile(r"[A-Za-z0-9._-]{16,256}\Z")


def credentials_written(node):
    """Whether any string in the parsed profile holds an agent credential itself."""
    if isinstance(node, dict):
        return any(credentials_written(k) or credentials_written(v) for k, v in node.items())
    if isinstance(node, list):
        return any(credentials_written(v) for v in node)
    return isinstance(node, str) and "hyalos-agent-" in node


def profile_faults(doc):
    """What keeps a parsed profile from offering the model only the three Hyalos tools."""
    if not isinstance(doc, dict):
        return ["the file is not a YAML mapping"]
    out = []
    if credentials_written(doc):
        out.append("a credential is written into the profile: keep it in the profile's .env and "
                   "name it as ${NAME}")
    servers = doc.get("mcp_servers")
    if not isinstance(servers, dict) or set(servers) != {"hyalos"}:
        out.append("mcp_servers must hold the hyalos server and no other")
        servers = servers if isinstance(servers, dict) else {}
    hy = servers.get("hyalos")
    if not isinstance(hy, dict):
        out.append("mcp_servers.hyalos is missing")
        hy = {}
    if hy.get("protocol") != "stateless":
        out.append("mcp_servers.hyalos.protocol must be stateless (MCP 2026-07-28, ADR-0073)")
    if hy.get("enabled", True) is not True:
        out.append("mcp_servers.hyalos must not be disabled")
    if hy.get("events", False) is not False:
        out.append("mcp_servers.hyalos.events must be off")
    if hy.get("auth") is not None:
        out.append("mcp_servers.hyalos.auth must be absent: the credential is a bearer you issued")
    if set(hy) - SERVER_KEYS:
        out.append("mcp_servers.hyalos holds a setting this check does not know")
    if hy.get("sampling") != {"enabled": False}:
        out.append("mcp_servers.hyalos.sampling must be exactly {enabled: false}")
    tools = hy.get("tools")
    tools = tools if isinstance(tools, dict) else {}
    if set(tools) - TOOLS_KEYS:
        out.append("mcp_servers.hyalos.tools holds a setting this check does not know")
    include = tools.get("include")
    if not (isinstance(include, list) and all(isinstance(t, str) for t in include)
            and len(include) == len(ALLOWED) and set(include) == ALLOWED):
        out.append("mcp_servers.hyalos.tools.include must be exactly start_os_task, job_status, "
                   "job_result: pass_authorisation stays with the agent's user")
    if tools.get("prompts") is not False or tools.get("resources") is not False:
        out.append("mcp_servers.hyalos.tools.prompts and .resources must be false")
    has_url, has_command = "url" in hy, "command" in hy
    if has_url == has_command:
        out.append("mcp_servers.hyalos needs exactly one of url (Hermes in Docker) and command")
    elif has_url:
        out += http_faults(hy)
    else:
        out += stdio_faults(hy)
    toolsets = doc.get("platform_toolsets")
    if (not isinstance(toolsets, dict) or any(p not in toolsets for p in PLATFORMS)
            or any(v != [TOOLSET] for v in toolsets.values())):
        out.append(f"platform_toolsets must give each of {', '.join(PLATFORMS)}, and any other "
                   f"platform listed, only [{TOOLSET}]: a platform with no row gets its default, "
                   "with the terminal and file tools")
    plugins = doc.get("plugins")
    disabled = plugins.get("disabled") if isinstance(plugins, dict) else None
    if (not isinstance(plugins, dict) or plugins.get("enabled") != []
            or not isinstance(disabled, list) or not all(isinstance(n, str) for n in disabled)
            or not DISABLED_PLUGINS <= set(disabled)):
        out.append("plugins.enabled must be [] and plugins.disabled must name "
                   f"{', '.join(sorted(DISABLED_PLUGINS))}: a plugin adds toolsets of its own, and "
                   "Hermes turns those on unless they are disabled")
    search = doc.get("tools").get("tool_search") if isinstance(doc.get("tools"), dict) else None
    if not isinstance(search, dict) or search.get("enabled") != "off":
        out.append('tools.tool_search.enabled must be "off" (quoted): its bridge would stand '
                   "between the model and the tools")
    return out


def http_faults(hy):
    out = []
    if not isinstance(hy["url"], str) or not URL.match(hy["url"]):
        out.append("mcp_servers.hyalos.url must be http://127.0.0.1:<port>/mcp, the address "
                   "hyalos mcp --listen serves")
    headers = hy.get("headers")
    value = headers.get("Authorization") if isinstance(headers, dict) and len(headers) == 1 else None
    if not (isinstance(value, str) and value.startswith("Bearer ")
            and REFERENCE.match(value[len("Bearer "):])):
        out.append('mcp_servers.hyalos.headers must be only Authorization: "Bearer ${NAME}"')
    for key in ("command", "args", "env"):
        if key in hy:
            out.append(f"mcp_servers.hyalos.{key} does not belong with url")
    return out


def stdio_faults(hy):
    out = []
    if not isinstance(hy["command"], str) or not ENGINE.match(hy["command"]):
        out.append("mcp_servers.hyalos.command must be hyalos, or <set>/engine/hyalos")
    if hy.get("args") != ["mcp"]:
        out.append("mcp_servers.hyalos.args must be [mcp]")
    env = hy.get("env")
    env = env if isinstance(env, dict) else {}
    if not (isinstance(env.get("HYALOS_AGENT_CREDENTIAL"), str)
            and REFERENCE.match(env["HYALOS_AGENT_CREDENTIAL"])):
        out.append("mcp_servers.hyalos.env.HYALOS_AGENT_CREDENTIAL must be ${NAME}")
    for key, value in env.items():
        if key != "HYALOS_AGENT_CREDENTIAL" and (key not in PATH_ENV or not isinstance(value, str)):
            out.append("mcp_servers.hyalos.env may hold the credential and the directories only")
            break
    for key in ("url", "headers"):
        if key in hy:
            out.append(f"mcp_servers.hyalos.{key} does not belong with command")
    return out


def profile(args):
    try:
        import yaml  # Hermes's own Python has it
    except ImportError:
        return refuse("profile", ["PyYAML is missing here: run this with Hermes's own Python"])
    try:
        doc = yaml.safe_load(Path(args.config).read_text(encoding="utf-8"))
    except (OSError, UnicodeError, yaml.YAMLError):
        return refuse("profile", ["the profile's config.yaml cannot be read as YAML"])
    faults = profile_faults(doc)
    if faults:
        return refuse("profile", faults)
    print("ok: profile offers the model start_os_task, job_status and job_result only")
    return 0


def text(path):
    try:
        return ANSI.sub("", Path(path).read_text(encoding="utf-8", errors="strict"))
    except (OSError, UnicodeError):
        return None


def discovered(test):
    """The tool names `hermes mcp test` listed, or None if it did not list them in full."""
    lines = test.splitlines()
    for i, line in enumerate(lines):
        m = re.fullmatch(r"\s*✓ Tools discovered: ([0-9]+)\s*", line)
        if m:
            names = [l.split()[0] for l in lines[i + 1:] if l.startswith("    ") and l.strip()]
            return names if len(names) == int(m.group(1)) else None
    return None


def probe(args):
    version_text, test = text(args.version), text(args.test)
    if version_text is None or test is None:
        return verdict(2, "?", "the version or the test output cannot be read")
    m = VERSION.search(version_text)
    sdk = SEMVER.match(args.sdk)
    who = (f"Hermes Agent {m.group(1)} (upstream {m.group(2)})" if m else "Hermes Agent ?") + \
        f", MCP SDK {args.sdk if sdk else '?'}"
    log = ""
    if args.log is not None:
        try:
            with open(args.log, "rb") as f:
                f.seek(args.log_from)
                log = f.read().decode("utf-8", errors="replace")
        except OSError:
            return verdict(2, who, "the log cannot be read")
    fell_back = any(f"MCP server 'hyalos'" in l and any(s in l for s in FALLBACK)
                    for l in log.splitlines())
    refused = re.search(r"✗ Connection failed.*" + re.escape(REFUSED), test)
    connected = re.search(r"✓ Connected \(", test)
    if refused and not connected:
        return verdict(1, who, "it opened with initialize, which the server refuses (-32601)")
    if fell_back:
        if connected:
            return verdict(2, who, "the test connected but the log shows an initialize fallback")
        return verdict(1, who, "the log shows an initialize fallback")
    if sdk and int(sdk.group(1)) < 2:
        return verdict(1, who, "an MCP SDK before 2 speaks 2025-11-25 at most")
    if not m:
        return verdict(2, who, "hermes --version names no version and upstream commit")
    if not sdk or (int(sdk.group(1)), int(sdk.group(2))) < (2, 3):
        return verdict(2, who, "the MCP SDK is not 2.3.0 or later")
    if not connected:
        return verdict(2, who, "the test did not connect, for a reason other than initialize")
    names = discovered(test)
    if names is None or len(names) != len(set(names)) or set(names) != SERVER_TOOLS:
        return verdict(2, who, f"the tools discovered are not the engine's {len(SERVER_TOOLS)}")
    return verdict(0, f"{who}, {len(names)} of {len(SERVER_TOOLS)} tools", None)


def verdict(code, who, why):
    word = {0: "supported", 1: "unsupported", 2: "stop"}[code]
    print(f"{who}: {word}" + (f": {why}" if why else ""))
    return code


def absent(args):
    try:
        value = Path(args.value).read_bytes().decode("ascii").strip()
    except (OSError, UnicodeError):
        return refuse("absent", ["the dummy value cannot be read"])
    if not DUMMY.match(value):
        return refuse("absent", ["the dummy value must be 16 to 256 letters, digits, '.', '_' "
                                 "or '-', so that no escaping changes it"])
    needle = value.encode("ascii")
    skip = {Path(p).resolve() for p in args.skip}
    found, unread, links, count = [], [], [], 0
    for root in args.paths:
        if not os.path.lexists(root):
            unread.append(root)
            continue
        if os.path.isdir(root) and not os.path.islink(root):
            files = []
            for d, dirs, names in os.walk(root, onerror=lambda e: unread.append(e.filename)):
                files += [Path(d, f) for f in names]
                links += [str(Path(d, x)) for x in dirs if os.path.islink(os.path.join(d, x))]
        else:
            files = [Path(root)]
        for path in sorted(files):
            if path.is_symlink():
                links.append(str(path))
                continue
            if not path.is_file() or path.resolve() in skip:
                continue
            try:
                held = needle in path.read_bytes()
            except OSError:
                unread.append(str(path))
                continue
            count += 1
            if held:
                found.append(str(path))
    if found or unread or links:
        return refuse("absent", [f"the dummy value is in {p}" for p in found]
                      + [f"{p} cannot be read, so it is not vouched for" for p in unread]
                      + [f"{p} is a link, so it is not vouched for" for p in sorted(links)])
    print(f"ok: the dummy value is in none of {count} files")
    return 0


def refuse(check, faults):
    for fault in faults:
        print(f"refused: {check}: {fault}", file=sys.stderr)
    return 1


def main(argv):
    parser = argparse.ArgumentParser(prog="hermes_check.py")
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("profile")
    p.add_argument("config")
    p = sub.add_parser("probe")
    p.add_argument("--version", required=True)
    p.add_argument("--sdk", required=True)
    p.add_argument("--test", required=True)
    p.add_argument("--log")
    p.add_argument("--log-from", type=int, default=0)
    p = sub.add_parser("absent")
    p.add_argument("value")
    p.add_argument("paths", nargs="+")
    p.add_argument("--skip", action="append", default=[])
    args = parser.parse_args(argv)
    if args.command == "probe" and args.log_from < 0:
        parser.error("--log-from must be 0 or more")
    return {"profile": profile, "probe": probe, "absent": absent}[args.command](args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
