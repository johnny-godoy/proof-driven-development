//! The gate runner: run the gates of one kind in the order of the plan, run their negative controls when they are not
//! fresh, and hand the results to the verified core for the verdict (proposal 0009, step 3; decision 0007).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It decides nothing that the core decides. The plan, a
//! broken gate and the verdict come from `pdd_core::gate_plan::plan`. The driver only runs processes, hashes files and
//! maps exit codes to results.
//!
//! The approved copy (proposal 0010, part 2). A gate runs in the candidate, so a relative path to a script would name
//! the candidate's copy, which the checked agent can change. A gate command names a repository script through `{base}`
//! instead: a clean checkout of the base commit, outside the repository, made again for each gate. The controls of every
//! gate run before any gate runs on the candidate, so no code of the candidate runs before them.
//!
//! Freshness. The record file holds, for each gate, the SHA-256 of its gate file, its command, and for each of its
//! controls the SHA-256 of the control directory and the result of the last control run. The driver reuses the
//! recorded control results of a gate only when all of these match the gate as it is now: the same gate file hash,
//! the same command, the same base commit when the command uses `{base}`, the same control names in the same order,
//! and the same directory hash for every control. Any
//! other case reruns every control of that gate first: no record, a record that cannot be read, a changed gate file,
//! a changed control, or a control directory that is missing. So a result is reused only for the exact content it was
//! computed on, and a stale result is never handed over. We reuse because a control run can cost as much as a full
//! verifier run, and an unchanged gate on an unchanged control gives the same result.
//!
//! Limit: the hashes cover the gate file, the base commit and the control directories, not the tools that the command calls. A new
//! verifier version with the same gate file reuses the old control results. A later unit can add the tool versions to
//! the hashed input.

use crate::config::GateFile;
use crate::git::{git, git_bytes};
use crate::start::exec_gate;
use crate::worker::{kill_session, marked};
use pdd_core::gate_plan::plan::{plan, verdict, ExecGate, ExecGateRun};
use pdd_core::gate_plan::spec::{GateResult, Verdict};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// The verifier adapter of this slice: exit code 0 is pass, 1 is fail, and everything else is unknown. A gate that
/// crashes, for example because its script is missing (exit code 2 or 127), gives no result, so a crash on a negative
/// control never counts as a rejection (proposal 0010, part 2). A later adapter file replaces this one function.
pub fn adapter(outcome: Outcome) -> GateResult {
    match outcome {
        Outcome::Exited(0) => GateResult::Pass,
        Outcome::Exited(1) => GateResult::Fail,
        Outcome::Exited(_) | Outcome::Signaled | Outcome::TimedOut | Outcome::CouldNotStart => GateResult::Unknown,
    }
}

/// How often the driver checks whether a running command has ended.
const POLL: Duration = Duration::from_millis(10);

/// How many bytes of a command's output the driver keeps. Of a gate that is the end, where tools print the summary.
const OUTPUT_TAIL: u64 = 4000;

/// How one command ended, and the part that the driver keeps of what it printed.
#[derive(Debug, Clone)]
pub struct Ran {
    pub outcome: Outcome,
    pub output: String,
}

fn could_not_start(why: impl std::fmt::Display) -> Ran {
    Ran { outcome: Outcome::CouldNotStart, output: format!("the command did not start: {why}") }
}

