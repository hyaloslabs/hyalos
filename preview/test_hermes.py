#!/usr/bin/env python3
"""Tests preview/hermes_check.py: the committed Hermes profile passes, each way a profile could offer
the model more than start, status and result is refused, the probe's verdicts follow the evidence,
and the dummy-value scan names files and never the value. Each case names the docs/plans/hyalos-preview
criterion or example it proves (S-05.1 and its rows). CI's lint job runs it as

    python3 -I preview/test_hermes.py

The `mcp test` outputs below have the form Hermes Agent 1.0.8 printed on the project's test host.
Nothing here starts Hermes, an engine or a network connection. `profile` needs PyYAML; when CI is
set its absence is a failure, not a skip. Exits 0 only if every assertion holds.
"""

import copy
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
CHECK = HERE / "hermes_check.py"
PROFILE = HERE / "hermes" / "profile.yaml"
TOOLS_CMD = HERE.parent / "core" / "hyalos" / "src" / "tools_cmd.rs"
SECRET = "hyalos-agent-notarealcredential0651"
FAILED = []

try:
    import yaml
except ImportError:
    yaml = None


def run(*args, cwd=None):
    p = subprocess.run([sys.executable, "-I", str(CHECK), *map(str, args)], capture_output=True,
                       text=True, cwd=cwd, env={"PATH": os.environ.get("PATH", "")})
    return p.returncode, p.stdout, p.stderr


def expect(name, ok, detail=""):
    if not ok:
        FAILED.append(name)
        print(f"FAIL {name} {detail}", file=sys.stderr)


def engine_tools():
    """The tool names in tools_cmd.rs's COMMANDS."""
    src = TOOLS_CMD.read_text()
    block = re.search(r"pub const COMMANDS: \[\(&str, &str\); [0-9]+\] = \[(.*?)\];", src, re.S)
    return set(re.findall(r'\("[a-z-]+", "([a-z_]+)"\)', block.group(1)))


def tools_match_the_engine():
    sys.path.insert(0, str(HERE))
    import hermes_check
    tools = engine_tools()
    expect("s_05_1_the_checker_knows_the_engines_tools", tools == hermes_check.SERVER_TOOLS,
           f"{sorted(tools)}")
    expect("s_05_1_the_profile_offers_three_and_never_pass_authorisation",
           hermes_check.ALLOWED == {"start_os_task", "job_status", "job_result"}
           and "pass_authorisation" not in hermes_check.ALLOWED
           and hermes_check.ALLOWED <= tools)


# --- profile ---------------------------------------------------------------------------------

def committed():
    return yaml.safe_load(PROFILE.read_text())


def stdio(doc):
    hy = doc["mcp_servers"]["hyalos"]
    del hy["url"], hy["headers"]
    hy.update(command="hyalos", args=["mcp"],
              env={"HYALOS_AGENT_CREDENTIAL": "${HYALOS_AGENT_CREDENTIAL}",
                   "HYALOS_DATA_DIR": "/home/op/.local/share/hyalos"})
    return doc


def hy(doc):
    return doc["mcp_servers"]["hyalos"]


def put(path, value):
    def change(doc):
        node = doc
        for key in path[:-1]:
            node = node.setdefault(key, {})
        node[path[-1]] = value
        return doc
    return change


def drop(path):
    def change(doc):
        node = doc
        for key in path[:-1]:
            node = node[key]
        del node[path[-1]]
        return doc
    return change


def both(*changes):
    def change(doc):
        for c in changes:
            doc = c(doc)
        return doc
    return change


