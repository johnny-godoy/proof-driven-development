//! The gate runner: run the gates of one kind in the order of the plan, run their negative controls when they are not
//! fresh, and hand the results to the verified core for the verdict (proposal 0009, step 3; decision 0007).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It decides nothing that the core decides. The plan, a
//! broken gate and the verdict come from `pdd_core::gate_plan::plan`. The driver only runs processes, hashes files and
//! maps exit codes to results.
//!
//! Freshness. The record file holds, for each gate, the SHA-256 of its gate file, its command, and for each of its
//! controls the SHA-256 of the control directory and the result of the last control run. The driver reuses the
//! recorded control results of a gate only when all of these match the gate as it is now: the same gate file hash,
//! the same command, the same control names in the same order, and the same directory hash for every control. Any
//! other case reruns every control of that gate first: no record, a record that cannot be read, a changed gate file,
//! a changed control, or a control directory that is missing. So a result is reused only for the exact content it was
//! computed on, and a stale result is never handed over. We reuse because a control run can cost as much as a full
//! verifier run, and an unchanged gate on an unchanged control gives the same result.
//!
//! Limit: the hashes cover the gate file and the control directories, not the tools that the command calls. A new
//! verifier version with the same gate file reuses the old control results. A later unit can add the tool versions to
//! the hashed input.

use crate::config::GateFile;
use crate::start::exec_gate;
use pdd_core::gate_plan::plan::{plan, verdict, ExecGate, ExecGateRun};
use pdd_core::gate_plan::spec::{GateResult, Verdict};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How one command run ended, before the adapter maps it to a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The process exited with this code.
    Exited(i32),
    /// The process ended by a signal, so it has no exit code.
    Signaled,
    /// The process ran longer than the timeout, and the driver killed it.
    TimedOut,
    /// The process did not start, for example because the program does not exist.
    CouldNotStart,
}

/// The verifier adapter of this slice: exit code 0 is pass, any other code is fail, and everything else is unknown.
/// A later adapter file replaces this one function.
pub fn adapter(outcome: Outcome) -> GateResult {
    match outcome {
        Outcome::Exited(0) => GateResult::Pass,
        Outcome::Exited(_) => GateResult::Fail,
        Outcome::Signaled | Outcome::TimedOut | Outcome::CouldNotStart => GateResult::Unknown,
    }
}

/// How often the driver checks whether a running command has ended.
const POLL: Duration = Duration::from_millis(10);

/// Run `command` in `dir`, and kill it when it runs longer than `timeout`. The command gets no input, and its output
/// is dropped: this slice reads only the exit code.
pub fn run_command(command: &[String], dir: &Path, timeout: Duration) -> Outcome {
    let Some((program, args)) = command.split_first() else {
        return Outcome::CouldNotStart;
    };
    let child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Outcome::CouldNotStart;
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return match status.code() {
                    Some(code) => Outcome::Exited(code),
                    None => Outcome::Signaled,
                };
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Outcome::TimedOut;
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Outcome::Signaled;
            }
        }
    }
}

/// Run the gate's command in `dir` and map how it ended to a result.
pub fn run_gate(gate: &GateFile, dir: &Path, timeout: Duration) -> GateResult {
    adapter(run_command(&gate.command, dir, timeout))
}

/// The name of a result, as the record file and receipts write it.
pub fn result_name(r: &GateResult) -> &'static str {
    match r {
        GateResult::Pass => "pass",
        GateResult::Fail => "fail",
        GateResult::Unknown => "unknown",
    }
}

fn result_from_name(s: &str) -> Option<GateResult> {
    match s {
        "pass" => Some(GateResult::Pass),
        "fail" => Some(GateResult::Fail),
        "unknown" => Some(GateResult::Unknown),
        _ => None,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of a file's bytes, or `None` when it cannot be read.
pub fn file_sha256(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| hex(&Sha256::digest(&b)))
}

/// Feed one length-prefixed field to the hash, so that two different directories never give the same byte stream.
fn field(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_le_bytes());
    h.update(bytes);
}