/// The first `OUTPUT_TAIL` bytes of `file` as text.
fn head(file: &mut fs::File) -> String {
    let mut bytes = Vec::new();
    let _ = file.take(OUTPUT_TAIL).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The last `OUTPUT_TAIL` bytes of `file` as text.
fn tail(file: &mut fs::File) -> String {
    let mut bytes = Vec::new();
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = file.seek(SeekFrom::Start(len.saturating_sub(OUTPUT_TAIL)));
    let _ = file.take(OUTPUT_TAIL).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// Which part of what a command prints the driver keeps.
#[derive(Clone, Copy)]
enum Keep {
    /// The end of both streams together, in the order in which the command printed.
    EndOfBoth,
    /// The start of stdout, or of stderr when stdout is empty.
    StartOfOne,
}

/// Run `command` in `dir`, and kill it when it runs longer than `timeout`. The command gets no input. Its output goes
/// to a temporary file, not a pipe, so a process that it leaves behind cannot make the driver wait. The command runs in
/// its own process group, and the driver kills the group on every end, so nothing of one gate runs during the next.
/// `mark` names the process group, so a later run of the driver can find it (`worker.rs`). `TMPDIR` is a directory that the
/// driver removes afterwards, because a command that the driver kills cannot clean up.
pub fn run_command(command: &[String], dir: &Path, env: &[(&str, &str)], timeout: Duration, mark: &str) -> Ran {
    run_keeping(Keep::EndOfBoth, command, dir, env, timeout, mark)
}

/// `run_command`, with the part of the output to keep.
fn run_keeping(keep: Keep, command: &[String], dir: &Path, env: &[(&str, &str)], timeout: Duration, mark: &str) -> Ran {
    let Some(program) = command.first() else {
        return could_not_start("it is empty");
    };
    let temp = match TempDir::new("output") {
        Ok(t) => t,
        Err(e) => return could_not_start(e),
    };
    let path = temp.path().join("output");
    let tmp = temp.path().join("tmp");
    if let Err(e) = fs::create_dir(&tmp) {
        return could_not_start(e);
    }
    let errors = temp.path().join("errors");
    let open = || -> io::Result<_> {
        let (out, err) = (fs::File::create(&path)?, fs::File::create(&errors)?);
        let err = if matches!(keep, Keep::EndOfBoth) { out.try_clone()? } else { err };
        Ok((out, err, fs::File::open(&path)?, fs::File::open(&errors)?))
    };
    let (out, err, mut read, mut read_errors) = match open() {
        Ok(files) => files,
        Err(e) => return could_not_start(e),
    };
    let mut cmd = marked(mark, command);
    cmd.env("TMPDIR", &tmp).envs(env.iter().copied()).current_dir(dir).stdout(out).stderr(err);
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => return could_not_start(format!("{program}: {e}")),
    };
    let deadline = Instant::now() + timeout;
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().map_or(Outcome::Signaled, Outcome::Exited),
            Ok(None) if Instant::now() >= deadline => break Outcome::TimedOut,
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => break Outcome::Signaled,
        }
    };
    kill_session(&mut child);
    let output = match keep {
        Keep::EndOfBoth => tail(&mut read),
        Keep::StartOfOne => {
            let out = head(&mut read);
            if out.trim().is_empty() {
                head(&mut read_errors)
            } else {
                out
            }
        }
    };
    Ran { outcome, output }
}

/// The part of a gate command that stands for the clean checkout of the base commit.
pub const BASE: &str = "{base}";

/// Whether the gate's command uses the clean checkout.
fn uses_base(gate: &GateFile) -> bool {
    gate.command.iter().any(|a| a.contains(BASE))
}

/// The environment variable that gives a gate the base commit, for a gate that compares the candidate with it.
pub const BASE_COMMIT: &str = "PDD_BASE_COMMIT";

/// Run the gate's command in `dir`, with `{base}` replaced by the checkout of the base commit, and map how it ended to
/// a result. `base` is the commit and its checkout. A command that uses `{base}` when there is none gives unknown.
pub fn run_gate(
    gate: &GateFile,
    dir: &Path,
    base: Option<(&str, &Path)>,
    env: &[(&str, &str)],
    timeout: Duration,
    mark: &str,
) -> (GateResult, String) {
    let ran = match base {
        None if uses_base(gate) => could_not_start("no checkout of the base commit"),
        None => run_command(&gate.command, dir, env, timeout, mark),
        Some((commit, b)) => {
            let command: Vec<String> = gate.command.iter().map(|a| a.replace(BASE, &b.display().to_string())).collect();
            run_command(&command, dir, &[&[(BASE_COMMIT, commit)], env].concat(), timeout, mark)
        }
    };
    (adapter(ran.outcome), ran.output)
}

/// How long a program may take to say its version. A program that does not know `--version` can start its real work.
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

/// The first line that `program --version` prints in `dir`, for example "Python 3.11.9". A line on stderr counts only when stdout
/// is empty, because it can be a warning. A program that fails, prints nothing, does not start or runs longer than `timeout`
/// gives its name and "version unknown", and so does a first line without a digit, which is no version. `base` is the
/// checkout that stands for `{base}` in the program.
pub fn program_version(program: &str, dir: &Path, base: Option<&Path>, timeout: Duration, mark: &str) -> String {
    let path = match base {
        Some(b) => program.replace(BASE, &b.display().to_string()),
        None => program.to_string(),
    };
    let ran = run_keeping(Keep::StartOfOne, &[path, "--version".into()], dir, &[], timeout, mark);
    let line = ran.output.lines().map(str::trim).find(|l| !l.is_empty());
    match line {
        Some(line) if ran.outcome == Outcome::Exited(0) && line.contains(|c: char| c.is_ascii_digit()) => {
            line.to_string()
        }
        _ => format!("{program} version unknown"),
    }
}

