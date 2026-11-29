//! CI runs every test file of this crate that only a build without `test-trust` compiles, in a
//! build without the feature (#484). The workspace's test step passes `hyalos-audit/test-trust`,
//! and features unify, so there such a file compiles to nothing: only a step of its own runs it.
//! This test reads `ci.yml`, so that step cannot silently lose a file or gain the feature. It is
//! built in every build, so the workspace's run with the feature runs it.

use std::fs;
use std::path::Path;

const GATE: &str = "#![cfg(not(feature = \"test-trust\"))]";
const STEP: &str =
    "run: cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit ";

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The stems of `tests/*.rs` files whose crate attribute builds them only without `test-trust`.
fn default_build_only() -> Vec<String> {
    let mut stems: Vec<String> = fs::read_dir(crate_dir().join("tests"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .filter(|path| {
            fs::read_to_string(path)
                .unwrap()
                .lines()
                .any(|line| line.trim() == GATE)
        })
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    stems.sort();
    stems
}

#[test]
fn ci_runs_every_default_build_test_without_the_feature() {
    let stems = default_build_only();
    for known in ["no_spike_profile", "no_stand_in", "no_stand_in_v5"] {
        assert!(stems.iter().any(|s| s == known), "{known} is not gated");
    }
    let ci = fs::read_to_string(crate_dir().join("../../.github/workflows/ci.yml")).unwrap();
    let job = ci
        .split("\n  hyalos-os:\n")
        .nth(1)
        .expect("the hyalos-os job")
        .split("\n\n  #")
        .next()
        .unwrap();
    let with = job
        .find("--features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches")
        .expect("the workspace's tests run with the feature");
    let at = job.find(STEP).expect("a step tests hyalos-audit alone");
    assert!(
        with < at,
        "the default-build step runs after the workspace's"
    );
    let line = job[at..].lines().next().unwrap();
    assert!(
        !line.contains("--features"),
        "the step passes a feature: {line}"
    );
    let named: Vec<&str> = line
        .split(" --test ")
        .skip(1)
        .map(|t| t.split_whitespace().next().unwrap())
        .collect();
    for stem in &stems {
        assert!(named.contains(&stem.as_str()), "CI does not run {stem}");
    }
    let env = &job[at + line.len()..];
    let env = &env[..env.find("\n      - ").unwrap_or(env.len())];
    assert!(
        env.contains("HYALOS_REQUIRE_KVM: \"1\"") && env.contains("HYALOS_REQUIRE_LANDLOCK: \"1\"")
    );
}
