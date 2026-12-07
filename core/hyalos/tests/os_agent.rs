//! `docs/plans/hyalos-kernel-agent` Slice 3 (ADR-0156, ADR-0157): a driving agent starts a hyalOS
//! task the operator set up with `start_os_task` or `hyalos start-os`, and the task waits, open,
//! until the agent stops it or the operator's `hyalos cancel` ends it.
//!
//! The `hyalos` binary runs over stdio with an issued agent credential, against `os_fixture`'s
//! machine with a stand-in `hyalos-task-start` in its install directory. The runners the server
//! starts outlive it, so each test kills its own when it ends. None of these tests skips.

mod os_fixture;

use std::fs::File;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime};

use hyalos::run_cmd::os::os_request;
use hyalos_types::{Clock, Digest, Event, Origin};
use os_fixture::{AUTHORISATION, Machine, PROGRAM, Res, TASK, mcp_request, text, wait_for};
use serde_json::{Value, json};

/// Another task identity the stand-in helper can be made to answer.
const OTHER: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

/// A machine an agent can start the `advisories` task on, and its credential.
fn agent(name: &str) -> Res<(Machine, String)> {
    let m = Machine::new(name)?;
    m.agent_ready()?;
    let credential = m.credential()?;
    Ok((m, credential))
}

fn start(m: &Machine, credential: &str, inputs: &[&str]) -> Res<Value> {
    m.call(
        credential,
        "start_os_task",
        json!({"task": "advisories", "inputs": inputs}),
    )
}

/// The v1 task id a start answered.
fn task_of(result: &Value) -> Res<u64> {
    let task = result["structuredContent"]["task"].as_str();
    Ok(task.ok_or(format!("no task in {result}"))?.parse()?)
}

