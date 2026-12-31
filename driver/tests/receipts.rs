//! Receipts and the log `plan/events.jsonl` (decision 0006, proposal 0009 step 4).
//!
//! These tests sample the driver's duties: each line reads back to its entry, line i is hashed at position i, a log
//! with one changed line is rejected by the core's `verify`, and a receipt without a field is refused.

use pdd_driver::receipts::{
    append_record, canonical, check_receipt, decode_line, encode_line, hex, read_log, sha256, verify_log,
    write_receipt, Entry, GateResult, Receipt,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// A fresh log path under Cargo's temporary directory for integration tests. The file does not exist yet.
fn fresh_log(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("receipts").join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.join("events.jsonl")
}

fn receipt(gate: &str, result: GateResult, time: u64) -> Receipt {
    Receipt {
        gate: gate.into(),
        input_hashes: vec![hex(&sha256(gate.as_bytes()))],
        tool_versions: vec!["verus 0.2026.12.13".into()],
        result,
        time,
        model: "example-model".into(),
    }
}

/// A log of three receipts, written through the driver.
fn log_of_three(name: &str) -> PathBuf {
    let path = fresh_log(name);
    write_receipt(&path, &receipt("verify", GateResult::Pass, 100)).unwrap();
    write_receipt(&path, &receipt("axioms", GateResult::Fail, 101)).unwrap();
    write_receipt(&path, &receipt("mutants", GateResult::Unknown, 102)).unwrap();
    path
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path).unwrap().lines().map(String::from).collect()
}

