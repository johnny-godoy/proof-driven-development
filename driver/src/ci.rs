//! `pdd ci --base REV`: run the gates of the project on a change, and leave out what the change cannot affect (proposal 0021,
//! section 3).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The gates run through `run_kind`, as in `pdd run`, so the core gives
//! their order and the verdict (PROVEN ON CODE).
//!
//! The gates, their examples of bad work and their lists of harmless paths come from the base, so a change cannot loosen its own
//! checks. The lists name what is harmless: a file on no list runs the gate.
//!
//! Two checks are part of this program and no gate: the size of each commit, and that no postponed problem of these files is late.
//!
//! A gate whose kinds are all steps of a unit runs once for each unit that the change can affect, as in the last check of that
//! unit. Every other gate runs once. A change can affect a unit when a file or a line of the unit changed, when it uses such a
//! unit, or when a file changed that belongs to no unit and is not harmless.

use crate::answer::OwnerRules;
use crate::commit_size;
use crate::config::{lists, load, read_unit, Config, GateFile, Unit};
use crate::gates::{checkout, clone_at, result_name, run_kind, Places, TempDir};
use crate::git::{git_bytes, git_line};
use crate::operation::{STEP_BASE, WHOLE_BRANCH};
use crate::postponed::{nothing_is_late, Tasks};
use crate::protected_files::changed_between;
use crate::unit_branch::{directories, has_code};
use crate::unit_state::KINDS;
use crate::worker::UNIT;
use pdd_core::gate_plan::spec::{GateResult, Verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::Duration;

/// One line of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub gate: String,
    pub unit: Option<String>,
    /// "pass", "fail", "unknown", "broken" or "left out".
    pub result: String,
    pub why: String,
    /// The end of what the gate printed, when it did not pass.
    pub output: String,
}

#[derive(Debug)]
pub struct Checked {
    pub rows: Vec<Row>,
    /// What the reader must know besides the table.
    pub notes: Vec<String>,
    pub passed: bool,
}

/// The unit files of one version of the project.
type Units = BTreeMap<String, Unit>;

/// The two versions of the project: the base and the change, each in a directory of its own.
struct Versions<'a> {
    old: &'a Path,
    new: &'a Path,
    old_units: Units,
    new_units: Units,
}

/// What the change touches.
struct Touched {
    /// The units that the change can affect through a unit.
    units: BTreeSet<String>,
    /// The changed files that belong to no unit.
    others: Vec<String>,
}