HTTP_FAULTS = {
    "pass_authorisation offered": (put(["mcp_servers", "hyalos", "tools", "include"],
                                       ["start_os_task", "job_status", "job_result",
                                        "pass_authorisation"]), "tools.include"),
    "a tool missing": (put(["mcp_servers", "hyalos", "tools", "include"],
                           ["start_os_task", "job_status"]), "tools.include"),
    "a tool twice": (put(["mcp_servers", "hyalos", "tools", "include"],
                         ["start_os_task", "job_status", "job_status"]), "tools.include"),
    "every tool and a twin": (put(["mcp_servers", "hyalos", "tools", "include"],
                                  ["start_os_task", "job_status", "job_result", "job_result"]),
                              "tools.include"),
    "include as a glob": (put(["mcp_servers", "hyalos", "tools", "include"], ["*"]), "tools.include"),
    "no include": (drop(["mcp_servers", "hyalos", "tools", "include"]), "tools.include"),
    "prompts on": (put(["mcp_servers", "hyalos", "tools", "prompts"], True), "prompts"),
    "resources missing": (drop(["mcp_servers", "hyalos", "tools", "resources"]), "prompts"),
    "protocol auto": (put(["mcp_servers", "hyalos", "protocol"], "auto"), "protocol"),
    "protocol legacy": (put(["mcp_servers", "hyalos", "protocol"], "legacy"), "protocol"),
    "protocol missing": (drop(["mcp_servers", "hyalos", "protocol"]), "protocol"),
    "server disabled": (put(["mcp_servers", "hyalos", "enabled"], False), "disabled"),
    "events on": (put(["mcp_servers", "hyalos", "events"], True), "events"),
    "oauth": (put(["mcp_servers", "hyalos", "auth"], "oauth"), "auth"),
    "sampling missing": (drop(["mcp_servers", "hyalos", "sampling"]), "sampling"),
    "sampling on": (put(["mcp_servers", "hyalos", "sampling", "enabled"], True), "sampling"),
    "another server": (put(["mcp_servers", "fs"], {"command": "npx"}), "no other"),
    "no hyalos server": (lambda d: {**d, "mcp_servers": {}}, "mcp_servers"),
    "the credential written into the header": (
        put(["mcp_servers", "hyalos", "headers", "Authorization"], "Bearer " + SECRET), "credential"),
    "the credential written elsewhere": (put(["model", "api_key"], SECRET), "credential"),
    "a header that is not a bearer reference": (
        put(["mcp_servers", "hyalos", "headers", "Authorization"], "${HYALOS_AGENT_CREDENTIAL}"),
        "headers"),
    "another scheme": (
        put(["mcp_servers", "hyalos", "headers", "Authorization"], "Token: ${HYALOS_AGENT_CREDENTIAL}"),
        "headers"),
    "a reference with more after it": (
        put(["mcp_servers", "hyalos", "headers", "Authorization"], "Bearer ${HYALOS_AGENT_CREDENTIAL}x"),
        "headers"),
    "a lower-case reference": (
        put(["mcp_servers", "hyalos", "headers", "Authorization"], "Bearer ${token}"), "headers"),
    "a second header": (put(["mcp_servers", "hyalos", "headers", "X-Other"], "1"), "headers"),
    "a remote url": (put(["mcp_servers", "hyalos", "url"], "http://10.0.0.5:8765/mcp"), "url"),
    "https": (put(["mcp_servers", "hyalos", "url"], "https://127.0.0.1:8765/mcp"), "url"),
    "another path": (put(["mcp_servers", "hyalos", "url"], "http://127.0.0.1:8765/"), "url"),
    "url and command": (put(["mcp_servers", "hyalos", "command"], "hyalos"), "exactly one"),
    "url with env": (put(["mcp_servers", "hyalos", "env"], {}), "env does not belong"),
    "the default toolsets": (put(["platform_toolsets", "cli"], ["hermes-cli"]), "platform_toolsets"),
    "terminal beside": (put(["platform_toolsets", "cli"], ["mcp-hyalos", "terminal"]),
                        "platform_toolsets"),
    "file only": (put(["platform_toolsets", "cli"], ["file"]), "platform_toolsets"),
    "no toolsets": (put(["platform_toolsets", "cli"], []), "platform_toolsets"),
    "another platform with terminal": (put(["platform_toolsets", "telegram"], ["terminal"]),
                                       "platform_toolsets"),
    "no cli row": (put(["platform_toolsets"], {"telegram": ["mcp-hyalos"]}), "platform_toolsets"),
    "only the cli row": (put(["platform_toolsets"], {"cli": ["mcp-hyalos"]}), "platform_toolsets"),
    "toolsets missing": (drop(["platform_toolsets"]), "platform_toolsets"),
    "a plugin": (put(["plugins", "enabled"], ["hermes-mobile-app-connector"]), "plugins"),
    "plugins missing": (drop(["plugins"]), "plugins"),
    "nothing disabled": (drop(["plugins", "disabled"]), "plugins"),
    **{f"{name} left to Hermes": (
        put(["plugins", "disabled"],
            sorted({"hermes-mobile-app-connector", "qqbot", "weixin"} - {name})), "plugins")
       for name in ("hermes-mobile-app-connector", "qqbot", "weixin")},
    "disabled as a word": (put(["plugins", "disabled"], "hermes-mobile-app-connector qqbot weixin"),
                           "plugins"),
    "a setting the check does not know": (put(["mcp_servers", "hyalos", "lazy"], True),
                                          "does not know"),
    "a transport": (put(["mcp_servers", "hyalos", "transport"], "sse"), "does not know"),
    "an exclude list": (put(["mcp_servers", "hyalos", "tools", "exclude"], []), "does not know"),
    "a list in include": (put(["mcp_servers", "hyalos", "tools", "include"],
                              [["start_os_task"], "job_status", "job_result"]), "tools.include"),
    "tool search left on": (put(["tools", "tool_search", "enabled"], "auto"), "tool_search"),
    "tool search as a YAML false": (put(["tools", "tool_search", "enabled"], False), "tool_search"),
    "tool search missing": (drop(["tools"]), "tool_search"),
}

