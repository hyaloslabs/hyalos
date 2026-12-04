//! Kind `1`: one Discord webhook message (design.md §2.8, §2.16 A10, A17 and B1 of
//! `docs/plans/hyalos-kernel-connectors`, and `hyalos-os/EFFECTS.md`).

use crate::{Failed, post};
use std::time::Duration;

/// Discord's origin, the only one a release build sends to.
pub const ORIGIN: &str = "https://discord.com";
/// The fixed first line of every message.
pub const HEADER: &str = "Summary sent by one bounded task on hyalOS.";
/// The most characters a message may hold, counted as Unicode scalar values.
pub const LIMIT: usize = 2_000;
/// The code-block fence a body may not hold.
const FENCE: &str = "```";

/// The webhook's path when `url` is exactly `https://discord.com/api/webhooks/<digits>/<token>`,
/// the token of `[A-Za-z0-9_-]+` with nothing after it (design §2.16 A10).
pub fn path(url: &str) -> Result<&str, Failed> {
    let path = url.strip_prefix(ORIGIN).ok_or(Failed)?;
    let (id, token) = path
        .strip_prefix("/api/webhooks/")
        .and_then(|rest| rest.split_once('/'))
        .ok_or(Failed)?;
    let token_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let well_formed = !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
        && !token.is_empty()
        && token.bytes().all(token_byte);
    if well_formed { Ok(path) } else { Err(Failed) }
}

/// The message: the fixed header, a blank line, and the body in a `text` code block whose closing
/// fence ends the message. A body holding the fence, or a message over [`LIMIT`], is refused.
pub fn message(body: &str) -> Result<String, Failed> {
    if body.contains(FENCE) {
        return Err(Failed);
    }
    let message = format!("{HEADER}\n\n{FENCE}text\n{body}\n{FENCE}");
    if message.chars().count() > LIMIT {
        return Err(Failed);
    }
    Ok(message)
}

/// The request's JSON: the message, every mention off, and no embeds (`"flags": 4`).
pub fn request(message: &str) -> String {
    serde_json::json!({"content": message, "allowed_mentions": {"parse": []}, "flags": 4})
        .to_string()
}

/// The receipt `discord:<id>`, from the reply's `id` alone: a string of 1 to 20 digits.
pub fn receipt(reply: &[u8]) -> Result<String, Failed> {
    let reply: serde_json::Value = serde_json::from_slice(reply).map_err(|_| Failed)?;
    let id = reply.get("id").and_then(|id| id.as_str()).ok_or(Failed)?;
    if (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()) {
        Ok(format!("discord:{id}"))
    } else {
        Err(Failed)
    }
}

/// Posts `body` to the webhook `url` names, at `origin`: the URL's form and the body are checked
/// before any connection, then one `POST <path>?wait=true` is made, answered `200`.
pub fn send(origin: &str, url: &str, body: &str, timeout: Duration) -> Result<String, Failed> {
    let path = path(url)?;
    let json = request(&message(body)?);
    let headers = [("User-Agent", "hyalos-effect-discord")];
    let reply = post(
        origin,
        &format!("{path}?wait=true"),
        &headers,
        &json,
        200,
        timeout,
    )?;
    receipt(&reply)
}
