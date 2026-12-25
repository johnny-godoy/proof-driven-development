//! The branch of one unit, and the folder that a session of the unit works in (proposal 0014, sections 1 and 5).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether a path is allowed
//! (`pdd_core::facts::decide::path_allowed`, PROVEN ON CODE). Nothing in `pdd run` calls this module yet.
//!
//! A session gets a new folder outside the repository, with no git history. The folder holds what the unit file names
//! (its requirements and inputs), the unit's own files that the position may read, and the files that every session
//! needs. A file that the position must not see is left out, also when an entry of `inputs` covers it.
//!
//! The folder is a barrier against accidents, not a wall: a session runs with the rights of the user and can read the
//! whole computer.
//!
//! The layout of a unit, whose directory is `core/src/<name>`:
//! - `core/src/<name>/`: `spec.rs`, `complete.rs` (proofs about the spec), `candidates.toml` (inputs for the mutants).
//!   Every other file there is code, and so is `mod.rs`, which the spec writer starts and the implementer adds to.
//! - `statements/<name>/` and `mutants/<name>/`.
//!
//! Every position sees `complete.rs`, because the crate does not build without it. It can hold copies of mutants, but
//! only of those that are proved equal to the spec, so they show no wrong behavior.

use crate::changes::entry_parts;
use crate::config::Unit;
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::review::gives_instructions;
use crate::waits::is_in;
use crate::worker::SESSION_FILES;
use pdd_core::facts::decide::{path_allowed, ExecAllowedOutput};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Who a session is, in the loop of a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    SpecWriter,
    StatementWriter,
    RedTeam,
    KillWriter,
    Implementer,
    Reviewer,
}

impl Position {
    pub const ALL: [Position; 6] = [
        Position::SpecWriter,
        Position::StatementWriter,
        Position::RedTeam,
        Position::KillWriter,
        Position::Implementer,
        Position::Reviewer,
    ];

    /// The name of its agent file.
    pub fn name(self) -> &'static str {
        match self {
            Position::SpecWriter => "spec-writer",
            Position::StatementWriter => "statement-writer",
            Position::RedTeam => "red-team",
            Position::KillWriter => "kill-writer",
            Position::Implementer => "implementer",
            Position::Reviewer => "reviewer",
        }
    }
}

/// What a file is for the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Spec,
    /// `complete.rs`
    Proofs,
    /// `candidates.toml`
    Candidates,
    /// `mod.rs`
    ModuleList,
    Code,
    Statement,
    Mutant,
    /// The `lib.rs` or `mod.rs` next to the directory, which declares the unit.
    Parent,
    /// Not a file of this unit.
    Other,
}

fn under<'a>(path: &'a str, directory: &str) -> Option<&'a str> {
    path.strip_prefix(directory)?.strip_prefix('/')
}

fn part_of(unit: &Unit, path: &str) -> Part {
    let (parent, name) = unit.directory.rsplit_once('/').unwrap_or(("", &unit.directory));
    if let Some(file) = under(path, &unit.directory) {
        return match file {
            "spec.rs" => Part::Spec,
            "complete.rs" => Part::Proofs,
            "candidates.toml" => Part::Candidates,
            "mod.rs" => Part::ModuleList,
            _ => Part::Code,
        };
    }
    if under(path, &format!("statements/{name}")).is_some() {
        return Part::Statement;
    }
    if under(path, &format!("mutants/{name}")).is_some() {
        return Part::Mutant;
    }
    let beside = if parent.is_empty() { Some(path) } else { under(path, parent) };
    if matches!(beside, Some("lib.rs" | "mod.rs")) { Part::Parent } else { Part::Other }
}