fn write_lines(path: &Path, lines: &[String]) {
    fs::write(path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
}

#[test]
fn an_empty_log_verifies() {
    let path = fresh_log("empty");
    assert_eq!(verify_log(&path), Ok(true), "a missing file is the empty log");
    fs::write(&path, "").unwrap();
    assert_eq!(verify_log(&path), Ok(true), "an empty file is the empty log");
}

#[test]
fn a_log_of_three_receipts_verifies() {
    let path = log_of_three("three");
    assert_eq!(lines(&path).len(), 3);
    assert_eq!(verify_log(&path), Ok(true));
}

#[test]
fn the_first_entry_names_the_empty_value_and_each_later_one_the_sha256_of_the_line_before() {
    let path = log_of_three("links");
    let text = lines(&path);
    let log = read_log(&path).unwrap();
    assert!(log.entries[0].prev.is_empty());
    for i in 1..text.len() {
        assert_eq!(log.entries[i].prev, sha256(text[i - 1].as_bytes()));
        assert_eq!(log.entries[i].prev.len(), 32, "a SHA-256 digest is never the empty start value");
    }
}

#[test]
fn line_i_is_hashed_at_position_i() {
    let path = log_of_three("positions");
    let text = lines(&path);
    let log = read_log(&path).unwrap();
    assert_eq!(log.hashes.len(), text.len());
    for (i, line) in text.iter().enumerate() {
        assert_eq!(log.hashes[i], sha256(line.as_bytes()), "line {i}");
        assert_eq!(&log.lines[i], line);
    }
}

#[test]
fn each_line_reads_back_to_its_entry() {
    let path = log_of_three("read-back");
    let log = read_log(&path).unwrap();
    for (i, line) in lines(&path).iter().enumerate() {
        let entry = decode_line(line).unwrap();
        assert_eq!(entry, log.entries[i]);
        assert_eq!(&encode_line(&entry), line);
    }
    // The content of line 2 is the receipt that was written, field for field.
    let content: Value = serde_json::from_slice(&log.entries[1].content).unwrap();
    assert_eq!(content, serde_json::to_value(receipt("axioms", GateResult::Fail, 101)).unwrap());
}

#[test]
fn two_different_entries_never_give_the_same_line() {
    // Entries chosen to look alike: a content that holds the text of a link, a link that is a prefix of another,
    // keys in another order, and the empty content values.
    let contents = [
        json!({"a": 1, "b": 2}),
        json!({"b": 2, "a": 1}),
        json!("x\",\"prev\":\"00"),
        json!(""),
        json!(null),
        json!([]),
        json!({}),
        json!({"prev": ""}),
        json!({"content": {}, "prev": "00"}),
        json!("é ✓ \n \u{0}"),
        json!(-1),
    ];
    let prevs: [Vec<u8>; 4] = [vec![], vec![0], vec![0, 0], sha256(b"x")];
    let mut seen = std::collections::BTreeMap::new();
    for c in &contents {
        for p in &prevs {
            let entry = Entry { content: canonical(c).unwrap().into_bytes(), prev: p.clone() };
            let line = encode_line(&entry);
            assert!(!line.contains('\n'), "one entry is one line: {line}");
            assert_eq!(decode_line(&line).unwrap(), entry, "line {line} reads back to its entry");
            if let Some(other) = seen.insert(line.clone(), entry.clone()) {
                assert_eq!(other, entry, "two entries give the line {line}");
            }
        }
    }
    // The objects with the same keys in another order are one value, so one entry; every other pair differs.
    assert_eq!(seen.len(), (contents.len() - 1) * prevs.len());
}

#[test]
fn canonical_json_sorts_keys_and_has_no_whitespace() {
    let value = json!({"b": 1, "a": {"d": [1, "x y"], "c": null}, "é": true, "Z": -2});
    assert_eq!(canonical(&value).unwrap(), r#"{"Z":-2,"a":{"c":null,"d":[1,"x y"]},"b":1,"é":true}"#);
    assert!(canonical(&json!({"a": 0.5})).is_err(), "a float has more than one text");
}

#[test]
fn a_line_not_in_canonical_form_is_refused() {
    let entry = Entry { content: br#"{"a":1}"#.to_vec(), prev: vec![] };
    assert!(decode_line(&encode_line(&entry)).is_ok());
    for bad in [
        r#"{"content":{"a":1}, "prev":""}"#,
        r#"{"prev":"","content":{"a":1}}"#,
        r#"{"content":{"a":1},"prev":"","prev":""}"#,
        r#"{"content":{"a":1},"prev":"AB"}"#,
        r#"{"content":{"a":1},"prev":"abc"}"#,
        r#"{"content":{"a":1.0},"prev":""}"#,
        r#"{"content":{"a":1}}"#,
        r#"{"content":{"a":1},"prev":"","more":1}"#,
    ] {
        assert!(decode_line(bad).is_err(), "accepted {bad}");
    }
}

#[test]
fn a_log_with_one_changed_content_is_rejected() {
    let path = log_of_three("changed-content");
    let mut text = lines(&path);
    text[1] = text[1].replace("\"axioms\"", "\"axiomz\"");
    write_lines(&path, &text);
    assert!(read_log(&path).is_ok(), "the changed line is still canonical, so the core decides");
    assert_eq!(verify_log(&path), Ok(false));
}

#[test]
fn a_log_with_one_changed_link_is_rejected() {
    let path = log_of_three("changed-link");
    let mut text = lines(&path);
    let log = read_log(&path).unwrap();
    let mut prev = log.entries[2].prev.clone();
    prev[0] ^= 1;
    text[2] = encode_line(&Entry { content: log.entries[2].content.clone(), prev });
    write_lines(&path, &text);
    assert_eq!(verify_log(&path), Ok(false));
}

#[test]
fn a_log_with_a_first_entry_that_names_a_link_is_rejected() {
    let path = log_of_three("first-link");
    let mut text = lines(&path);
    let log = read_log(&path).unwrap();
    text[0] = encode_line(&Entry { content: log.entries[0].content.clone(), prev: sha256(b"") });
    write_lines(&path, &text);
    assert_eq!(verify_log(&path), Ok(false));
}

#[test]
fn a_log_with_a_removed_line_is_rejected() {
    for removed in [0, 1] {
        let path = log_of_three(&format!("removed-{removed}"));
        let mut text = lines(&path);
        text.remove(removed);
        write_lines(&path, &text);
        assert_eq!(verify_log(&path), Ok(false), "line {removed} removed");
    }
}

#[test]
fn a_log_with_two_lines_swapped_is_rejected() {
    let path = log_of_three("swapped");
    let mut text = lines(&path);
    text.swap(1, 2);
    write_lines(&path, &text);
    assert_eq!(verify_log(&path), Ok(false));
}

#[test]
fn a_log_with_its_last_line_removed_still_verifies() {
    // Decision 0006: a cut-off end is left to the CI signature and the protected branch, not to the chain.
    let path = log_of_three("truncated");
    let mut text = lines(&path);
    text.pop();
    write_lines(&path, &text);
    assert_eq!(verify_log(&path), Ok(true));
}

#[test]
fn a_log_with_a_torn_last_line_is_a_problem() {
    let path = log_of_three("torn");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, &text[..text.len() - 5]).unwrap();
    assert!(verify_log(&path).is_err());
}

#[test]
fn records_of_any_kind_share_the_chain() {
    let path = fresh_log("any-kind");
    write_receipt(&path, &receipt("verify", GateResult::Pass, 1)).unwrap();
    append_record(&path, &json!({"event": "blocked", "operation": 7})).unwrap();
    write_receipt(&path, &receipt("verify", GateResult::Pass, 2)).unwrap();
    assert_eq!(verify_log(&path), Ok(true));
}

fn receipt_controls() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls/receipts");
    let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("the controls directory exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    cases.sort();
    cases
}

/// A control is a directory with `receipt.json` and `expect`. Line 1 of `expect` is `accept` or `reject`; for
/// `reject`, line 2 is text that a problem must contain. An accept control is also written to a log, which must
/// verify, so a check that refuses everything fails here.
#[test]
fn every_receipt_control_behaves_as_expected() {
    let cases = receipt_controls();
    let names: Vec<String> = cases.iter().map(|c| c.file_name().unwrap().to_str().unwrap().to_string()).collect();
    assert!(names.iter().any(|n| n.starts_with("accept")), "no positive control");
    for field in ["gate", "input-hashes", "tool-versions", "result", "time", "model"] {
        assert!(names.contains(&format!("reject-missing-{field}")), "no control for a receipt without '{field}'");
    }
    let log = fresh_log("controls");
    let mut failed = Vec::new();
    for case in &cases {
        let expect = fs::read_to_string(case.join("expect")).unwrap();
        let mut expect_lines = expect.lines();
        let verdict = expect_lines.next().unwrap().trim();
        let reason = expect_lines.next().unwrap_or("").trim();
        let source = case.join("receipt.json");
        let value: Value = serde_json::from_str(&fs::read_to_string(&source).unwrap()).unwrap();
        let result = check_receipt(&value, &source);
        let ok = match (verdict, &result) {
            ("accept", Ok(r)) => write_receipt(&log, r).is_ok(),
            ("reject", Err(problems)) => problems.iter().any(|p| p.reason.contains(reason)),
            _ => false,
        };
        if !ok {
            failed.push(format!("{}: expected {verdict} '{reason}', got {result:?}", case.display()));
        }
    }
    assert!(failed.is_empty(), "controls failed:\n{}", failed.join("\n"));
    assert_eq!(verify_log(&log), Ok(true));
}
