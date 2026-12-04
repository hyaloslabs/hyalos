//! A release build's base-URL override (5.9, 6.6 and 9.6 of `docs/plans/hyalos-kernel-connectors`,
//! design.md §2.16 B2 and §6, release row). Built without `hyalos-connect`'s `test-switches` feature, a
//! connector's origin is its fixed one whatever the environment says; built with it, the override
//! wins. The lookup is a closure, so no test writes its own environment, and no request is made.
//!
//! CI runs this file without the feature in a step of its own, and with it in the workspace step,
//! so the same test shows that the feature is the only difference.

use hyalos_connect::{discord, github, origin, osv};
use std::env::VarError;

#[test]
fn connectors_5_9_tool_the_override_is_read_only_in_a_test_switches_build() {
    let lookup = |name: &str| match name {
        "HYALOS_TEST_CONNECT_BASE_URL" => Ok("http://127.0.0.1:1".to_string()),
        _ => Err(VarError::NotPresent),
    };
    let got = origin(discord::ORIGIN, lookup);
    if cfg!(feature = "test-switches") {
        assert_eq!(got, "http://127.0.0.1:1");
    } else {
        assert_eq!(got, "https://discord.com");
    }
}

#[test]
fn connectors_6_6_tool_the_github_tools_override_is_read_only_in_a_test_switches_build() {
    let lookup = |name: &str| match name {
        "HYALOS_TEST_CONNECT_BASE_URL" => Ok("http://127.0.0.1:1".to_string()),
        _ => Err(VarError::NotPresent),
    };
    let got = origin(github::ORIGIN, lookup);
    if cfg!(feature = "test-switches") {
        assert_eq!(got, "http://127.0.0.1:1");
    } else {
        assert_eq!(got, "https://api.github.com");
    }
}

#[test]
fn connectors_9_6_tool_the_osv_connectors_override_is_read_only_in_a_test_switches_build() {
    let lookup = |name: &str| match name {
        "HYALOS_TEST_CONNECT_BASE_URL" => Ok("http://127.0.0.1:1".to_string()),
        _ => Err(VarError::NotPresent),
    };
    let got = origin(osv::ORIGIN, lookup);
    if cfg!(feature = "test-switches") {
        assert_eq!(got, "http://127.0.0.1:1");
    } else {
        assert_eq!(got, "https://api.osv.dev");
    }
}