STDIO_FAULTS = {
    "another command": (put(["mcp_servers", "hyalos", "command"], "sh"), "command"),
    "a relative set path": (put(["mcp_servers", "hyalos", "command"], "set/engine/hyalos"),
                            "command"),
    "args with a flag": (put(["mcp_servers", "hyalos", "args"], ["mcp", "--listen", "x"]), "args"),
    "the credential written in": (
        put(["mcp_servers", "hyalos", "env", "HYALOS_AGENT_CREDENTIAL"], SECRET), "credential"),
    "the credential not a reference": (
        put(["mcp_servers", "hyalos", "env", "HYALOS_AGENT_CREDENTIAL"], "$HYALOS_AGENT_CREDENTIAL"),
        "HYALOS_AGENT_CREDENTIAL"),
    "no credential": (drop(["mcp_servers", "hyalos", "env", "HYALOS_AGENT_CREDENTIAL"]),
                      "HYALOS_AGENT_CREDENTIAL"),
    "an extra variable": (put(["mcp_servers", "hyalos", "env", "PYTHONPATH"], "/tmp"),
                          "directories only"),
    "stdio with headers": (put(["mcp_servers", "hyalos", "headers"], {}), "headers does not belong"),
}


def profile_cases(tmp):
    if yaml is None:
        if os.environ.get("CI"):
            expect("s_05_1_pyyaml_is_there_in_ci", False, "PyYAML is missing")
        else:
            print("test-hermes: profile cases skipped: PyYAML is missing (a skip is not a pass)")
        return
    path = Path(tmp, "config.yaml")

    def check(doc):
        path.write_text(yaml.safe_dump(doc, sort_keys=False))
        return run("profile", path)

    code, out, err = run("profile", PROFILE)
    expect("s_05_1_the_committed_profile_passes", code == 0 and out.startswith("ok:"), err)
    model = put(["model"], {"default": "x", "provider": "custom", "base_url": "http://127.0.0.1:1/v1"})
    code, _, err = check(model(committed()))
    expect("s_05_1_the_model_settings_beside_it_pass", code == 0, err)
    code, _, err = check(stdio(committed()))
    expect("s_05_1_the_native_form_passes", code == 0, err)
    code, _, err = check(put(["mcp_servers", "hyalos", "command"], "/opt/set-1/engine/hyalos")(
        stdio(committed())))
    expect("s_05_1_a_sets_engine_passes", code == 0, err)
    rows = committed()["platform_toolsets"]
    expect("s_05_1_the_profile_has_a_row_for_each_of_the_25_platforms", len(rows) == 25, str(rows))
    for platform in rows:
        code, out, err = check(drop(["platform_toolsets", platform])(committed()))
        expect(f"s_05_1_refused_no_{platform}_row", code == 1 and "platform_toolsets" in err, err)
    code, _, err = check(put(["mcp_servers", "hyalos", "timeout"], 30)(committed()))
    expect("s_05_1_a_timeout_passes", code == 0, err)
    for cases, base in ((HTTP_FAULTS, committed), (STDIO_FAULTS, lambda: stdio(committed()))):
        for name, (change, words) in cases.items():
            code, out, err = check(change(copy.deepcopy(base())))
            expect(f"s_05_1_refused_{name.replace(' ', '_')}",
                   code == 1 and out == "" and words in err and SECRET not in err
                   and all(l.startswith("refused: profile: ") for l in err.splitlines()),
                   f"{code} {err!r}")
    path.write_text("mcp_servers: [unclosed\n")
    code, _, err = run("profile", path)
    expect("s_05_1_a_profile_that_is_not_yaml_is_refused", code == 1 and "cannot be read" in err)
    path.write_text("- a list\n")
    code, _, err = run("profile", path)
    expect("s_05_1_a_profile_that_is_not_a_mapping_is_refused", code == 1 and "mapping" in err)
    blocked = subprocess.run(
        [sys.executable, "-I", "-c", "import sys; sys.modules['yaml'] = None; "
         f"sys.argv = ['hermes_check.py', 'profile', {str(PROFILE)!r}]; "
         f"exec(compile(open({str(CHECK)!r}).read(), 'hermes_check.py', 'exec'))"],
        capture_output=True, text=True)
    expect("s_05_1_without_pyyaml_the_profile_is_refused",
           blocked.returncode == 1 and "PyYAML is missing" in blocked.stderr, blocked.stderr)
    code, _, err = run("profile", Path(tmp, "missing.yaml"))
    expect("s_05_1_a_missing_profile_is_refused", code == 1 and "cannot be read" in err)