/// Check the commit HEAD of `repo` against the base `rev`.
pub fn check_change(repo: &Path, rev: &str) -> Result<Checked, String> {
    let commit = |rev: &str| {
        git_line(repo, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{rev}^{{commit}}")])
    };
    let base = commit(rev).map_err(|_| format!("git knows no commit {rev}. In CI, fetch the whole history"))?;
    let head = commit("HEAD")?;
    let fork = git_line(repo, &["merge-base", &base, &head])
        .map_err(|_| format!("the change and {rev} have no commit in common. In CI, fetch the whole history"))?;
    // A renamed file counts with its old and its new name.
    let listed = git_bytes(repo, &["diff", "--name-only", "--no-renames", "-z", &fork, &head])?;
    let paths: Vec<String> =
        listed.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect();

    let approved = checkout(repo, &base)?;
    let mut notes = Vec::new();
    if !git_bytes(repo, &["status", "--porcelain"])?.is_empty() {
        notes.push("This checks the last commit. Your changes that are in no commit are not in it.".to_string());
    }
    if !approved.path().join("pdd.toml").exists() {
        notes.push(format!("{rev} has no pdd.toml, so nothing was checked. The gates count from the next change on."));
        return Ok(Checked { rows: vec![], notes, passed: true });
    }
    let config = load(approved.path()).map_err(|p| format!("the configuration in {rev} has a problem: {p:?}"))?;
    if config.gates.is_empty() {
        return Err(format!("{rev} has no gate in .pdd/gates/, so nothing can check this change"));
    }
    let candidate = clone_at(repo, &head)?;
    let mut rows = Vec::new();
    if let Err(problems) = load(candidate.path()) {
        let output = problems.iter().map(|p| p.reason.clone()).collect::<Vec<_>>().join("\n");
        rows.push(row("configuration", None, "fail", "pdd cannot read the files of this change", output));
    }
    if paths.iter().any(|p| p == "pdd.toml" || p.starts_with(".pdd/")) {
        notes.push(format!("This change touches the files of pdd. The gates here are the ones of {rev}; the new ones count after the merge."));
    }
    let protected = changed_between(repo, &config, &fork, &head)?;
    if !protected.is_empty() {
        notes.push(format!(
            "Read these files with care, because they decide what counts as checked: {}",
            protected.join(", ")
        ));
    }
    let old_units = units_in(approved.path()).map_err(|bad| format!("a unit file in {rev} has a problem: {bad:?}"))?;
    let new_units = units_in(candidate.path()).unwrap_or_else(|bad| {
        rows.extend(bad.into_iter().map(|(file, why)| row(&file, None, "fail", "pdd cannot read this unit file", why)));
        Units::new()
    });
    if let Some(commits) = config.project.commits.as_ref().filter(|_| !paths.is_empty()) {
        let sizes = commit_size::check(repo, &fork, &head, commits.most_lines)?;
        let result = if sizes.too_large.is_empty() { "pass" } else { "fail" };
        let why = format!("the limit for a commit is {} lines", commits.most_lines);
        rows.push(row("commit size", None, result, why, sizes.too_large.join("\n")));
        notes.extend(sizes.with_a_reason);
    }
    let owner = OwnerRules::read(&config.project);
    if let Some(late) = nothing_is_late(&Tasks::read(approved.path()), &Tasks::read(candidate.path()), &paths, &owner) {
        rows.push(row("nothing is late", None, late.result, late.why, late.problems.join("\n")));
        notes.extend(late.notes);
    }
    let versions = Versions { old: approved.path(), new: candidate.path(), old_units, new_units };
    let touched = touched(&versions, &paths);

    let record = TempDir::new("controls").map_err(|e| e.to_string())?;
    let run = Run {
        config: &config,
        repo,
        base: &base,
        fork: &fork,
        candidate: candidate.path(),
        record: &record,
        all: paths.is_empty(),
    };
    run.whole_project(&paths, &mut rows)?;
    run.units(&versions, &touched, &mut rows)?;
    let passed = rows.iter().all(|r| r.result == "pass" || r.result == LEFT_OUT);
    Ok(Checked { rows, notes, passed })
}

const LEFT_OUT: &str = "left out";

fn row(gate: &str, unit: Option<&str>, result: &str, why: impl Into<String>, output: impl Into<String>) -> Row {
    Row {
        gate: gate.into(),
        unit: unit.map(str::to_string),
        result: result.into(),
        why: why.into(),
        output: output.into(),
    }
}

/// Whether the gate is about one unit at a time.
fn is_for_units(gate: &GateFile) -> bool {
    gate.kinds.iter().all(|k| KINDS.contains(&k.as_str()))
}

/// The first file that is not on the gate's list of harmless paths. A name that ends in `/` is a directory.
fn first_that_counts<'a>(gate: &GateFile, paths: &'a [String]) -> Option<&'a String> {
    paths.iter().find(|p| !lists(&gate.harmless, p))
}

struct Run<'a> {
    config: &'a Config,
    repo: &'a Path,
    base: &'a str,
    /// The commit where the change left the base.
    fork: &'a str,
    candidate: &'a Path,
    /// The results of the examples of bad work, so that they run once and not once for each unit.
    record: &'a TempDir,
    /// The change has no file at all. That is odd, so everything runs.
    all: bool,
}