/// A refusal's text, failing if the result is not an error.
fn refusal(result: &Value) -> String {
    assert_eq!(result["isError"], true, "{result}");
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// `task`'s status and jobs as `hyalos tasks --json` lists them.
fn listed(m: &Machine, task: u64) -> Res<(String, Vec<Value>)> {
    let out = m.run(&["tasks", "--json"])?;
    let value: Value = serde_json::from_slice(&out.stdout)?;
    let rows = value["tasks"].as_array().ok_or("no tasks")?;
    let row = rows
        .iter()
        .find(|r| r["task"] == task)
        .ok_or(format!("task {task} is not listed"))?;
    let jobs = row["jobs"].as_array().cloned().unwrap_or_default();
    Ok((row["status"].as_str().unwrap_or_default().into(), jobs))
}

/// Whether a live runner holds `task`'s lock.
fn running(m: &Machine, task: u64) -> bool {
    let Ok(file) = File::options()
        .write(true)
        .open(m.runs().join(format!("task-{task}.lock")))
    else {
        return false;
    };
    file.try_lock().is_err()
}

/// Waits until `task` is no longer open and its runner has exited; its status then.
fn ended(m: &Machine, task: u64) -> Res<String> {
    wait_for("the task to end", || {
        !running(m, task) && listed(m, task).is_ok_and(|(s, _)| s != "open")
    })?;
    Ok(listed(m, task)?.0)
}

/// How many `task.created` events the log holds.
fn created(m: &Machine) -> Res<usize> {
    let events = m.events()?;
    Ok(events
        .iter()
        .filter(|e| matches!(e, Event::TaskCreated { .. }))
        .count())
}

/// A start entry as a runner that died would leave it: its document, log and lock, with the
/// document's mtime `age` ago.
fn plant(m: &Machine, nonce: &str, doc: &Value, age: Duration) -> Res {
    std::fs::create_dir_all(m.runs())?;
    std::fs::set_permissions(m.runs(), std::fs::Permissions::from_mode(0o700))?;
    let path = |ext: &str| m.runs().join(format!("start-{nonce}.{ext}"));
    std::fs::write(path("json"), doc.to_string())?;
    std::fs::write(path("log"), "")?;
    std::fs::write(path("lock"), "")?;
    let file = File::options().write(true).open(path("json"))?;
    file.set_modified(SystemTime::now() - age)?;
    Ok(())
}

/// A start document of the hyalOS kind, with the identity and program once given.
fn doc(nonce: &str, identity: Option<&str>) -> Value {
    let mut doc = json!({"os_start": 1, "name": "advisories", "inputs": ["pkg"], "nonce": nonce});
    if let Some(identity) = identity {
        doc["hyalos_task"] = json!(identity);
        doc["program"] = json!(PROGRAM);
    }
    doc
}

/// Writes `event` to the log as the engine's own; its sequence number.
fn submit(m: &Machine, event: Event) -> Res<u64> {
    let mut engine = m.engine()?;
    let now = hyalos::clock::SystemClock.now();
    Ok(engine.submit(now, Origin::Engine, event)?.seq)
}

fn digest(hex: &str) -> Res<Digest> {
    Ok(Digest::parse(hex).ok_or("a digest")?)
}

#[test]
fn s_01_1_e1_a_start_answers_the_task_its_identity_and_program_and_decides_nothing() -> Res {
    let (m, credential) = agent("agent-s-01-1-e1")?;
    let _runners = m.runners();
    let before = m.events()?.len();
    let lines = [
        "PyPI jinja2",
        "PyPI requests",
        "npm lodash",
        "crates.io serde",
    ];
    let result = start(&m, &credential, &lines)?;
    let reply = &result["structuredContent"];
    assert_eq!(reply["hyalos_task"], TASK, "{result}");
    assert_eq!(reply["program"], PROGRAM, "{result}");
    assert_eq!(reply["waiting_on"], json!(["signature", "authorisation"]));
    let task = task_of(&result)?;
    // Only the task was recorded: no decision event.
    let events = m.events()?;
    assert_eq!(events.len(), before + 1, "{events:?}");
    let request = os_request(digest(TASK)?, digest(PROGRAM)?);
    assert_eq!(events[before], Event::TaskCreated { request });
    assert_eq!(m.task_start_packages(), lines.join("\n") + "\n");
    assert!(running(&m, task));
    // The helper was started with the setup directory, the name, the packages file and the
    // waiting directory, in that order.
    let argv = m.task_start_log();
    let tasks = m.tasks_dir().display().to_string();
    assert!(
        argv.starts_with(&format!("argv {tasks} advisories ")),
        "{argv}"
    );
    Ok(())
}

#[test]
fn s_01_1_e2_a_second_start_of_a_waiting_identity_is_refused_naming_the_task() -> Res {
    let (m, credential) = agent("agent-s-01-1-e2")?;
    let _runners = m.runners();
    let task = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    let again = start(&m, &credential, &["PyPI jinja2"])?;
    assert_eq!(
        refusal(&again),
        format!("os.task_waiting: task {task}"),
        "{again}"
    );
    assert_eq!(created(&m)?, 1);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn s_01_1_e3_once_the_task_has_ended_a_start_gives_a_new_task() -> Res {
    let (m, credential) = agent("agent-s-01-1-e3")?;
    let _runners = m.runners();
    let first = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    let out = m.run(&["stop", &first.to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    ended(&m, first)?;
    let second = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert_ne!(first, second);
    Ok(())
}

#[test]
fn s_01_2_e1_an_unknown_task_is_refused_with_its_code_and_nothing_waits() -> Res {
    let (m, credential) = agent("agent-s-01-2-e1")?;
    m.task_start("os.task_unknown\n")?;
    let result = m.call(
        &credential,
        "start_os_task",
        json!({"task": "nosuch", "inputs": ["PyPI jinja2"]}),
    )?;
    assert!(refusal(&result).starts_with("os.task_unknown"), "{result}");
    assert_eq!(created(&m)?, 0);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    assert!(m.runner_pids().is_empty());
    Ok(())
}

#[test]
fn s_01_3_e1_an_extra_key_is_refused_before_the_helper_and_not_echoed() -> Res {
    let (m, credential) = agent("agent-s-01-3-e1")?;
    let arguments =
        json!({"task": "advisories", "inputs": ["PyPI jinja2"], "program": "EXTRA-VALUE-5e2f"});
    let result = m.call(&credential, "start_os_task", arguments)?;
    assert_eq!(refusal(&result), "os.arguments_refused");
    assert!(!result.to_string().contains("EXTRA-VALUE-5e2f"));
    assert_eq!(m.task_start_log(), "");
    assert_eq!(created(&m)?, 0);
    Ok(())
}

#[test]
fn s_01_3_e2_a_bad_line_is_refused_and_not_echoed() -> Res {
    let (m, credential) = agent("agent-s-01-3-e2")?;
    let result = start(&m, &credential, &["PyPI jinja2\nBAD-LINE-7c1d"])?;
    assert_eq!(refusal(&result), "os.arguments_refused");
    assert!(!result.to_string().contains("BAD-LINE-7c1d"));
    // The connector's own check, through the helper: its code, never the line.
    m.task_start("os.fetch_failed\n")?;
    let result = start(&m, &credential, &["BAD-LINE-7c1d"])?;
    assert!(refusal(&result).starts_with("os.fetch_failed"), "{result}");
    assert!(!result.to_string().contains("BAD-LINE-7c1d"));
    assert_eq!(created(&m)?, 0);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn s_01_4_e1_a_revoked_credential_is_refused_and_no_task_is_created() -> Res {
    let (m, credential) = agent("agent-s-01-4-e1")?;
    let out = m.run(&["agent", "list"])?;
    let listed = String::from_utf8(out.stdout)?;
    let id = listed
        .lines()
        .find(|l| l.contains("claude-code"))
        .and_then(|l| l.split('\t').next())
        .ok_or(listed.clone())?
        .to_string();
    let out = m.decision(&["agent", "revoke", &id])?;
    assert!(out.status.success(), "{:?}", text(&out));
    // On stdio the server refuses it at start, as for any tool, and answers nothing.
    let call =
        json!({"name": "start_os_task", "arguments": {"task": "advisories", "inputs": ["a"]}});
    let mut child = m
        .hyalos(&["mcp"])
        .env("HYALOS_AGENT_CREDENTIAL", &credential)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let _ = writeln!(stdin, "{}", mcp_request(1, "tools/call", call));
    drop(stdin);
    let out = child.wait_with_output()?;
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert!(out.stdout.is_empty(), "{:?}", text(&out));
    assert!(text(&out).1.contains("revoked"), "{:?}", text(&out));
    assert_eq!(m.task_start_log(), "");
    assert_eq!(created(&m)?, 0);
    Ok(())
}

#[test]
fn s_01_5_e1_a_fetch_that_fails_is_its_code_and_nothing_waits() -> Res {
    let (m, credential) = agent("agent-s-01-5-e1")?;
    m.task_start("os.fetch_failed\n")?;
    let result = start(&m, &credential, &["PyPI jinja2"])?;
    assert!(refusal(&result).starts_with("os.fetch_failed"), "{result}");
    assert_eq!(created(&m)?, 0);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    assert!(m.runner_pids().is_empty());
    Ok(())
}

#[test]
fn s_02_5_e1_operator_side_the_operators_cancel_ends_a_waiting_task() -> Res {
    let (m, credential) = agent("agent-s-02-5-e1")?;
    let _runners = m.runners();
    let out = m.decision(&["os", "sign", PROGRAM])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let result = start(&m, &credential, &["PyPI jinja2"])?;
    // The program stands, so only the customer's authorisation is waited on.
    assert_eq!(
        result["structuredContent"]["waiting_on"],
        json!(["authorisation"])
    );
    let task = task_of(&result)?;
    let out = m.decision(&["cancel", &task.to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    assert_eq!(ended(&m, task)?, "cancelled");
    assert!(!m.runs().join(format!("task-{task}.os")).exists());
    Ok(())
}

#[test]
fn s_02_6_e1_stop_side_the_agents_stop_ends_a_waiting_task_with_no_job() -> Res {
    let (m, credential) = agent("agent-s-02-6-e1")?;
    let _runners = m.runners();
    let task = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    let mut stop = mcp_request(1, "tasks/cancel", json!({"taskId": task.to_string()}));
    let tasks = json!({"extensions": {"io.modelcontextprotocol/tasks": {}}});
    stop["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"] = tasks;
    let answers = m.stdio(&credential, &[stop])?;
    assert!(answers[0].get("error").is_none(), "{answers:?}");
    ended(&m, task)?;
    let (status, jobs) = listed(&m, task)?;
    assert_ne!(status, "cancelled");
    assert!(jobs.is_empty(), "{jobs:?}");
    let events = m.events()?;
    assert!(
        matches!(events.last(), Some(Event::TaskCompleted { task: t }) if t.seq() == task),
        "{events:?}"
    );
    wait_for("the runner to exit", || m.runner_pids().is_empty())?;
    assert_eq!(
        m.task_start_log().lines().count(),
        1,
        "nothing fetched again"
    );
    Ok(())
}

#[test]
fn s_02_6_e2_stop_of_a_task_that_is_not_one_answers_as_for_an_unknown_task() -> Res {
    let (m, _) = agent("agent-s-02-6-e2")?;
    let out = m.run(&["stop", "999"])?;
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert!(
        text(&out).0.contains("there is no such task"),
        "{:?}",
        text(&out)
    );
    // An open task with no start document, as an operator-started one has, is not the agent's.
    let task = submit(
        &m,
        Event::TaskCreated {
            request: Digest::from_bytes([7; 32]),
        },
    )?;
    let out = m.run(&["stop", &task.to_string()])?;
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert!(!m.runs().join(format!("task-{task}.cancel")).exists());
    Ok(())
}

#[test]
fn s_04_2_e2_a_waiting_task_is_listed_open_with_no_jobs() -> Res {
    let (m, credential) = agent("agent-s-04-2-e2")?;
    let _runners = m.runners();
    let task = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert_eq!(listed(&m, task)?, ("open".to_string(), vec![]));
    Ok(())
}

#[test]
fn s_06_2_e2_start_os_with_no_input_line_exits_2_with_usage() -> Res {
    let (m, _) = agent("agent-s-06-2-e2")?;
    let out = m.run(&["start-os", "advisories"])?;
    assert_eq!(out.status.code(), Some(2), "{:?}", text(&out));
    assert!(
        text(&out).1.contains("hyalos start-os <name>"),
        "{:?}",
        text(&out)
    );
    assert_eq!(m.task_start_log(), "");
    // With a line it makes the tool's call and prints its answer.
    let _runners = m.runners();
    let out = m.run(&["start-os", "advisories", "PyPI jinja2", "--json"])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let reply: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(reply["hyalos_task"], TASK, "{reply}");
    Ok(())
}

#[test]
fn local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel() -> Res {
    let (m, credential) = agent("agent-local-3-1")?;
    let _runners = m.runners();
    let task = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    drop(m.runners());
    wait_for("the runner to die", || !running(&m, task))?;
    // The server resumes it as it starts.
    let list = mcp_request(1, "tools/list", json!({}));
    m.stdio(&credential, &[list])?;
    wait_for("the runner to be resumed", || running(&m, task))?;
    assert_eq!(listed(&m, task)?, ("open".to_string(), vec![]));
    std::fs::write(m.runs().join(format!("task-{task}.cancel")), "")?;
    ended(&m, task)?;
    assert!(matches!(
        m.events()?.last(),
        Some(Event::TaskCompleted { .. })
    ));
    Ok(())
}

#[test]
fn local_3_2_a_refused_start_leaves_no_task_and_no_start_file() -> Res {
    let (m, credential) = agent("agent-local-3-2-refused")?;
    for code in ["os.fetch_failed\n", "junk\n"] {
        m.task_start(code)?;
        let result = start(&m, &credential, &["PyPI jinja2"])?;
        refusal(&result);
        assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    }
    assert_eq!(created(&m)?, 0);
    Ok(())
}

#[test]
fn local_3_2_a_stale_start_entry_is_removed() -> Res {
    let (m, credential) = agent("agent-local-3-2-stale")?;
    let _runners = m.runners();
    let nonce = "1".repeat(32);
    plant(&m, &nonce, &doc(&nonce, None), Duration::from_secs(400))?;
    task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn local_3_2_a_young_entry_is_kept() -> Res {
    let (m, credential) = agent("agent-local-3-2-young")?;
    let _runners = m.runners();
    let nonce = "2".repeat(32);
    plant(&m, &nonce, &doc(&nonce, None), Duration::from_secs(100))?;
    task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert_eq!(m.start_entries().len(), 3, "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn local_3_2_an_entry_naming_a_task_is_kept() -> Res {
    let (m, credential) = agent("agent-local-3-2-named")?;
    let _runners = m.runners();
    m.identity(OTHER)?;
    let first = task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    m.run(&["stop", &first.to_string()])?;
    ended(&m, first)?;
    std::fs::remove_file(m.root.join("identity"))?;
    let nonce = "3".repeat(32);
    plant(
        &m,
        &nonce,
        &doc(&nonce, Some(OTHER)),
        Duration::from_secs(400),
    )?;
    task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert_eq!(m.start_entries().len(), 3, "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn local_3_2_a_locked_entry_is_kept() -> Res {
    let (m, credential) = agent("agent-local-3-2-locked")?;
    let _runners = m.runners();
    let nonce = "4".repeat(32);
    plant(&m, &nonce, &doc(&nonce, None), Duration::from_secs(400))?;
    let held = File::options()
        .write(true)
        .open(m.runs().join(format!("start-{nonce}.lock")))?;
    held.try_lock()?;
    task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert_eq!(m.start_entries().len(), 3, "{:?}", m.start_entries());
    drop(held);
    Ok(())
}

#[test]
fn local_3_2_a_start_refused_before_the_helper_sweeps_nothing() -> Res {
    let (m, credential) = agent("agent-local-3-2-refused-sweeps")?;
    let nonce = "5".repeat(32);
    plant(&m, &nonce, &doc(&nonce, None), Duration::from_secs(400))?;
    m.task_start("os.fetch_failed\n")?;
    refusal(&start(&m, &credential, &["PyPI jinja2"])?);
    assert_eq!(m.start_entries().len(), 3, "{:?}", m.start_entries());
    std::fs::remove_file(m.root.join("task-start"))?;
    std::fs::remove_dir_all(m.tasks_dir())?;
    refusal(&start(&m, &credential, &["PyPI jinja2"])?);
    assert_eq!(m.start_entries().len(), 3, "{:?}", m.start_entries());
    Ok(())
}

#[test]
fn local_3_2_a_held_start_lock_refuses_busy_lock() -> Res {
    let (m, credential) = agent("agent-local-3-2-busy")?;
    std::fs::create_dir_all(m.runs())?;
    let held = File::create(m.runs().join("os-start.lock"))?;
    held.try_lock()?;
    let result = start(&m, &credential, &["PyPI jinja2"])?;
    assert_eq!(refusal(&result), "os.busy: lock", "{result}");
    assert_eq!(created(&m)?, 0);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    drop(held);
    Ok(())
}

#[test]
fn local_3_2_an_interrupted_rename_is_finished_and_resumed() -> Res {
    let (m, credential) = agent("agent-local-3-2-rename")?;
    let _runners = m.runners();
    // A runner wrote `task.created` and died before it renamed its start files.
    let request = os_request(digest(TASK)?, digest(PROGRAM)?);
    let task = submit(&m, Event::TaskCreated { request })?;
    let nonce = "6".repeat(32);
    plant(
        &m,
        &nonce,
        &doc(&nonce, Some(TASK)),
        Duration::from_secs(400),
    )?;
    std::fs::create_dir(m.runs().join(format!("start-{nonce}.os")))?;
    // Until the rename is finished, the operator's cancel fails closed and writes nothing.
    let before = m.events()?.len();
    let out = m.decision(&["cancel", &task.to_string()])?;
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert!(
        text(&out).1.contains("can be cancelled"),
        "{:?}",
        text(&out)
    );
    assert_eq!(m.events()?.len(), before);
    // The next start's sweep renames it, old as it is, and never removes it.
    m.identity(OTHER)?;
    task_of(&start(&m, &credential, &["PyPI jinja2"])?)?;
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    for ext in ["json", "log", "lock", "os"] {
        assert!(
            m.runs().join(format!("task-{task}.{ext}")).exists(),
            "{ext}"
        );
    }
    // The server resumes it as any waiting task.
    m.stdio(&credential, &[mcp_request(1, "tools/list", json!({}))])?;
    wait_for("the task to be resumed", || running(&m, task))?;
    assert_eq!(listed(&m, task)?, ("open".to_string(), vec![]));
    Ok(())
}

#[test]
fn local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task() -> Res {
    let (m, _) = agent("agent-local-3-4")?;
    // An open task with no job and no start document of the hyalOS kind.
    let task = submit(
        &m,
        Event::TaskCreated {
            request: Digest::from_bytes([7; 32]),
        },
    )?;
    let refused = |m: &Machine| -> Res {
        let before = m.events()?.len();
        let out = m.decision(&["cancel", &task.to_string()])?;
        assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
        assert!(
            text(&out).1.contains("can be cancelled"),
            "{:?}",
            text(&out)
        );
        assert_eq!(m.events()?.len(), before);
        Ok(())
    };
    refused(&m)?;
    // A planted hyalOS-kind document whose request is not the task's does not make it the agent's.
    std::fs::create_dir_all(m.runs())?;
    let nonce = "7".repeat(32);
    std::fs::write(
        m.runs().join(format!("task-{task}.json")),
        doc(&nonce, Some(TASK)).to_string(),
    )?;
    refused(&m)
}

#[test]
fn local_3_5_bad_arguments_are_refused_before_the_helper() -> Res {
    let (m, credential) = agent("agent-local-3-5")?;
    for arguments in [
        json!({"task": "advisories", "inputs": ["a"], "other": 1}),
        json!({"task": "advisories", "inputs": []}),
        json!({"task": "advisories", "inputs": ["a\nb"]}),
        json!({"task": "advisories", "inputs": [1]}),
        json!({"inputs": ["a"]}),
        json!({"task": 1, "inputs": ["a"]}),
    ] {
        let result = m.call(&credential, "start_os_task", arguments.clone())?;
        assert_eq!(refusal(&result), "os.arguments_refused", "{arguments}");
    }
    assert_eq!(m.task_start_log(), "");
    assert_eq!(created(&m)?, 0);
    Ok(())
}

#[test]
fn local_3_6_a_missing_setup_directory_is_unknown() -> Res {
    let (m, credential) = agent("agent-local-3-6")?;
    std::fs::remove_dir_all(m.tasks_dir())?;
    let result = start(&m, &credential, &["PyPI jinja2"])?;
    assert_eq!(refusal(&result), "os.task_unknown: tasks", "{result}");
    std::fs::create_dir(m.tasks_dir())?;
    std::fs::set_permissions(m.tasks_dir(), std::fs::Permissions::from_mode(0o770))?;
    let result = start(&m, &credential, &["PyPI jinja2"])?;
    assert_eq!(refusal(&result), "os.task_unusable: tasks", "{result}");
    assert_eq!(m.task_start_log(), "");
    assert_eq!(created(&m)?, 0);
    assert!(m.start_entries().is_empty(), "{:?}", m.start_entries());
    Ok(())
}

// Slice 4 (ADR-0158): following a waiting task and handing it the customer's identifier.

/// `job_status` of `task`: its MCP status and `statusMessage`.
fn status(m: &Machine, credential: &str, task: u64) -> Res<(String, String)> {
    let result = m.call(credential, "job_status", json!({"task": task.to_string()}))?;
    let shown = &result["structuredContent"];
    let field = |k: &str| shown[k].as_str().map(str::to_string);
    Ok((
        field("status").ok_or(format!("no status in {result}"))?,
        field("statusMessage").unwrap_or_default(),
    ))
}

fn pass(m: &Machine, credential: &str, task: u64, id: &str) -> Res<Value> {
    m.call(
        credential,
        "pass_authorisation",
        json!({"task": task.to_string(), "authorisation": id}),
    )
}

/// The fixed forms of design.md §2.2's waiting rows.
fn sign_row() -> String {
    format!(
        "waits for the operator to sign program {PROGRAM} (hyalos os sign {PROGRAM}, in their own terminal)"
    )
}

fn authorise_row() -> String {
    format!("waits for the customer's authorisation of hyalOS task {TASK} (pass_authorisation)")
}

fn both_row() -> String {
    format!(
        "{}, and for the customer's authorisation of hyalOS task {TASK} (pass_authorisation)",
        sign_row()
    )
}

/// A started task, waiting, and its id.
fn waiting(m: &Machine, credential: &str) -> Res<u64> {
    task_of(&start(m, credential, &["PyPI jinja2"])?)
}

/// The authorisation file of `task`, if any.
fn kept(m: &Machine, task: u64) -> Option<String> {
    std::fs::read_to_string(m.runs().join(format!("task-{task}.authorisation"))).ok()
}

#[test]
fn s_02_1_e1_a_fresh_task_waits_on_the_signature_and_the_authorisation() -> Res {
    let (m, credential) = agent("agent-s-02-1-e1")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    assert_eq!(
        status(&m, &credential, task)?,
        ("working".into(), both_row())
    );
    let (_, jobs) = listed(&m, task)?;
    assert!(jobs.is_empty(), "no Held job: {jobs:?}");
    Ok(())
}

#[test]
fn s_02_2_e1_once_signed_it_waits_on_the_authorisation() -> Res {
    let (m, credential) = agent("agent-s-02-2-e1")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let out = m.decision(&["os", "sign", PROGRAM])?;
    assert!(out.status.success(), "{:?}", text(&out));
    assert_eq!(
        status(&m, &credential, task)?,
        ("working".into(), authorise_row())
    );
    Ok(())
}

#[test]
fn local_4_1_each_waiting_row_reads_its_fixed_status() -> Res {
    let (m, credential) = agent("agent-local-4-1-rows")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    assert_eq!(status(&m, &credential, task)?.1, both_row());
    let reply = pass(&m, &credential, task, AUTHORISATION)?;
    assert_eq!(
        reply["structuredContent"]["waiting_on"],
        json!(["signature"])
    );
    assert_eq!(status(&m, &credential, task)?.1, sign_row());
    let out = m.decision(&["os", "sign", PROGRAM])?;
    assert!(out.status.success(), "{:?}", text(&out));
    assert_eq!(
        status(&m, &credential, task)?,
        (
            "working".into(),
            "waits for the hyalOS ledger, then runs".into()
        )
    );
    std::fs::write(m.runs().join(format!("task-{task}.busy")), "os.busy\n")?;
    assert_eq!(status(&m, &credential, task)?.1, "waits on a leftover job");
    Ok(())
}

#[test]
fn local_4_1_a_cancelled_waiting_task_reads_cancelled() -> Res {
    let (m, credential) = agent("agent-local-4-1-cancelled")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let out = m.decision(&["cancel", &task.to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    ended(&m, task)?;
    assert_eq!(
        status(&m, &credential, task)?,
        (
            "cancelled".into(),
            "cancelled (operator, cancelled.operator)".into()
        )
    );
    let result = m.call(&credential, "job_result", json!({"task": task.to_string()}))?;
    assert_eq!(refusal(&result), format!("task {task} was cancelled"));
    Ok(())
}

#[test]
fn local_4_1_a_stopped_waiting_task_reads_cancelled() -> Res {
    let (m, credential) = agent("agent-local-4-1-stopped")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let out = m.run(&["stop", &task.to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    ended(&m, task)?;
    assert_eq!(
        status(&m, &credential, task)?,
        ("cancelled".into(), "cancelled (agent)".into())
    );
    Ok(())
}

#[test]
fn s_03_3_e1_job_result_says_a_waiting_task_is_still_working() -> Res {
    let (m, credential) = agent("agent-s-03-3-e1")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let result = m.call(&credential, "job_result", json!({"task": task.to_string()}))?;
    assert!(
        refusal(&result).starts_with(&format!("task {task} is still working")),
        "{result}"
    );
    Ok(())
}

#[test]
fn s_04_4_list_approvals_has_no_entry_for_a_waiting_task() -> Res {
    let (m, credential) = agent("agent-s-04-4")?;
    let _runners = m.runners();
    waiting(&m, &credential)?;
    let result = m.call(&credential, "list_approvals", json!({}))?;
    let shown = &result["structuredContent"];
    for key in ["approvals", "releases", "released"] {
        assert_eq!(shown[key], json!([]), "{key}: {result}");
    }
    Ok(())
}

#[test]
fn s_06_1_e1_status_json_is_the_tools_structured_content() -> Res {
    let (m, credential) = agent("agent-s-06-1-e1")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let tool = m.call(&credential, "job_status", json!({"task": task.to_string()}))?;
    let out = m.run(&["status", &task.to_string(), "--json"])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let command: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(command, tool["structuredContent"]);
    // `pass-authorisation` makes the tool's call.
    let out = m.run(&[
        "pass-authorisation",
        &task.to_string(),
        AUTHORISATION,
        "--json",
    ])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let reply: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(
        reply,
        json!({"task": task.to_string(), "waiting_on": ["signature"]})
    );
    Ok(())
}

#[test]
fn s_06_2_e1_an_unknown_task_exits_1_with_the_tools_error() -> Res {
    let (m, _) = agent("agent-s-06-2-e1")?;
    for args in [
        vec!["pass-authorisation", "999", AUTHORISATION],
        vec!["result", "999"],
    ] {
        let out = m.run(&args)?;
        assert_eq!(out.status.code(), Some(1), "{args:?} {:?}", text(&out));
        assert!(
            text(&out).0.contains("there is no such task"),
            "{:?}",
            text(&out)
        );
    }
    let out = m.run(&["pass-authorisation", "1"])?;
    assert_eq!(out.status.code(), Some(2), "{:?}", text(&out));
    Ok(())
}

#[test]
fn local_4_2_a_status_call_resumes_a_stopped_runner() -> Res {
    let (m, credential) = agent("agent-local-4-2")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    drop(m.runners());
    wait_for("the runner to die", || !running(&m, task))?;
    // `hyalos status` makes `job_status`'s call. The MCP server would resume the runner as it
    // starts, before any call, so the command is what shows the read resuming it.
    let out = m.run(&["status", &task.to_string(), "--json"])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let shown: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(shown["status"], "working", "{shown}");
    assert_eq!(
        shown["statusMessage"],
        "its runner stopped, so it is resuming"
    );
    wait_for("the runner to be resumed", || running(&m, task))?;
    Ok(())
}

#[test]
fn local_4_3_a_refused_authorisation_changes_no_file_and_echoes_nothing() -> Res {
    let (m, credential) = agent("agent-local-4-3-refused")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let malformed = "MALFORMED-ID-3b9e";
    let reply = pass(&m, &credential, task, malformed)?;
    assert_eq!(refusal(&reply), "os.authorisation_malformed");
    assert!(!reply.to_string().contains(malformed));
    assert_eq!(kept(&m, task), None);
    pass(&m, &credential, task, AUTHORISATION)?;
    let other = "cd".repeat(32);
    for second in [other.as_str(), AUTHORISATION] {
        let reply = pass(&m, &credential, task, second)?;
        assert_eq!(refusal(&reply), "os.authorisation_given");
        assert!(!reply.to_string().contains(second));
        assert_eq!(kept(&m, task), Some(format!("{AUTHORISATION}\n")));
    }
    // A task that is not an agent-started hyalOS task.
    let other_task = submit(
        &m,
        Event::TaskCreated {
            request: Digest::from_bytes([7; 32]),
        },
    )?;
    for task in [other_task, 999] {
        let reply = pass(&m, &credential, task, AUTHORISATION)?;
        assert_eq!(refusal(&reply), "there is no such task");
        assert!(!reply.to_string().contains(AUTHORISATION));
        assert_eq!(kept(&m, task), None);
    }
    Ok(())
}

#[test]
fn local_4_3_pass_authorisation_keeps_the_identifier_once() -> Res {
    let (m, credential) = agent("agent-local-4-3-kept")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let before = m.events()?.len();
    let reply = pass(&m, &credential, task, AUTHORISATION)?;
    assert_eq!(reply["isError"], false, "{reply}");
    assert!(!reply.to_string().contains(AUTHORISATION));
    assert_eq!(kept(&m, task), Some(format!("{AUTHORISATION}\n")));
    let path = m.runs().join(format!("task-{task}.authorisation"));
    assert_eq!(
        std::fs::metadata(&path)?.permissions().mode() & 0o777,
        0o600
    );
    assert!(
        !m.runs()
            .join(format!("task-{task}.authorisation.tmp"))
            .exists()
    );
    assert_eq!(m.events()?.len(), before);
    Ok(())
}

#[test]
fn local_4_3_a_malformed_file_is_replaced() -> Res {
    let (m, credential) = agent("agent-local-4-3-replaced")?;
    let _runners = m.runners();
    let task = waiting(&m, &credential)?;
    let path = m.runs().join(format!("task-{task}.authorisation"));
    std::fs::write(&path, "short\n")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    let reply = pass(&m, &credential, task, AUTHORISATION)?;
    assert_eq!(reply["isError"], false, "{reply}");
    assert_eq!(kept(&m, task), Some(format!("{AUTHORISATION}\n")));
    Ok(())
}

#[test]
fn local_4_3_a_malformed_file_reads_as_waiting_on_authorisation() -> Res {
    let (m, credential) = agent("agent-local-4-3-reads")?;
    let _runners = m.runners();
    let out = m.decision(&["os", "sign", PROGRAM])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let task = waiting(&m, &credential)?;
    let path = m.runs().join(format!("task-{task}.authorisation"));
    let long = format!("{AUTHORISATION}a\n");
    let bare = AUTHORISATION.to_string();
    let well = format!("{AUTHORISATION}\n");
    for (text, mode) in [
        (long.as_str(), 0o600),
        (bare.as_str(), 0o600),
        (well.as_str(), 0o644),
    ] {
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, text)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
        assert_eq!(
            status(&m, &credential, task)?.1,
            authorise_row(),
            "{text:?} {mode:o}"
        );
    }
    Ok(())
}

#[test]
fn local_4_3_an_ended_task_answers_task_not_waiting() -> Res {
    let (m, credential) = agent("agent-local-4-3-ended")?;
    let _runners = m.runners();
    let first = waiting(&m, &credential)?;
    let out = m.decision(&["cancel", &first.to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    ended(&m, first)?;
    let reply = pass(&m, &credential, first, AUTHORISATION)?;
    assert_eq!(refusal(&reply), "os.task_not_waiting");
    assert_eq!(kept(&m, first), None);
    // An ended task that already keeps an identifier.
    m.identity(OTHER)?;
    let second = waiting(&m, &credential)?;
    pass(&m, &credential, second, AUTHORISATION)?;
    m.run(&["stop", &second.to_string()])?;
    ended(&m, second)?;
    let reply = pass(&m, &credential, second, &"cd".repeat(32))?;
    assert_eq!(refusal(&reply), "os.task_not_waiting");
    assert_eq!(kept(&m, second), Some(format!("{AUTHORISATION}\n")));
    Ok(())
}
