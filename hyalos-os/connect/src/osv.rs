//! The OSV source connector (design.md §2.9, §2.10, §2.16 A7 and A8, and ADR-012 of
//! `docs/plans/hyalos-kernel-connectors`): one batch query for the declared list, then one `GET` per
//! distinct advisory id, and one data record per (declared entry, advisory) pair. OSV takes no
//! credential (Slice 4's probe). Every request carries only declared package data or an id taken
//! from a reply, and checked against A7's form.

use crate::{Failed, get, post};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

/// OSV's API origin, the only one a release build sends to.
pub const ORIGIN: &str = "https://api.osv.dev";
/// The most data records, and so the most distinct ids, one run may give (`QUESTION_CEILING`).
pub const MAX_PAIRS: usize = 200;
const AGENT: [(&str, &str); 1] = [("User-Agent", "hyalos-source-osv")];

/// One declared entry: its ecosystem, name and version.
pub type Entry = [String; 3];

/// The declared list (design §2.9): one entry per line, a last newline optional, each line exactly
/// three fields separated by one space, each 1 to 128 bytes of `[A-Za-z0-9._+:/@-]`. An empty
/// list, a malformed line or two equal lines is a failure.
pub fn packages(text: &[u8]) -> Result<Vec<Entry>, Failed> {
    let field = |f: &[u8]| {
        (1..=128).contains(&f.len())
            && f.iter()
                .all(|b| b.is_ascii_alphanumeric() || b"._+:/@-".contains(b))
    };
    let mut seen = BTreeSet::new();
    let text = text.strip_suffix(b"\n").unwrap_or(text);
    let mut entries = Vec::new();
    for line in text.split(|b| *b == b'\n') {
        let fields: Vec<&[u8]> = line.split(|b| *b == b' ').collect();
        let [ecosystem, name, version] = fields[..] else {
            return Err(Failed);
        };
        if !fields.iter().all(|f| field(f)) || !seen.insert(line) {
            return Err(Failed);
        }
        let own = |f: &[u8]| String::from_utf8(f.to_vec()).map_err(|_| Failed);
        entries.push([own(ecosystem)?, own(name)?, own(version)?]);
    }
    Ok(entries)
}

/// The data records for `entries`, in the list's order and then by id in byte order (design
/// §2.10): none when OSV lists no advisory for any entry. The batch reply's shape and its pair count
/// are checked before any `GET` (A8).
pub fn records(origin: &str, entries: &[Entry], timeout: Duration) -> Result<Vec<Vec<u8>>, Failed> {
    let queries: Vec<Value> = entries
        .iter()
        .map(|[ecosystem, name, version]| {
            json!({"package": {"ecosystem": ecosystem, "name": name}, "version": version})
        })
        .collect();
    let query = json!({ "queries": queries }).to_string();
    let reply = post(origin, "/v1/querybatch", &AGENT, &query, 200, timeout)?;
    let matched = matched(&reply, entries.len())?;
    if matched.iter().map(BTreeSet::len).sum::<usize>() > MAX_PAIRS {
        return Err(Failed);
    }
    let mut advisories = BTreeMap::new();
    for id in matched.iter().flatten() {
        if !advisories.contains_key(id) {
            advisories.insert(id, advisory(origin, id, timeout)?);
        }
    }
    let mut out = Vec::new();
    for ([ecosystem, name, version], ids) in entries.iter().zip(&matched) {
        for id in ids {
            let [severity, summary] = &advisories[id];
            let record = [id, ecosystem, name, version, severity, summary].map(|f| clean(f));
            out.push(record.join("\t").into_bytes());
        }
    }
    Ok(out)
}

/// The ids the batch reply lists for each entry. It must be `{"results": [...]}` with one result per
/// entry, each `{}` or `{"vulns": [...]}`, each advisory `{"id": ..., "modified": ...}` with
/// `modified` optional (Slice 4's probe). Any other key, a `next_page_token` among them, an id
/// outside A7's form or an id listed twice for one entry is a failure.
fn matched(reply: &[u8], entries: usize) -> Result<Vec<BTreeSet<String>>, Failed> {
    let reply: Value = serde_json::from_slice(reply).map_err(|_| Failed)?;
    let results = only(&reply, &["results"])?.get("results");
    let results = results.and_then(Value::as_array).ok_or(Failed)?;
    if results.len() != entries {
        return Err(Failed);
    }
    let mut matched = Vec::new();
    for result in results {
        let vulns = match only(result, &["vulns"])?.get("vulns") {
            None => &[],
            Some(vulns) => vulns.as_array().ok_or(Failed)?.as_slice(),
        };
        let mut ids = BTreeSet::new();
        for vuln in vulns {
            let id = only(vuln, &["id", "modified"])?.get("id");
            let id = id.and_then(Value::as_str).filter(|id| well_formed(id));
            let modified = vuln.get("modified").is_none_or(Value::is_string);
            if !modified || !ids.insert(id.ok_or(Failed)?.to_string()) {
                return Err(Failed);
            }
        }
        matched.push(ids);
    }
    Ok(matched)
}

/// One advisory's severity and summary, each `-` when absent, from its `GET`. The reply's `id` must
/// be the requested one (A7).
fn advisory(origin: &str, id: &str, timeout: Duration) -> Result<[String; 2], Failed> {
    let reply = get(origin, &format!("/v1/vulns/{id}"), &AGENT, 200, timeout)?;
    let reply: Value = serde_json::from_slice(&reply).map_err(|_| Failed)?;
    if reply.get("id").and_then(Value::as_str) != Some(id) || reply.get("next_page_token").is_some()
    {
        return Err(Failed);
    }
    let severity = reply.pointer("/database_specific/severity");
    let summary = match reply.get("summary") {
        None => "-",
        Some(summary) => summary.as_str().ok_or(Failed)?,
    };
    let severity = severity.and_then(Value::as_str).unwrap_or("-");
    Ok([severity.to_string(), summary.to_string()])
}

/// `value` when it is an object whose keys are all in `keys`.
fn only<'a>(value: &'a Value, keys: &[&str]) -> Result<&'a Value, Failed> {
    let object = value.as_object().ok_or(Failed)?;
    match object.keys().all(|k| keys.contains(&k.as_str())) {
        true => Ok(value),
        false => Err(Failed),
    }
}

/// Whether `id` is of A7's form, `[A-Za-z0-9._:-]{1,64}`, and not `.` or `..`, which a URL path
/// would resolve.
pub fn well_formed(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
        && !matches!(id, "." | "..")
}

/// A field with each tab, carriage return and newline made one space (design §2.10).
fn clean(field: &str) -> String {
    field.replace(['\t', '\r', '\n'], " ")
}