# --- probe -----------------------------------------------------------------------------------

VERSION = """Hermes Agent v1.0.8 (2026.9.24) · upstream a6a70598
Install directory: /opt/hermes
Install method: docker
Python: 3.14.9
OpenAI SDK: 2.54.0
"""
HEAD = """
  Testing 'hyalos'...
  Transport: HTTP → http://127.0.0.1:8765/mcp
    Authorization: ***
"""
ENGINE = ["list_tasks", "start_job", "job_status", "job_result", "list_approvals",
          "list_learnings", "start_os_task", "pass_authorisation"]


def connected(names, count=None):
    rows = "".join(f"    {n:36s} Does something to a task\n" for n in names)
    return (HEAD + f"  ✓ Connected (2131ms)\n  ✓ Tools discovered: {len(names) if count is None else count}"
            f"\n\n{rows}\n")


LEGACY = HEAD + """  ✗ Connection failed (10.7s): Method not found: this server speaks the stateless revision only
  Check the server is running and the URL/command in its config, then run: hermes mcp test hyalos
"""
UNAUTHORISED = HEAD + """  ✗ Connection failed (0.4s): HTTP 401 Unauthorized
  Check the server is running and the URL/command in its config, then run: hermes mcp test hyalos
"""
FALLBACK = ("2026-12-22 01:52:21,865 INFO tools.mcp.client: MCP server 'hyalos': server/discover "
            "rejected (boom) under protocol=stateless — falling back to legacy initialize\n")
OTHER = ("2026-12-22 01:47:25,925 INFO tools.mcp.client: MCP server 'hyalos' (HTTP): registered 3 "
         "tool(s): mcp__hyalos__start_os_task, mcp__hyalos__job_status, mcp__hyalos__job_result\n")