/// The table "The steps of a unit" of proposal 0014 and the table of roles in the method: what must stay hidden.
fn hidden(position: Position, part: Part) -> bool {
    use Position::*;
    match part {
        Part::Spec | Part::Proofs | Part::ModuleList | Part::Parent | Part::Other => false,
        Part::Code => !matches!(position, Implementer | Reviewer),
        Part::Mutant | Part::Candidates => !matches!(position, RedTeam | KillWriter),
        // The spec comes from the source alone, so its writer does not fit it to the statements.
        Part::Statement => position == SpecWriter,
    }
}

fn may_write(position: Position, part: Part) -> bool {
    use Position::*;
    match position {
        SpecWriter => matches!(part, Part::Spec | Part::Proofs | Part::ModuleList | Part::Parent),
        StatementWriter => part == Part::Statement,
        RedTeam => part == Part::Mutant,
        KillWriter => matches!(part, Part::Statement | Part::Proofs | Part::Candidates),
        Implementer => matches!(part, Part::Code | Part::ModuleList),
        Reviewer => false,
    }
}

/// The entries of the unit file, as the core reads them. Each entry stands for the file, or for the directory with
/// everything in it.
fn named(unit: &Unit) -> Result<Vec<ExecAllowedOutput>, String> {
    let entries = unit.requirements.iter().chain(&unit.inputs);
    entries.map(|e| entry_parts(e).map(ExecAllowedOutput::Directory)).collect()
}

fn covers(entries: &Vec<ExecAllowedOutput>, path: &str) -> bool {
    let is_file = entries.iter().any(|e| matches!(e, ExecAllowedOutput::Directory(p) if p.join(&b'/') == path.as_bytes()));
    is_file || path_allowed(&path.split('/').map(|p| p.as_bytes().to_vec()).collect(), entries)
}

/// Whether a session in `position` finds this file in its folder.
fn sees(unit: &Unit, entries: &Vec<ExecAllowedOutput>, position: Position, path: &str) -> bool {
    let part = part_of(unit, path);
    let needed = part != Part::Other
        || path == format!("plan/units/{}.toml", unit.id)
        || path == ".gitignore"
        || path.ends_with("/.gitignore")
        || gives_instructions(path);
    !hidden(position, part) && (needed || covers(entries, path))
}

/// Whether a session in `position` may change this file.
pub fn may_change(unit: &Unit, position: Position, path: &str) -> bool {
    may_write(position, part_of(unit, path))
}

/// A private index of the repository, whose working tree is `dir`.
struct Index<'a> {
    repo: &'a Path,
    git_dir: PathBuf,
    dir: &'a Path,
    file: TempDir,
}