/// Collect every entry under `dir`, with its path relative to `root`.
fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        out.push(path.strip_prefix(root).expect("the walk stays under its root").to_path_buf());
        if fs::symlink_metadata(&path)?.is_dir() {
            walk(root, &path, out)?;
        }
    }
    Ok(())
}

/// The SHA-256 of a directory's content: every entry, sorted by relative path, with its kind, its path, and its bytes
/// (a file) or its target (a link; links are not followed). `None` when the directory does not exist or an entry
/// cannot be read.
pub fn dir_sha256(dir: &Path) -> Option<String> {
    if !fs::symlink_metadata(dir).ok()?.is_dir() {
        return None;
    }
    let mut entries = Vec::new();
    walk(dir, dir, &mut entries).ok()?;
    entries.sort();
    let mut h = Sha256::new();
    for rel in &entries {
        let path = dir.join(rel);
        let meta = fs::symlink_metadata(&path).ok()?;
        let name = rel.to_string_lossy();
        if meta.file_type().is_symlink() {
            field(&mut h, b"link");
            field(&mut h, name.as_bytes());
            field(&mut h, fs::read_link(&path).ok()?.to_string_lossy().as_bytes());
        } else if meta.is_dir() {
            field(&mut h, b"dir");
            field(&mut h, name.as_bytes());
        } else {
            field(&mut h, b"file");
            field(&mut h, name.as_bytes());
            field(&mut h, &fs::read(&path).ok()?);
        }
    }
    Some(hex(&h.finalize()))
}

/// The record file: the last control run of each gate, tied to the hashes of what it ran on.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub gates: BTreeMap<String, GateRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateRecord {
    pub gate_file_sha256: String,
    pub command: Vec<String>,
    pub controls: Vec<ControlRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlRecord {
    pub name: String,
    pub dir_sha256: String,
    pub result: String,
}

impl Record {
    /// Read the record file. A missing or unreadable record is an empty one, so every control reruns.
    pub fn load(path: &Path) -> Record {
        fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).expect("the record serializes");
        fs::write(path, text + "\n")
    }
}

/// The directory of one negative control.
pub fn control_dir(controls_root: &Path, gate: &str, control: &str) -> PathBuf {
    controls_root.join(gate).join(control)
}

/// The control results of one gate, in the order of its `negative_controls`.
pub struct ControlRun {
    pub results: Vec<GateResult>,
    /// Whether the controls ran in this call. `false` means the results come from the record, for the same hashes.
    pub reran: bool,
}

/// The current hashes of a gate, or `None` when one of them cannot be computed (then nothing is reused or recorded).
fn current_hashes(gate: &GateFile, controls_root: &Path) -> Option<(String, Vec<String>)> {
    let gate_hash = file_sha256(&gate.path)?;
    let dirs = gate
        .negative_controls
        .iter()
        .map(|c| dir_sha256(&control_dir(controls_root, &gate.name, c)))
        .collect::<Option<Vec<String>>>()?;
    Some((gate_hash, dirs))
}

/// Recorded results that match the current hashes exactly, or `None`.
fn reusable(gate: &GateFile, record: &GateRecord, gate_hash: &str, dirs: &[String]) -> Option<Vec<GateResult>> {
    if record.gate_file_sha256 != gate_hash || record.command != gate.command {
        return None;
    }
    if record.controls.len() != gate.negative_controls.len() {
        return None;
    }
    let mut results = Vec::new();
    for ((rec, name), dir) in record.controls.iter().zip(&gate.negative_controls).zip(dirs) {
        if &rec.name != name || &rec.dir_sha256 != dir {
            return None;
        }
        results.push(result_from_name(&rec.result)?);
    }
    Some(results)
}