def probe_cases(tmp):
    def probe(test, sdk="2.3.0", version=VERSION, log=None, log_from=None):
        Path(tmp, "version").write_text(version)
        Path(tmp, "test").write_text(test)
        args = ["probe", "--version", Path(tmp, "version"), "--sdk", sdk, "--test", Path(tmp, "test")]
        if log is not None:
            Path(tmp, "log").write_text(log)
            args += ["--log", Path(tmp, "log")]
        if log_from is not None:
            args += ["--log-from", log_from]
        return run(*args)

    code, out, _ = probe(connected(ENGINE))
    expect("s_05_1_e1_the_engines_eight_tools_over_stateless_are_supported",
           code == 0 and out == "Hermes Agent 1.0.8 (upstream a6a70598), MCP SDK 2.3.0, 8 of 8 tools:"
           " supported\n", repr(out))
    code, out, _ = probe(connected(ENGINE[::-1]).replace("✓", "\x1b[32m✓\x1b[0m"))
    expect("s_05_1_e1_colour_and_order_do_not_matter", code == 0, out)
    code, out, _ = probe(connected(ENGINE), log=OTHER)
    expect("s_05_1_e1_a_log_without_a_fallback_is_supported", code == 0, out)
    code, out, _ = probe(LEGACY)
    expect("s_05_1_e2_a_client_that_opens_with_initialize_is_unsupported",
           code == 1 and "unsupported: it opened with initialize" in out, out)
    code, out, _ = probe(UNAUTHORISED, log=FALLBACK)
    expect("s_05_1_e2_a_fallback_in_the_log_is_unsupported",
           code == 1 and "initialize fallback" in out, out)
    code, out, _ = probe(connected(ENGINE), log=FALLBACK)
    expect("s_05_1_a_fallback_beside_a_connection_stops", code == 2 and "stop:" in out, out)
    code, out, _ = probe(connected(ENGINE), log=FALLBACK + OTHER, log_from=len(FALLBACK.encode()))
    expect("s_05_1_only_the_part_of_the_log_the_test_wrote_counts", code == 0, out)
    code, out, _ = probe(connected(ENGINE), sdk="1.26.0")
    expect("s_05_1_e2_sdk_1_26_is_unsupported", code == 1 and "before 2" in out, out)
    for sdk in ("2.2.9", "2.3", "latest", ""):
        code, out, _ = probe(connected(ENGINE), sdk=sdk)
        expect(f"s_05_1_sdk_{sdk or 'empty'}_stops", code == 2 and "stop:" in out, out)
    code, out, _ = probe(connected(ENGINE), version=VERSION.replace("v1.0.8", "vunknown"))
    expect("s_05_1_an_unknown_version_stops", code == 2 and "Hermes Agent ?" in out, out)
    code, out, _ = probe(connected(ENGINE), version="")
    expect("s_05_1_no_version_stops", code == 2, out)
    code, out, _ = probe(UNAUTHORISED)
    expect("s_05_1_another_failure_stops", code == 2 and "other than initialize" in out, out)
    for name, test in (
            ("seven", connected(ENGINE[:-1])),
            ("nine", connected(ENGINE + ["run_shell"])),
            ("a_twin", connected(ENGINE[:-1] + ["list_tasks"])),
            ("all_eight_and_a_twin", connected(ENGINE + ["list_tasks"])),
            ("a_short_list", connected(ENGINE, count=9)),
            ("the_fixtures", connected(["greet", "slow_compute"] + ENGINE[2:]))):
        code, out, _ = probe(test)
        expect(f"s_05_1_{name}_stops", code == 2 and "not the engine's 8" in out, out)
    code, out, _ = run("probe", "--version", Path(tmp, "none"), "--sdk", "2.3.0", "--test",
                       Path(tmp, "none"))
    expect("s_05_1_unreadable_evidence_stops", code == 2, out)
    # With the engine's eight tools in the test output, only the missing log keeps this from
    # supported.
    Path(tmp, "version").write_text(VERSION)
    Path(tmp, "test").write_text(connected(ENGINE))
    Path(tmp, "log").unlink(missing_ok=True)
    code, out, _ = run("probe", "--version", Path(tmp, "version"), "--sdk", "2.3.0", "--test",
                       Path(tmp, "test"), "--log", Path(tmp, "log"))
    expect("s_05_1_a_log_named_but_missing_stops", code == 2, out)


