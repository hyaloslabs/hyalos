//! `EFFECTS.md` lists exactly the kinds a contract may grant, each with every column (1.2 of
//! `docs/plans/hyalos-kernel-connectors`, design.md §2.12).

use super::KINDS;
use std::fs;
use std::path::Path;

const COLUMNS: [&str; 10] = [
    "Number",
    "SDK group and method",
    "Tool",
    "Binding destination",
    "Credential",
    "Body rules",
    "Template",
    "Request",
    "Receipt",
    "Failures",
];

/// The cells of one table line. The table holds no escaped `|`.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    line.strip_prefix('|')
        .and_then(|l| l.strip_suffix('|'))
        .unwrap_or_else(|| panic!("not a whole row: {line}"))
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

/// The kinds `doc`'s one table lists, or why the table is not `COLUMNS` with a full row a kind.
fn kinds(doc: &str) -> Result<Vec<i32>, String> {
    let mut lines = doc.lines().filter(|l| l.trim_start().starts_with('|'));
    let header = cells(lines.next().ok_or("no table")?);
    if header != COLUMNS {
        return Err(format!("the header is {header:?}"));
    }
    let rule = cells(lines.next().ok_or("no rule")?);
    if rule != ["---"; COLUMNS.len()] {
        return Err(format!("the rule is {rule:?}"));
    }
    lines
        .map(|line| {
            let row = cells(line);
            if row.len() != COLUMNS.len() || row.iter().any(String::is_empty) {
                return Err(format!("a column is missing: {}", row[0]));
            }
            let number = row[0].trim_matches('`');
            number.parse().map_err(|_| format!("no kind: {number}"))
        })
        .collect()
}

fn effects_md() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap()
}

#[test]
fn connectors_1_2_effects_md_lists_exactly_the_contracts_kinds() {
    assert_eq!(kinds(&effects_md()), Ok(KINDS.to_vec()));
}

#[test]
fn connectors_1_2_a_missing_kind_or_column_is_found() {
    let doc = effects_md();
    let last = doc.lines().last().unwrap();
    assert!(last.starts_with("| `1` |"));
    // A kind dropped, and one listed that no contract may grant.
    assert_eq!(kinds(&doc.replace(last, "")), Ok(vec![0]));
    let two = last.replacen("`1`", "`2`", 1);
    assert_eq!(kinds(&format!("{doc}{two}\n")), Ok(vec![0, 1, 2]));
    for (column, name) in COLUMNS.iter().enumerate() {
        // The cell left out, and left empty.
        let mut row = cells(last);
        row.remove(column);
        let short = format!("| {} |", row.join(" | "));
        assert!(kinds(&doc.replace(last, &short)).is_err(), "{column}");
        row.insert(column, String::new());
        let empty = format!("| {} |", row.join(" | "));
        assert!(kinds(&doc.replace(last, &empty)).is_err(), "{column}");
        let renamed = doc.replacen(&format!("| {name} |"), "| Other |", 1);
        assert_ne!(renamed, doc);
        assert!(kinds(&renamed).is_err(), "{column}");
    }
}