impl Run<'_> {
    /// Run these gates together, and add one row for each.
    fn gates(&self, gates: &[(&GateFile, String)], unit: Option<&str>, rows: &mut Vec<Row>) -> Result<(), String> {
        const TOGETHER: &str = "ci";
        if gates.is_empty() {
            return Ok(());
        }
        // One kind for all of them, so the core plans them and judges them together.
        let files: Vec<GateFile> =
            gates.iter().map(|(g, _)| GateFile { kinds: vec![TOGETHER.into()], ..(*g).clone() }).collect();
        let env: Vec<(&str, &str)> = match unit {
            Some(unit) => vec![(UNIT, unit), (STEP_BASE, self.base)],
            None => vec![(STEP_BASE, self.fork)],
        };
        let places = Places {
            candidate: self.candidate,
            repo: self.repo,
            commit: self.base,
            record: &self.record.path().join("controls.json"),
            timeout: Duration::from_secs(self.config.project.worker.timeout_seconds),
            mark: &format!("pdd-ci-{}", std::process::id()),
            env: &env,
        };
        let ran = run_kind(&files, TOGETHER, &places).map_err(|e| e.to_string())?;
        let first = rows.len();
        for (run, output) in ran.runs.iter().zip(&ran.outputs) {
            let (gate, why) = gates
                .iter()
                .find(|(g, _)| g.name.as_bytes() == run.name.as_slice())
                .ok_or("a gate of the run has no file")?;
            let accepted =
                gate.negative_controls.iter().zip(&run.control_results).find(|(_, r)| !matches!(r, GateResult::Fail));
            rows.push(match (accepted, result_name(&run.result)) {
                (Some((example, _)), _) => row(
                    &gate.name,
                    unit,
                    "broken",
                    format!("it does not refuse its own example of bad work `{example}`"),
                    output,
                ),
                (None, "pass") => row(&gate.name, unit, "pass", why, ""),
                (None, other) => row(&gate.name, unit, other, why, output),
            });
        }
        // The core has the last word. This cannot differ from the rows, and it must never pass in silence.
        if matches!(ran.verdict, Verdict::Fail) && rows[first..].iter().all(|r| r.result == "pass") {
            rows.push(row("verdict", unit, "fail", "the gates together do not pass", ""));
        }
        Ok(())
    }

    /// The gates that look at the whole project.
    fn whole_project(&self, paths: &[String], rows: &mut Vec<Row>) -> Result<(), String> {
        let mut chosen = Vec::new();
        let mut left_out = Vec::new();
        for gate in self.config.gates.iter().filter(|g| !is_for_units(g)) {
            match first_that_counts(gate, paths) {
                Some(path) => chosen.push((gate, format!("{path} changed"))),
                None if self.all => chosen.push((gate, "no file changed, so everything runs".into())),
                None => left_out.push(row(
                    &gate.name,
                    None,
                    LEFT_OUT,
                    "every changed file is on its list of harmless paths",
                    "",
                )),
            }
        }
        self.gates(&chosen, None, rows)?;
        rows.append(&mut left_out);
        Ok(())
    }

    /// The gates of the last check of each unit. The attack is no part of it, because it judges only new mutants.
    fn units(&self, versions: &Versions, touched: &Touched, rows: &mut Vec<Row>) -> Result<(), String> {
        let last_check = |g: &&GateFile| is_for_units(g) && g.kinds.iter().any(|k| WHOLE_BRANCH.contains(&k.as_str()));
        let gates: Vec<&GateFile> = self.config.gates.iter().filter(last_check).collect();
        let is_there = |root: &Path, unit: &Unit| root.join(&unit.directory).exists();
        for (id, unit) in &versions.old_units {
            if !versions.new_units.contains_key(id) && is_there(versions.new, unit) {
                let why = format!("the unit file is gone or cannot be read, and {} is still there", unit.directory);
                rows.push(row("unit file", Some(id), "fail", why, ""));
            }
        }
        for (id, unit) in &versions.new_units {
            let was_there = versions.old_units.get(id).is_some_and(|old| is_there(versions.old, old));
            if !was_there && !is_there(versions.new, unit) {
                rows.push(row("every gate", Some(id), LEFT_OUT, "nobody started this unit yet", ""));
                continue;
            }
            if gates.is_empty() {
                rows.push(row(
                    "every gate",
                    Some(id),
                    "fail",
                    "the project has no gate for a unit: the project template brings them",
                    "",
                ));
                continue;
            }
            // Its statements come to the base branch before its code. Once there was code, it cannot be left out again.
            let old_code = versions.old_units.get(id).is_some_and(|old| has_code(versions.old, old));
            let no_code = !old_code && !has_code(versions.new, unit);
            let (mut chosen, mut left_out) = (Vec::new(), Vec::new());
            for gate in &gates {
                if no_code && gate.kinds.iter().all(|k| k == "unit-code") {
                    left_out.push(row(&gate.name, Some(id), LEFT_OUT, "nobody wrote the code of this unit yet", ""));
                } else if touched.units.contains(id) {
                    chosen.push((*gate, "the unit changed, or one that it uses".to_string()));
                } else if let Some(path) = first_that_counts(gate, &touched.others) {
                    chosen.push((*gate, format!("{path} changed")));
                } else if self.all {
                    chosen.push((*gate, "no file changed, so everything runs".into()));
                } else {
                    left_out.push(row(&gate.name, Some(id), LEFT_OUT, "this change cannot affect the unit", ""));
                }
            }
            self.gates(&chosen, Some(id), rows)?;
            rows.append(&mut left_out);
        }
        Ok(())
    }
}