impl Index<'_> {
    fn new<'a>(repo: &'a Path, dir: &'a Path) -> Result<Index<'a>, String> {
        let git_dir = repo.join(git_line(repo, &["rev-parse", "--git-common-dir"])?);
        let git_dir = std::fs::canonicalize(&git_dir).map_err(|e| format!("{}: {e}", git_dir.display()))?;
        Ok(Index { repo, git_dir, dir, file: TempDir::new("index").map_err(|e| e.to_string())? })
    }

    fn run(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        let mut child = git(self.dir)
            .args(args)
            .env("GIT_DIR", &self.git_dir)
            .env("GIT_WORK_TREE", self.dir)
            .env("GIT_INDEX_FILE", self.file.path().join("index"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("git {args:?}: {e}"))?;
        let sent = child.stdin.take().expect("stdin is piped").write_all(input);
        let out = child.wait_with_output().map_err(|e| format!("git {args:?}: {e}"))?;
        if !out.status.success() {
            return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        sent.map_err(|e| format!("git {args:?}: {e}"))?;
        Ok(out.stdout)
    }

    /// Put these entries in the index. Each one is `<mode> <type> <hash>\t<path>`, as `git ls-tree` writes it.
    fn put(&self, entries: &[(String, String)]) -> Result<(), String> {
        let lines: String = entries.iter().map(|(info, path)| format!("{info}\t{path}\0")).collect();
        self.run(&["update-index", "-z", "--index-info"], lines.as_bytes()).map(|_| ())
    }

    fn tree(&self) -> Result<String, String> {
        Ok(String::from_utf8_lossy(&self.run(&["write-tree"], b"")?).trim().to_string())
    }

    /// Commit the index on top of `parent`.
    fn commit(&self, parent: &str, message: &str) -> Result<String, String> {
        let tree = self.tree()?;
        if tree == git_line(self.repo, &["rev-parse", &format!("{parent}^{{tree}}")])? {
            return Ok(parent.into());
        }
        let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"];
        git_line(self.repo, &[&who[..], &["commit-tree", &tree, "-p", parent, "-m", message]].concat())
    }
}

/// Every file of `commit`: `<mode> <type> <hash>` and the path. A path that is not UTF-8 is an error, because the
/// driver could not say whether a position may see it.
fn files_of(repo: &Path, commit: &str) -> Result<Vec<(String, String)>, String> {
    let out = git_bytes(repo, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    let out = String::from_utf8(out).map_err(|_| format!("a path of {commit} is not UTF-8"))?;
    let split = |e: &str| e.split_once('\t').map(|(info, path)| (info.to_string(), path.to_string()));
    out.split('\0').filter(|e| !e.is_empty()).map(|e| split(e).ok_or("git ls-tree gives no path".into())).collect()
}

fn visible(repo: &Path, unit: &Unit, position: Position, commit: &str) -> Result<Vec<(String, String)>, String> {
    let entries = named(unit)?;
    let mut files = files_of(repo, commit)?;
    // A wrong name must not give a session that never hears about its requirements.
    for (entry, name) in entries.iter().zip(unit.requirements.iter().chain(&unit.inputs)) {
        let ExecAllowedOutput::Directory(parts) = entry else { continue };
        let one = vec![ExecAllowedOutput::Directory(parts.clone())];
        if !files.iter().any(|(_, path)| covers(&one, path)) {
            return Err(format!("the file of unit {} names '{name}', which is not in {commit}", unit.id));
        }
    }
    files.retain(|(_, path)| sees(unit, &entries, position, path));
    Ok(files)
}

/// Make the folder for a session: the files of `commit` that `position` may read, and nothing else.
pub fn session_folder(repo: &Path, unit: &Unit, position: Position, commit: &str) -> Result<TempDir, String> {
    let folder = TempDir::new("session").map_err(|e| e.to_string())?;
    let index = Index::new(repo, folder.path())?;
    index.put(&visible(repo, unit, position, commit)?)?;
    index.run(&["checkout-index", "--all"], b"")?;
    Ok(folder)
}

/// Why the work of a session is not taken.
#[derive(Debug, PartialEq, Eq)]
pub enum NotTaken {
    /// The session changed something that its position may not change. One plain sentence for each file.
    Forbidden(Vec<String>),
    /// The driver could not read the folder or write the commit.
    Failed(String),
}

impl From<String> for NotTaken {
    fn from(why: String) -> NotTaken {
        NotTaken::Failed(why)
    }
}

/// Take what a session changed in `folder`, which `session_folder` made from `commit`, as a new commit on top of
/// `commit`. The unit branch does not move: that waits for the gates (`move_unit_branch`). Without a change, this gives
/// `commit` back. The files of the driver (the brief, the result) are left out, and so is a file that git ignores.
pub fn take_changes(
    repo: &Path,
    unit: &Unit,
    position: Position,
    commit: &str,
    folder: &Path,
    message: &str,
) -> Result<String, NotTaken> {
    let index = Index::new(repo, folder)?;
    index.put(&visible(repo, unit, position, commit)?)?;
    let before = index.tree()?;
    let ours: Vec<String> =
        SESSION_FILES.iter().chain(&[".pdd/result-*"]).map(|p| format!(":(exclude){p}")).collect();
    let add = [&["add", "-A", "--", "."][..], &ours.iter().map(String::as_str).collect::<Vec<_>>()].concat();
    index.run(&add, b"")?;
    let after = index.tree()?;

    let out = git_bytes(repo, &["diff-tree", "-r", "-z", "--raw", "--no-renames", &before, &after, "--"])?;
    let all = files_of(repo, commit)?;
    let (mut changes, mut refused) = (Vec::new(), Vec::new());
    let mut fields = out.split(|b| *b == 0);
    // Each change is two fields: ":<old mode> <new mode> <old hash> <new hash> <letter>", then the path.
    while let Some(info) = fields.next().filter(|i| !i.is_empty()) {
        let info = String::from_utf8_lossy(info).into_owned();
        let path = fields.next().ok_or_else(|| "git diff-tree gives a change with no path".to_string())?;
        let Ok(path) = std::str::from_utf8(path) else {
            refused.push(format!("{}: the name is not UTF-8", String::from_utf8_lossy(path)));
            continue;
        };
        let words: Vec<&str> = info.split(' ').collect();
        let [_, mode, _, hash, _] = words[..] else {
            return Err(NotTaken::Failed(format!("git diff-tree gives '{info}'")));
        };
        if !may_change(unit, position, path) {
            refused.push(format!("{path}: the {} may not change it", position.name()));
        } else if mode == "160000" {
            refused.push(format!("{path}: it is a git repository of its own"));
        } else {
            changes.push((format!("{mode} {hash}"), path.to_string()));
        }
    }
    if !refused.is_empty() {
        return Err(NotTaken::Forbidden(refused));
    }
    let whole = Index::new(repo, folder)?;
    whole.put(&all)?;
    whole.put(&changes)?;
    Ok(whole.commit(commit, message)?)
}

/// Take the code out of the unit when its spec or its statements change, so that no writer of them finds code (duty T6
/// of the unit `unit_loop`). The code files are again as in `before`, the last commit of the unit before its code.
/// Gives the new commit on top of `commit`.
pub fn take_code_out(repo: &Path, unit: &Unit, commit: &str, before: &str) -> Result<String, String> {
    let is_code = |path: &str| matches!(part_of(unit, path), Part::Code | Part::ModuleList);
    let mut files = files_of(repo, commit)?;
    files.retain(|(_, path)| !is_code(path));
    files.extend(files_of(repo, before)?.into_iter().filter(|(_, path)| is_code(path)));
    let index = Index::new(repo, repo)?;
    index.put(&files)?;
    index.commit(commit, &format!("pdd: take the code of unit {} out, its statements change", unit.id))
}

/// The branch of a unit. The steps of the unit build on it, and the owner merges it twice.
pub fn unit_branch(unit: &Unit) -> String {
    format!("pdd/unit/{}", unit.id)
}

/// Make the branch of the unit at `commit`. A branch that exists is an error: it may hold work.
pub fn make_unit_branch(repo: &Path, unit: &Unit, commit: &str) -> Result<(), String> {
    git_bytes(repo, &["branch", "--no-track", &unit_branch(unit), commit]).map(|_| ())
}

/// Move the branch of the unit from `from` to `to`, after the gates passed on `to`. When somebody else moved the branch,
/// or `to` does not hold the work of `from`, this is an error and the branch stays.
pub fn move_unit_branch(repo: &Path, unit: &Unit, from: &str, to: &str) -> Result<(), String> {
    if !is_in(repo, from, to) {
        return Err(format!("{to} does not hold {from}, the work so far of the unit {}", unit.id));
    }
    let branch = format!("refs/heads/{}", unit_branch(unit));
    git_bytes(repo, &["update-ref", &branch, to, from]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else a session could write a file whose name a hidden file has already, and replace it without knowing.
    #[test]
    fn no_position_may_write_what_it_does_not_see() {
        use Part::*;
        for part in [Spec, Proofs, Candidates, ModuleList, Code, Statement, Mutant, Parent, Other] {
            for position in Position::ALL {
                assert!(!(hidden(position, part) && may_write(position, part)), "{position:?} {part:?}");
            }
        }
    }
}