/// The version line of each of these programs of gate commands, by the program as the command names it. Each program is asked
/// once. It runs in a clone of `commit`: some programs choose their version by the files of the project, and what a program
/// changes there does not reach the candidate, whose files the receipts hash. A program can run code of the candidate also when
/// it says its version, and that code could change the clone or the checkout of `base_commit`: each program gets new ones.
pub fn program_versions(
    programs: &[&str],
    repo: &Path,
    commit: &str,
    base_commit: &str,
    mark: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut versions = BTreeMap::new();
    for program in programs {
        if !versions.contains_key(*program) {
            let dir = clone_at(repo, commit)?;
            let base = if program.contains(BASE) { Some(checkout(repo, base_commit)?) } else { None };
            let line = program_version(program, dir.path(), base.as_ref().map(TempDir::path), VERSION_TIMEOUT, mark);
            versions.insert(program.to_string(), line);
        }
    }
    Ok(versions)
}

/// A directory outside the repository that is removed when the value is dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(what: &str) -> io::Result<TempDir> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("pdd-{what}-{}-{nanos}-{n}", std::process::id()));
        // `create_dir` fails when the path exists, so the driver never uses a directory that someone else made.
        fs::create_dir(&path)?;
        Ok(TempDir(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A clean checkout of `commit` of `repo`, in a new directory outside the repository. It has its own index and no
/// `.git`, and it runs no hook.
pub fn checkout(repo: &Path, commit: &str) -> Result<TempDir, String> {
    let index = TempDir::new("index").map_err(|e| e.to_string())?;
    let dir = TempDir::new("base").map_err(|e| e.to_string())?;
    let run = |args: &[&str]| -> Result<(), String> {
        let out = git(repo)
            .args(args)
            .env("GIT_INDEX_FILE", index.path().join("index"))
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    };
    run(&["read-tree", commit])?;
    run(&["checkout-index", "--all", &format!("--prefix={}/", dir.path().display())])?;
    Ok(dir)
}

/// A clone of `repo` at `commit`, in a new directory outside the repository. A gate may need git, and a clone has its own
/// index, refs and configuration, so nothing that a session hid in its worktree is in it: no ignored file, no change
/// that `git update-index --assume-unchanged` keeps out of the commit, and no replacement ref.
pub fn clone_at(repo: &Path, commit: &str) -> Result<TempDir, String> {
    let dir = TempDir::new("candidate").map_err(|e| e.to_string())?;
    let target = dir.path().display().to_string();
    git_bytes(repo, &["clone", "-q", "--shared", "--no-checkout", "--template=", ".", &target])?;
    git_bytes(dir.path(), &["checkout", "-q", "--detach", commit])?;
    Ok(dir)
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

/// The hash of one input of a gate: a file, or a directory with everything in it.
pub fn input_sha256(path: &Path) -> Option<String> {
    if path.is_dir() {
        dir_sha256(path)
    } else {
        file_sha256(path)
    }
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
    /// The base commit, when the command uses `{base}`: its scripts are part of the gate.
    pub base: Option<String>,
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
fn reusable(
    gate: &GateFile,
    commit: &Option<String>,
    record: &GateRecord,
    gate_hash: &str,
    dirs: &[String],
) -> Option<Vec<GateResult>> {
    if record.gate_file_sha256 != gate_hash || record.command != gate.command || &record.base != commit {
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
///
/// `base` is the base commit and its clean checkout.
pub fn control_results(
    gate: &GateFile,
    controls_root: &Path,
    base: Option<(&str, &Path)>,
    record: &mut Record,
    timeout: Duration,
    mark: &str,
) -> ControlRun {
    let commit = base.filter(|_| uses_base(gate)).map(|(commit, _)| commit.to_string());
    let hashes = current_hashes(gate, controls_root);
    if let (Some((gate_hash, dirs)), Some(rec)) = (&hashes, record.gates.get(&gate.name)) {
        if let Some(results) = reusable(gate, &commit, rec, gate_hash, dirs) {
            return ControlRun { results, reran: false };
        }
    }
    let results: Vec<GateResult> = gate
        .negative_controls
        .iter()
        .map(|c| {
            let dir = control_dir(controls_root, &gate.name, c);
            if dir.is_dir() {
                run_gate(gate, &dir, base, &[], timeout, mark).0
            } else {
                GateResult::Unknown
            }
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
                GateRecord { gate_file_sha256, command: gate.command.clone(), base: commit, controls },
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
    /// The directory the gates run in: the candidate, for example a clone of the commit that a session made.
    pub candidate: &'a Path,
    /// The repository and the base commit. The controls and `{base}` come from clean checkouts of this commit.
    pub repo: &'a Path,
    pub commit: &'a str,
    /// The record file of the last control runs.
    pub record: &'a Path,
    /// The longest time one command may run.
    pub timeout: Duration,
    /// The mark of every process group of this run.
    pub mark: &'a str,
    /// More environment variables for the gates on the candidate. A control runs without them.
    pub env: &'a [(&'a str, &'a str)],
}

/// What one kind's gates gave: the core's verdict and each gate's run, in the order of the plan.
pub struct KindRun {
    pub verdict: Verdict,
    pub plan: Vec<ExecGate>,
    pub runs: Vec<ExecGateRun>,
    /// The end of each gate's output on the candidate, in the same order.
    pub outputs: Vec<String>,
    /// The names of the gates whose controls ran in this call; the others reused recorded results.
    pub controls_rerun: Vec<String>,
}

#[derive(Debug)]
pub enum RunError {
    /// The core gives no plan for the kind.
    NoPlan(String),
    /// The record file cannot be written.
    Record(io::Error),
    /// The base commit cannot be checked out.
    Base(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::NoPlan(kind) => write!(f, "the core gives no plan for the kind '{kind}'"),
            RunError::Base(e) => write!(f, "cannot check out the base commit: {e}"),
            RunError::Record(e) => write!(f, "cannot write the record of the control runs: {e}"),
        }
    }
}

/// Run the gates of `kind`: get the plan from the core, run the controls of every gate that are not fresh, then each
/// gate's command on the candidate, in the order of the plan, and ask the core for the verdict. Every gate of the plan
/// runs, so each one gets a receipt.
pub fn run_kind(gates: &[GateFile], kind: &str, places: &Places) -> Result<KindRun, RunError> {
    let exec: Vec<ExecGate> = gates.iter().map(exec_gate).collect();
    let planned = plan(&exec, &kind.as_bytes().to_vec()).ok_or_else(|| RunError::NoPlan(kind.to_string()))?;
    // The core's plan holds only gates of the input, and a plan exists only when names are unique, so the name finds
    // exactly one gate file.
    let files: Vec<&GateFile> = planned
        .iter()
        .map(|step| {
            gates
                .iter()
                .find(|g| g.name.as_bytes() == step.name.as_slice())
                .expect("a gate of the plan comes from the gate files")
        })
        .collect();

    let mut record = Record::load(places.record);
    let mut controls_rerun = Vec::new();
    let mut controls = Vec::new();
    let approved = checkout(places.repo, places.commit).map_err(RunError::Base)?;
    let controls_root = approved.path().join(".pdd").join("controls");
    for file in &files {
        let base = Some((places.commit, approved.path()));
        let run = control_results(file, &controls_root, base, &mut record, places.timeout, places.mark);
        if run.reran {
            controls_rerun.push(file.name.clone());
        }
        controls.push(run.results);
    }
    record.save(places.record).map_err(RunError::Record)?;

    let mut runs = Vec::new();
    let mut outputs = Vec::new();
    for ((step, file), control_results) in planned.iter().zip(&files).zip(controls) {
        // A gate can run code of the candidate, and that code could change the checkout: each gate gets a new one.
        let base = checkout(places.repo, places.commit).map_err(RunError::Base)?;
        let checkout = Some((places.commit, base.path()));
        let (result, output) = run_gate(file, places.candidate, checkout, places.env, places.timeout, places.mark);
        runs.push(ExecGateRun { name: step.name.clone(), result, control_results });
        outputs.push(output);
    }
    // The gates ran code of the candidate, which could write the record: put back what the controls really gave.
    record.save(places.record).map_err(RunError::Record)?;
    let v = verdict(&planned, &runs);
    Ok(KindRun { verdict: v, plan: planned, runs, outputs, controls_rerun })
}
