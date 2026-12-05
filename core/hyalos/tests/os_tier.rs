//! S-04.4.e2, S-06.1 and S-06.3 (`docs/plans/hyalos-kernel-engine`, Slice 6): hyalOS steps leave
//! v1's coding runs as they were. A reader step of the shipped `fix_issue` workflow, on a host with
//! no hyalOS settings, still writes its `job.started` with the broker holding its credentials, and
//! a workflow file accepted before this change is accepted with the same steps. S-06.2.e1 is CI's
//! microVM job, which runs the substrate tests unchanged. No test here passes without running.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use hyalos::run_cmd::{Harness, Request, run_job};
use hyalos::workflow_run::{FIX_ISSUE, fix_issue};
use hyalos_substrate::{Substrate, choose};
use hyalos_substrate_contract::LocalProcessSubstrate;
use hyalos_types::workflow::Workflow;
use hyalos_types::{CredentialTier, Event, JobOutcome, Role};

mod common;

use common::{GitHub, Model, Res, World, dir};

/// A version 2 workflow with a deterministic step, as `core/hyalos/tests/plugin.rs` holds it.
const COMPOSED: &str = r#"{"version":2,"name":"scored","inputs":{"task":"operator_text"},"steps":[
  {"id":"score","role":"deterministic","plugin":"risk-score","reads":["task"],"instructions":"Score it.",
   "output":{"low":"bool"}},
  {"id":"fix","role":"actor","reads":["task","score.low"],"instructions":"Fix it."}]}"#;

fn local_detect() -> hyalos::run_cmd::Detect {
    Box::new(|image: &str| {
        choose(
            "linux",
            vec![Box::new(LocalProcessSubstrate::new(image)) as Box<dyn Substrate>],
            image,
        )
    })
}

/// `fix_issue` over issue 99, which the stand-in forge does not have: its reader step runs and
/// fails.
fn reader_run(name: &str) -> Res<(World, Vec<Event>)> {
    let repos = dir(&format!("{name}-repos"))?;
    let gh = GitHub::start(&repos, false)?;
    let world = World::new(name, Some(&gh))?;
    let model = Model::start(&[r#"{"kind": "docs", "size": "small", "clear": true}"#])?;
    world.use_model(&model)?;
    let request = Request {
        repo: "octo/repo".into(),
        issue: String::new(),
        issue_number: Some(99),
        base: "main".into(),
        image: "harness".into(),
        harness: Harness::Command(vec!["/bin/true".into()]),
        budget_tokens: 10_000,
        minutes: 2,
        egress_hosts: BTreeSet::new(),
        step_model: None,
        release_issue: false,
        await_release: false,
        nonce: None,
        skills: Default::default(),
        workflow: None,
    };
    let setup = world.setup(local_detect(), Duration::from_secs(10));
    let summary = run_job(&request, setup, &mut Vec::new())?;
    assert_eq!(summary.outcome, JobOutcome::Failed);
    let events = world.events()?;
    let _ = std::fs::remove_dir_all(&repos);
    Ok((world, events))
}

/// The tiers of the run's `job.started` events.
fn tiers(events: &[Event]) -> Vec<CredentialTier> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::JobStarted { credentials, .. } => Some(*credentials),
            _ => None,
        })
        .collect()
}

#[test]
fn engine_s_04_4_e2_tier_side_a_v1_reader_step_still_writes_broker_held() -> Res {
    let (_world, events) = reader_run("tier-reader")?;
    assert_eq!(tiers(&events), vec![CredentialTier::BrokerHeld]);
    Ok(())
}

#[test]
fn engine_s_06_1_e1_coding_side_fix_issue_runs_as_today_with_no_hyalos_settings() -> Res {
    let (world, events) = reader_run("tier-no-hyalos")?;
    let settings: PathBuf = world.config.join("hyalos-os").join("settings");
    assert!(!settings.exists(), "the host has no hyalOS settings");
    // The run ends as it always has: its one job ended, then the task completed, and no hyalOS
    // event or tier is in its log.
    // The world's setup approves its policy first; the run's own events follow it.
    let kinds: Vec<&str> = events
        .iter()
        .map(Event::kind)
        .skip_while(|kind| *kind == "policy.approved")
        .collect();
    assert_eq!(kinds.first(), Some(&"task.created"), "{kinds:?}");
    assert!(
        kinds.ends_with(&["job.ended", "task.completed"]),
        "{kinds:?}"
    );
    assert!(!kinds.contains(&"record.linked"), "{kinds:?}");
    assert_eq!(tiers(&events), vec![CredentialTier::BrokerHeld]);
    Ok(())
}

#[test]
fn engine_s_06_3_e1_workflow_side_a_version_1_workflow_file_is_accepted() -> Res {
    let checked = Workflow::parse(FIX_ISSUE).map_err(|e| format!("{e:?}"))?;
    let workflow = checked.workflow();
    assert_eq!(workflow.version, 1);
    let steps: Vec<(&str, Role)> = workflow
        .steps
        .iter()
        .map(|s| (s.id.as_str(), s.role))
        .collect();
    assert_eq!(
        steps,
        [
            ("triage", Role::Reader),
            ("plan", Role::Planner),
            ("fix", Role::Actor)
        ]
    );
    let shipped = fix_issue().map_err(|e| format!("{e:?}"))?;
    assert_eq!(shipped.workflow(), workflow);
    Ok(())
}

#[test]
fn engine_s_06_3_e2_workflow_side_a_version_2_workflow_with_a_deterministic_step_is_accepted() -> Res
{
    let checked = Workflow::parse(COMPOSED).map_err(|e| format!("{e:?}"))?;
    let workflow = checked.workflow();
    assert_eq!(workflow.version, 2);
    let steps: Vec<(&str, Role)> = workflow
        .steps
        .iter()
        .map(|s| (s.id.as_str(), s.role))
        .collect();
    assert_eq!(
        steps,
        [("score", Role::Deterministic), ("fix", Role::Actor)]
    );
    Ok(())
}
