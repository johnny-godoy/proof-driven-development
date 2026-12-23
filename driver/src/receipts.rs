//! Receipts and the log `plan/events.jsonl` (decision 0006, proposal 0009 step 4).
//!
//! The driver has three duties here, and decides nothing that the core decides:
//! - It checks each receipt against `.pdd/schemas/receipt.schema.json` before it writes it.
//! - It encodes each log entry as one line of canonical JSON, `{"content":<record>,"prev":"<hex>"}`, and reads each
//!   line back to the same entry.
//! - It hands the core's `append` the SHA-256 of the last line, and the core's `verify` the SHA-256 of line i at
//!   position i. The chain logic is the core's.
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core's `requires` are not checked at run time: the
//! tests in `driver/tests/receipts.rs` sample that the hashes the driver hands over are the true ones.

use crate::config::Problem;
use pdd_core::receipts::chain::{self, ExecEntry};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;
use vstd::prelude::Ghost;

/// The receipt schema, as committed.
const RECEIPT_SCHEMA: &str = include_str!("../../.pdd/schemas/receipt.schema.json");

/// The result of one gate run, in the form a receipt writes it. It is the JSON form of the core's
/// `pdd_core::gate_plan::spec::GateResult`, which has no serde derives. The two conversions below match every
/// variant, so a new variant in the core stops the driver from compiling until this form follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GateResult {
    Pass,
    Fail,
    Unknown,
}

impl From<&pdd_core::gate_plan::spec::GateResult> for GateResult {
    fn from(r: &pdd_core::gate_plan::spec::GateResult) -> Self {
        use pdd_core::gate_plan::spec::GateResult as Core;
        match r {
            Core::Pass => GateResult::Pass,
            Core::Fail => GateResult::Fail,
            Core::Unknown => GateResult::Unknown,
        }
    }
}

impl From<GateResult> for pdd_core::gate_plan::spec::GateResult {
    fn from(r: GateResult) -> Self {
        use pdd_core::gate_plan::spec::GateResult as Core;
        match r {
            GateResult::Pass => Core::Pass,
            GateResult::Fail => Core::Fail,
            GateResult::Unknown => Core::Unknown,
        }
    }
}

/// One gate run, with the fields the method names (decision 0006 gives their types).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub gate: String,
    /// SHA-256 digests of the gate's inputs, as lowercase hex.
    pub input_hashes: Vec<String>,
    /// One line per tool, for example "verus 0.2026.12.13".
    pub tool_versions: Vec<String>,
    pub result: GateResult,
    /// Seconds since the Unix epoch.
    pub time: u64,
    pub model: String,
}

/// One entry of the log, as the driver reads it: the content (canonical JSON bytes) and the link (raw hash bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub content: Vec<u8>,
    pub prev: Vec<u8>,
}

/// A whole log as read from disk. `hashes[i]` is the SHA-256 of `lines[i]`, and `entries[i]` is what `lines[i]`
/// decodes to.
#[derive(Debug, Default)]
pub struct Log {
    pub lines: Vec<String>,
    pub entries: Vec<Entry>,
    pub hashes: Vec<Vec<u8>>,
}

fn problem(file: &Path, reason: impl Into<String>) -> Problem {
    Problem { file: file.display().to_string(), reason: reason.into() }
}

/// SHA-256 of `bytes`. Always 32 bytes, so never the empty start value.
pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

/// Lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The inverse of `hex`. Only lowercase hex of even length, so each byte string has exactly one text.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// Canonical JSON: object keys sorted by their UTF-8 bytes, no insignificant whitespace, strings escaped as
/// `serde_json` escapes them. Only integers are allowed as numbers, because a float has more than one text.
pub fn canonical(value: &Value) -> Result<String, String> {
    let mut out = String::new();
    write_canonical(value, &mut out)?;
    Ok(out)
}

