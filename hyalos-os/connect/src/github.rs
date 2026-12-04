//! Kind `0`: one GitHub issue comment (design.md §2.7, §2.16 A6, A9, A17 and B1 of
//! `docs/plans/hyalos-kernel-connectors`, and `hyalos-os/EFFECTS.md`).

use crate::{Failed, post};
use std::time::Duration;

/// GitHub's API origin, the only one a release build sends to.
pub const ORIGIN: &str = "https://api.github.com";
/// The fixed first line of every comment, today's (`Live::notify` in `monitor/src/live.rs`).
pub const HEADER: &str = "Digest sent by one bounded task on the hyalOS kernel spike.";
/// The fence a body may not hold (`FENCE` in `monitor/src/live.rs`).
const FENCE: &str = "~~~~";

/// A bound issue or pull request: the tool's two arguments, each of design §2.16 A6's form.
pub struct Destination<'a> {
    owner: &'a str,
    repo: &'a str,
    issue: &'a str,
}

/// The destination when `repo` is `<owner>/<repo>` with exactly one `/`, the owner of
/// `[A-Za-z0-9-]+` and the repository of `[A-Za-z0-9._-]+` but neither `.` nor `..`, and `issue` is
/// a decimal greater than 0 with no leading zero (A6).
pub fn destination<'a>(repo: &'a str, issue: &'a str) -> Result<Destination<'a>, Failed> {
    let (owner, repo) = repo.split_once('/').ok_or(Failed)?;
    let of = |s: &str, more: &[u8]| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || more.contains(&b))
    };
    let well_formed = !owner.is_empty()
        && of(owner, b"-")
        && !matches!(repo, "" | "." | "..")
        && of(repo, b"._-")
        && issue.bytes().all(|b| b.is_ascii_digit())
        && !matches!(issue.bytes().next(), None | Some(b'0'));
    match well_formed {
        true => Ok(Destination { owner, repo, issue }),
        false => Err(Failed),
    }
}

/// The comment, byte for byte today's: the fixed header, a blank line, and the body inside a
/// `~~~~text` fence whose closing line ends with a newline. A body holding the fence is refused.
pub fn comment(body: &str) -> Result<String, Failed> {
    match body.contains(FENCE) {
        true => Err(Failed),
        false => Ok(format!("{HEADER}\n\n{FENCE}text\n{body}\n{FENCE}\n")),
    }
}

/// The receipt: the reply's `html_url` when it is exactly one of A9's two forms for `to`, owner and
/// repository compared ASCII case-insensitively and the issue number exactly.
pub fn receipt(reply: &[u8], to: &Destination) -> Result<String, Failed> {
    let reply: serde_json::Value = serde_json::from_slice(reply).map_err(|_| Failed)?;
    let url = reply.get("html_url").and_then(|u| u.as_str());
    let url = url.ok_or(Failed)?;
    let rest = url.strip_prefix("https://github.com/").ok_or(Failed)?;
    let parts: Vec<&str> = rest.splitn(4, '/').collect();
    let [owner, repo, kind, tail] = parts[..] else {
        return Err(Failed);
    };
    let (issue, id) = tail.split_once("#issuecomment-").ok_or(Failed)?;
    let matches = owner.eq_ignore_ascii_case(to.owner)
        && repo.eq_ignore_ascii_case(to.repo)
        && matches!(kind, "issues" | "pull")
        && issue == to.issue
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit());
    match matches {
        true => Ok(url.to_string()),
        false => Err(Failed),
    }
}

/// Posts `body` as one comment on `to` with `token`, at `origin`: the body is checked before any
/// connection, then one `POST /repos/<owner>/<repo>/issues/<issue>/comments` is made, answered
/// `201`.
pub fn send(
    origin: &str,
    to: &Destination,
    token: &str,
    body: &str,
    timeout: Duration,
) -> Result<String, Failed> {
    let json = serde_json::json!({ "body": comment(body)? }).to_string();
    let path = format!(
        "/repos/{}/{}/issues/{}/comments",
        to.owner, to.repo, to.issue
    );
    let bearer = ["Bearer ", token].concat();
    let headers = [
        ("Authorization", bearer.as_str()),
        ("Accept", "application/vnd.github+json"),
        ("X-GitHub-Api-Version", "2022-11-28"),
        ("User-Agent", "hyalos-effect-github"),
    ];
    let reply = post(origin, &path, &headers, &json, 201, timeout)?;
    receipt(&reply, to)
}