/// The unit files in a directory, or each one that pdd cannot read, with the reason.
fn units_in(root: &Path) -> Result<Units, Vec<(String, String)>> {
    let mut units = Units::new();
    let mut bad = Vec::new();
    let entries = fs::read_dir(root.join("plan/units")).into_iter().flatten().flatten().map(|e| e.path());
    for path in entries.filter(|p| p.extension().is_some_and(|x| x == "toml")) {
        let name = format!("plan/units/{}", path.file_name().unwrap_or_default().to_string_lossy());
        let read = fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| {
            read_unit(&path, &text).map_err(|p| p.into_iter().map(|p| p.reason).collect::<Vec<_>>().join("\n"))
        });
        match read {
            Ok(unit) => drop(units.insert(unit.id.clone(), unit)),
            Err(why) => bad.push((name, why)),
        }
    }
    if bad.is_empty() {
        Ok(units)
    } else {
        Err(bad)
    }
}

/// The name that a unit has in the code and in the directories of its statements and mutants.
fn name_of(unit: &Unit) -> &str {
    unit.directory.rsplit('/').next().unwrap_or(&unit.directory)
}

/// The two files beside the directory of a unit in which each unit has lines of its own.
fn shared_files(unit: &Unit) -> [String; 2] {
    let parent = unit.directory.rsplit_once('/').map_or(String::new(), |(p, _)| format!("{p}/"));
    [format!("{parent}lib.rs"), format!("{parent}statements.rs")]
}

fn touched(v: &Versions, paths: &[String]) -> Touched {
    let every: Vec<(&String, &Unit)> = v.old_units.iter().chain(&v.new_units).collect();
    let owns = |unit: &Unit, path: &str| {
        directories(unit).iter().any(|d| path.starts_with(d.as_str()))
            || path == format!("plan/units/{}.toml", unit.id)
            || (path.starts_with("requirements/") && unit.requirements.iter().any(|r| r == path))
    };
    let mut units = BTreeSet::new();
    let mut others = Vec::new();
    for path in paths {
        let owners: Vec<&String> = every.iter().filter(|(_, u)| owns(u, path)).map(|(id, _)| *id).collect();
        if !owners.is_empty() {
            units.extend(owners.into_iter().cloned());
        } else if every.iter().any(|(_, u)| shared_files(u).contains(path)) {
            match units_of_changed_lines(v, &every, path) {
                Some(changed) => units.extend(changed),
                None => others.push(path.clone()),
            }
        } else {
            others.push(path.clone());
        }
    }
    // A unit that uses a changed unit is changed too, and so on.
    loop {
        let more: Vec<String> = every
            .iter()
            .filter(|(id, u)| {
                !units.contains(*id) && every.iter().any(|(other, o)| units.contains(*other) && uses(v, u, o))
            })
            .map(|(id, _)| (*id).clone())
            .collect();
        if more.is_empty() {
            return Touched { units, others };
        }
        units.extend(more);
    }
}

/// The units whose lines differ in a shared file, or `None` when another line differs.
fn units_of_changed_lines(v: &Versions, every: &[(&String, &Unit)], path: &str) -> Option<BTreeSet<String>> {
    let read = |root: &Path| fs::read_to_string(root.join(path)).unwrap_or_default();
    let (old, new) = (read(v.old), read(v.new));
    let ((old_own, old_rest), (new_own, new_rest)) = (own_lines(&old), own_lines(&new));
    if old_rest != new_rest {
        return None;
    }
    let names: BTreeSet<&String> =
        old_own.keys().chain(new_own.keys()).filter(|n| old_own.get(*n) != new_own.get(*n)).collect();
    // Each of them must be a unit that pdd knows, or nothing would judge the line.
    names.iter().map(|n| every.iter().find(|(_, u)| name_of(u) == n.as_str()).map(|(id, _)| (*id).clone())).collect()
}