/// The control results of `gate`: reused from `record` when every hash matches, else run now and written to
/// `record`. A control directory that does not exist gives `Unknown`, and the core then counts the gate as broken.
pub fn control_results(gate: &GateFile, controls_root: &Path, record: &mut Record, timeout: Duration) -> ControlRun {
    let hashes = current_hashes(gate, controls_root);
    if let (Some((gate_hash, dirs)), Some(rec)) = (&hashes, record.gates.get(&gate.name)) {
        if let Some(results) = reusable(gate, rec, gate_hash, dirs) {
            return ControlRun { results, reran: false };
        }
    }
    let results: Vec<GateResult> = gate
        .negative_controls
        .iter()
        .map(|c| {
            let dir = control_dir(controls_root, &gate.name, c);
            if dir.is_dir() { run_gate(gate, &dir, timeout) } else { GateResult::Unknown }
        })
        .collect();
    match hashes {
        Some((gate_file_sha256, dirs)) => {
            let controls = gate
                .negative_controls
                .iter()
                .zip(dirs)
                .zip(&results)
                .map(|((name, dir_sha256), r)| ControlRecord {
                    name: name.clone(),
                    dir_sha256,
                    result: result_name(r).to_string(),
                })
                .collect();
            record.gates.insert(
                gate.name.clone(),
                GateRecord { gate_file_sha256, command: gate.command.clone(), controls },
            );
        }
        None => {
            record.gates.remove(&gate.name);
        }
    }
    ControlRun { results, reran: true }
}

/// Where the runner finds its inputs.
pub struct Places<'a> {
    /// The directory the gates run in: the candidate, for example the operation's worktree.
    pub candidate: &'a Path,
    /// `<controls_root>/<gate name>/<control name>/` is the directory of each negative control.
    pub controls_root: &'a Path,
    /// The record file of the last control runs.
    pub record: &'a Path,
    /// The longest time one command may run.
    pub timeout: Duration,
}

/// What one kind's gates gave: the core's verdict and each gate's run, in the order of the plan.
pub struct KindRun {
    pub verdict: Verdict,
    pub plan: Vec<ExecGate>,
    pub runs: Vec<ExecGateRun>,
    /// The names of the gates whose controls ran in this call; the others reused recorded results.
    pub controls_rerun: Vec<String>,
}

#[derive(Debug)]
pub enum RunError {
    /// The core gives no plan for the kind.
    NoPlan(String),
    /// The record file cannot be written.
    Record(io::Error),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::NoPlan(kind) => write!(f, "the core gives no plan for the kind '{kind}'"),
            RunError::Record(e) => write!(f, "cannot write the record of the control runs: {e}"),
        }
    }
}

/// Run the gates of `kind`: get the plan from the core, run each gate of it in that order (its controls first when
/// they are not fresh, then its command on the candidate), and ask the core for the verdict. Every gate of the plan
/// runs, so each one gets a receipt.
pub fn run_kind(gates: &[GateFile], kind: &str, places: &Places) -> Result<KindRun, RunError> {
    let exec: Vec<ExecGate> = gates.iter().map(exec_gate).collect();
    let planned = plan(&exec, &kind.as_bytes().to_vec()).ok_or_else(|| RunError::NoPlan(kind.to_string()))?;
    let mut record = Record::load(places.record);
    let mut runs = Vec::new();
    let mut controls_rerun = Vec::new();
    for step in &planned {
        // The core's plan holds only gates of the input, and a plan exists only when names are unique, so the name
        // finds exactly one gate file.
        let file = gates
            .iter()
            .find(|g| g.name.as_bytes() == step.name.as_slice())
            .expect("a gate of the plan comes from the gate files");
        let controls = control_results(file, places.controls_root, &mut record, places.timeout);
        if controls.reran {
            controls_rerun.push(file.name.clone());
        }
        let result = run_gate(file, places.candidate, places.timeout);
        runs.push(ExecGateRun { name: step.name.clone(), result, control_results: controls.results });
    }
    record.save(places.record).map_err(RunError::Record)?;
    let v = verdict(&planned, &runs);
    Ok(KindRun { verdict: v, plan: planned, runs, controls_rerun })
}