fn write_canonical(value: &Value, out: &mut String) -> Result<(), String> {
    match value {
        Value::Null | Value::Bool(_) | Value::String(_) => out.push_str(&value.to_string()),
        Value::Number(n) => {
            if !(n.is_u64() || n.is_i64()) {
                return Err(format!("the number {n} is not an integer"));
            }
            out.push_str(&n.to_string());
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*key).clone()).to_string());
                out.push(':');
                write_canonical(&map[*key], out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// The line of an entry, without the newline. `content` must be canonical JSON. The keys `content` and `prev` are
/// in sorted order, so the line is the canonical JSON of the object `{"content": ..., "prev": ...}`.
pub fn encode_line(entry: &Entry) -> String {
    let content = std::str::from_utf8(&entry.content).expect("the content is canonical JSON, so UTF-8");
    format!("{{\"content\":{content},\"prev\":\"{}\"}}", hex(&entry.prev))
}

/// The entry of a line. Refuses a line that is not exactly the encoding of the entry it parses to, so a line and an
/// entry match one to one, and the hash of the line is the hash of the entry.
pub fn decode_line(line: &str) -> Result<Entry, String> {
    let value: Value = serde_json::from_str(line).map_err(|e| format!("not valid JSON: {e}"))?;
    let Value::Object(map) = &value else { return Err("not a JSON object".into()) };
    if map.len() != 2 || !map.contains_key("content") || !map.contains_key("prev") {
        return Err("an entry has exactly the fields 'content' and 'prev'".into());
    }
    let content = canonical(&map["content"])?.into_bytes();
    let Value::String(prev_hex) = &map["prev"] else { return Err("'prev' is not a string".into()) };
    let prev = unhex(prev_hex).ok_or("'prev' is not lowercase hex")?;
    let entry = Entry { content, prev };
    if encode_line(&entry) != line {
        return Err("the line is not in canonical form".into());
    }
    Ok(entry)
}

/// Read a log. A missing file is the empty log. Every line ends with a newline; a last line without one is a torn
/// write and a problem.
pub fn read_log(path: &Path) -> Result<Log, Problem> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Log::default()),
        Err(e) => return Err(problem(path, format!("cannot read: {e}"))),
    };
    if !text.is_empty() && !text.ends_with('\n') {
        return Err(problem(path, "the last line has no newline"));
    }
    let mut log = Log::default();
    for (i, line) in text.lines().enumerate() {
        let entry = decode_line(line).map_err(|e| problem(path, format!("line {}: {e}", i + 1)))?;
        log.hashes.push(sha256(line.as_bytes()));
        log.entries.push(entry);
        log.lines.push(line.to_string());
    }
    Ok(log)
}

fn exec_chain(entries: &[Entry]) -> Vec<ExecEntry> {
    entries.iter().map(|e| ExecEntry { content: e.content.clone(), prev: e.prev.clone() }).collect()
}

/// Check a whole log through the core's `verify`. `Ok(false)` is the core's rejection; `Err` is a log the driver
/// cannot read as entries.
pub fn verify_log(path: &Path) -> Result<bool, Problem> {
    let log = read_log(path)?;
    // The core's `hash` is SHA-256 of the encoded line. It is ghost: only the hashes below exist at run time.
    Ok(chain::verify(Ghost::assume_new(), &exec_chain(&log.entries), &log.hashes))
}

/// Append one record to the log through the core's `append`, and return the line written. The driver hands the core
/// the SHA-256 of the last line and writes the entry the core returns. It does not check the old chain: the driver
/// checks the whole log with `verify_log` at start.
pub fn append_record(path: &Path, content: &Value) -> Result<String, Problem> {
    let content = canonical(content).map_err(|e| problem(path, format!("content: {e}")))?;
    let log = read_log(path)?;
    let last_hash = log.hashes.last().cloned().unwrap_or_default();
    let chain = chain::append(Ghost::assume_new(), exec_chain(&log.entries), content.into_bytes(), last_hash);
    let new = chain.last().expect("the core appends exactly one entry");
    let line = encode_line(&Entry { content: new.content.clone(), prev: new.prev.clone() });
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| problem(path, format!("cannot open for append: {e}")))?;
    file.write_all(format!("{line}\n").as_bytes()).map_err(|e| problem(path, format!("cannot write: {e}")))?;
    Ok(line)
}

/// The content of each entry of the log, from the first.
pub(crate) fn log_contents(path: &Path) -> Result<Vec<Value>, Problem> {
    let log = read_log(path)?;
    log.entries
        .iter()
        .map(|e| serde_json::from_slice(&e.content).map_err(|e| problem(path, format!("content: {e}"))))
        .collect()
}

/// Check a receipt, as JSON, against the receipt schema. Reports every problem.
pub fn check_receipt(value: &Value, source: &Path) -> Result<Receipt, Vec<Problem>> {
    let schema: Value = serde_json::from_str(RECEIPT_SCHEMA).expect("the committed schema is valid JSON");
    let validator = jsonschema::validator_for(&schema).expect("the committed schema is a valid JSON schema");
    let errors: Vec<Problem> = validator
        .iter_errors(value)
        .map(|e| problem(source, format!("schema: {e} at '{}'", e.instance_path)))
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    serde_json::from_value(value.clone())
        .map_err(|e| vec![problem(source, format!("schema passed but the driver cannot read it: {e}"))])
}

/// Check a receipt against the schema, then append it to the log.
pub fn write_receipt(path: &Path, receipt: &Receipt) -> Result<String, Vec<Problem>> {
    let value = serde_json::to_value(receipt).expect("a receipt is representable as JSON");
    check_receipt(&value, path)?;
    append_record(path, &value).map_err(|p| vec![p])
}