# --- absent ----------------------------------------------------------------------------------

def absent_cases(tmp):
    root = Path(tmp, "profile")
    (root / "sessions").mkdir(parents=True)
    (root / "logs").mkdir()
    value = Path(tmp, "value")
    value.write_text("dummy0651abcdef0123456789\n")
    (root / ".env").write_text("HYALOS_AGENT_CREDENTIAL=dummy0651abcdef0123456789\n")
    (root / "logs" / "agent.log").write_text("nothing here\n")
    (root / "state.db").write_bytes(b"\x00SQLite\x00" * 50)
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_a_clean_profile_passes", code == 0 and "none of 2 files" in out, out + err)
    code, out, err = run("absent", value, root)
    expect("s_05_1_absent_names_the_file_not_the_value",
           code == 1 and ".env" in err and "dummy0651" not in err + out, err)
    (root / "state.db").write_bytes(b"\x00SQLite\x00" + b"dummy0651abcdef0123456789" + b"\x00")
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_finds_it_in_a_binary_file", code == 1 and "state.db" in err, err)
    (root / "state.db").write_bytes(b"\x00")
    (root / "sessions" / "s1.json").write_text('{"m": "x dummy0651abcdef0123456789 y"}')
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_finds_it_in_a_nested_file", code == 1 and "s1.json" in err, err)
    (root / "sessions" / "s1.json").write_text("{}")
    outside = Path(tmp, "outside")
    outside.mkdir()
    (outside / "held").write_text("dummy0651abcdef0123456789")
    (root / "link").symlink_to(outside, target_is_directory=True)
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_a_link_to_a_directory_is_not_vouched_for",
           code == 1 and "link is a link" in err and "outside" not in err, err)
    (root / "link").unlink()
    (root / "file-link").symlink_to(outside / "held")
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_a_link_to_a_file_is_not_vouched_for",
           code == 1 and "file-link is a link" in err, err)
    (root / "file-link").unlink()
    code, out, err = run("absent", value, root, "--skip", root / ".env")
    expect("s_05_1_absent_with_the_links_gone_it_passes", code == 0, err)
    code, out, err = run("absent", value, root, Path(tmp, "nowhere"), "--skip", root / ".env")
    expect("s_05_1_absent_a_missing_path_is_not_vouched_for", code == 1 and "nowhere" in err, err)
    if os.geteuid() != 0:
        locked = root / "logs" / "locked.log"
        locked.write_text("x")
        locked.chmod(0)
        code, out, err = run("absent", value, root, "--skip", root / ".env")
        expect("s_05_1_absent_an_unreadable_file_is_not_vouched_for",
               code == 1 and "locked.log" in err, err)
        locked.chmod(0o600)
        locked.unlink()
    else:
        print("test-hermes: the unreadable-file case skipped: root reads every file "
              "(a skip is not a pass)")
    for short in ("short", "has space in it 0651", "quote\"d0651abcdefgh"):
        value.write_text(short)
        code, out, err = run("absent", value, root)
        expect(f"s_05_1_absent_refuses_the_dummy_{short.split()[0]}", code == 1 and "16 to 256" in err,
               err)


def main():
    tools_match_the_engine()
    with tempfile.TemporaryDirectory() as tmp:
        profile_cases(tmp)
    with tempfile.TemporaryDirectory() as tmp:
        probe_cases(tmp)
    with tempfile.TemporaryDirectory() as tmp:
        absent_cases(tmp)
    if FAILED:
        print(f"test-hermes: {len(FAILED)} case(s) failed", file=sys.stderr)
        return 1
    print("test-hermes: every case passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