/// The lines of a `lib.rs` or a `statements.rs` that belong to one unit, by its name, and all other lines.
fn own_lines(text: &str) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut own: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rest = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let statement = lines[k]
            .strip_prefix("#[path = \"../../statements/")
            .and_then(|l| l.strip_suffix(".rs\"]"))
            .and_then(|l| l.split_once('/'));
        let module = lines[k].trim().strip_prefix("pub mod ").and_then(|l| l.strip_suffix(';'));
        match (statement, module) {
            (Some((unit, file)), _)
                if lines.get(k + 1) == Some(&format!("pub mod {file};").as_str())
                    && lines.get(k + 2) == Some(&format!("pub use {file}::*;").as_str()) =>
            {
                own.entry(unit.into()).or_default().push(file.into());
                k += 3;
            }
            (_, Some(name)) if name != "statements" => {
                own.entry(name.into()).or_default().push(lines[k].trim().into());
                k += 1;
            }
            _ => {
                rest.push(lines[k].to_string());
                k += 1;
            }
        }
    }
    (own, rest)
}

/// With these, a file can use a unit and not name it.
const HIDES_A_NAME: [&str; 4] = ["macro_rules", "include", "include_str", "include_bytes"];

/// Whether one unit can use another one: it names the other unit or one of its statements, in the base or in the change, or it
/// may read its files. A name in a comment counts too, because one run too many does no harm.
fn uses(v: &Versions, unit: &Unit, other: &Unit) -> bool {
    let theirs = directories(other);
    let reads = unit
        .requirements
        .iter()
        .chain(&unit.inputs)
        .any(|r| theirs.iter().any(|d| r.starts_with(d.as_str()) || d.starts_with(&format!("{r}/"))));
    let mut names = vec![name_of(other).to_string()];
    for root in [v.old, v.new] {
        for file in fs::read_dir(root.join(&theirs[1])).into_iter().flatten().flatten() {
            names.extend(file.path().file_stem().map(|s| s.to_string_lossy().into_owned()));
        }
    }
    let named = |text: &str| {
        let words = || text.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        words().any(|w| {
            HIDES_A_NAME.contains(&w) || names.iter().any(|n| w == n || w.strip_prefix(n.as_str()) == Some("_holds"))
        })
    };
    // Such a line of a shared file gives an item of a unit another name.
    let renamed = |root: &Path| {
        let rest = |path| own_lines(&fs::read_to_string(root.join(path)).unwrap_or_default()).1;
        shared_files(other).iter().any(|path| rest(path).iter().any(|l| l.contains("use ") && !l.contains("vstd::")))
    };
    reads
        || renamed(v.old)
        || renamed(v.new)
        || [v.old, v.new].iter().any(|root| directories(unit).iter().any(|d| any_text(&root.join(d), &named)))
}

/// Whether a file below `dir` holds such a text. A link or a file that nobody can read counts as yes.
fn any_text(dir: &Path, holds: &dyn Fn(&str) -> bool) -> bool {
    fs::read_dir(dir).into_iter().flatten().any(|entry| {
        let Ok(entry) = entry else { return true };
        match entry.file_type() {
            Ok(t) if t.is_dir() => any_text(&entry.path(), holds),
            Ok(t) if t.is_file() => fs::read_to_string(entry.path()).map_or(true, |text| holds(&text)),
            _ => true,
        }
    })
}

/// The table in Markdown, which a person can also read in a terminal and which GitHub shows as the summary of a job.
pub fn as_markdown(checked: &Checked) -> String {
    let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
    let mut out = String::from("| Result | Gate | Unit | Why |\n| --- | --- | --- | --- |\n");
    for r in &checked.rows {
        let unit = r.unit.as_deref().unwrap_or("");
        out += &format!("| {} | {} | {} | {} |\n", r.result, cell(&r.gate), cell(unit), cell(&r.why));
    }
    for r in checked.rows.iter().filter(|r| !r.output.is_empty()) {
        let unit = r.unit.as_ref().map(|u| format!(", unit {u}")).unwrap_or_default();
        out += &format!("\n{}{unit}: {}\n\n````text\n{}\n````\n", r.gate, r.result, r.output);
    }
    for note in &checked.notes {
        out += &format!("\n{note}\n");
    }
    out + if checked.passed { "\nThis change passes.\n" } else { "\nThis change does not pass.\n" }
}
