//! The branch of one unit, and the folder that a session of the unit works in (proposal 0014, sections 1 and 5).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether a path is allowed
//! (`pdd_core::facts::decide::path_allowed`, PROVEN ON CODE).
//!
//! A session gets a new folder outside the repository, with no git history. The folder holds what the unit file names
//! (its requirements and inputs), the unit's own files that the position may read, and the files that every session
//! needs. A file that the position must not see is left out, also when an entry of `inputs` covers it.
//!
//! The folder is a barrier against accidents, not a wall: a session runs with the rights of the user and can read the
//! whole computer.
//!
//! The layout of a unit, whose directory is `core/src/<name>`:
//! - `core/src/<name>/`: `spec.rs`, `complete.rs` (proofs about the spec and the statements), `candidates.toml` (inputs
//!   for the mutants), and `mod.rs`. Every other file there is code, with no directories.
//! - `statements/<name>/` and `mutants/<name>/`.
//!
//! The driver writes two lists that the crate needs to build: `mod.rs`, with the files of the unit, and
//! `core/src/statements.rs`, with all statements. A folder gets lists of the files that are in it, so a session can build
//! although some files are hidden from it. A commit gets the lists of all files.
//!
//! The implementer sees `complete.rs`, because code can need its proofs. That file can hold copies of mutants, but only of
//! those that are proved equal to the spec, so they show no wrong behavior.

use crate::changes::entry_parts;
use crate::config::Unit;
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::receipts::{hex, sha256};
use crate::review::gives_instructions;
use crate::waits::is_in;
use crate::worker::SESSION_FILES;
use pdd_core::facts::decide::{path_allowed, ExecAllowedOutput};
use std::collections::BTreeMap;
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
    /// `mod.rs`. Only the driver writes it.
    ModuleList,
    Code,
    Statement,
    Mutant,
    /// The `lib.rs` or `mod.rs` next to the directory, which declares the unit.
    Parent,
    /// The `statements.rs` next to the directory. Only the driver writes it.
    StatementList,
    /// Not a file of this unit.
    Other,
}

/// Whether the project in `root` has code of this unit, and not only its spec and its proofs.
pub(crate) fn has_code(root: &Path, unit: &Unit) -> bool {
    std::fs::read_dir(root.join(&unit.directory)).into_iter().flatten().flatten().any(|entry| {
        let path = format!("{}/{}", unit.directory, entry.file_name().to_string_lossy());
        part_of(unit, &path) == Part::Code
    })
}

/// The directories of the unit: its own, its statements and its mutants.
pub(crate) fn directories(unit: &Unit) -> [String; 3] {
    let name = unit.directory.rsplit('/').next().unwrap_or(&unit.directory);
    [format!("{}/", unit.directory), format!("statements/{name}/"), format!("mutants/{name}/")]
}

/// What a session in `position` may change, as paths for its brief.
pub(crate) fn may_change_paths(unit: &Unit, position: Position) -> Vec<String> {
    let [own, statements, mutants] = directories(unit);
    let (parent, _) = unit.directory.rsplit_once('/').unwrap_or((".", ""));
    match position {
        Position::SpecWriter => vec![format!("{own}spec.rs"), format!("{parent}/lib.rs")],
        Position::StatementWriter => vec![statements],
        Position::RedTeam => vec![mutants],
        Position::KillWriter => vec![statements, format!("{own}complete.rs"), format!("{own}candidates.toml")],
        Position::Implementer => vec![own],
        // It changes nothing. These are the paths that the authors could change.
        Position::Reviewer => vec![own, statements],
    }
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
    match beside {
        Some("lib.rs" | "mod.rs") => Part::Parent,
        Some("statements.rs") => Part::StatementList,
        _ => Part::Other,
    }
}

/// The table "The steps of a unit" of proposal 0014 and the table of roles in the method: what must stay hidden.
fn hidden(position: Position, part: Part) -> bool {
    use Position::*;
    match part {
        Part::Spec | Part::ModuleList | Part::Parent | Part::StatementList | Part::Other => false,
        // They use the statements, so they can be broken while the spec or a statement is new. The kill writer repairs them.
        Part::Proofs => !matches!(position, KillWriter | Implementer | Reviewer),
        Part::Code => !matches!(position, Implementer | Reviewer),
        Part::Mutant | Part::Candidates => !matches!(position, RedTeam | KillWriter),
        // The spec comes from the source alone, so its writer does not fit it to the statements.
        Part::Statement => position == SpecWriter,
    }
}

fn may_write(position: Position, part: Part) -> bool {
    use Position::*;
    match position {
        SpecWriter => matches!(part, Part::Spec | Part::Parent),
        StatementWriter => part == Part::Statement,
        RedTeam => part == Part::Mutant,
        KillWriter => matches!(part, Part::Statement | Part::Proofs | Part::Candidates),
        Implementer => part == Part::Code,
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
    let is_file =
        entries.iter().any(|e| matches!(e, ExecAllowedOutput::Directory(p) if p.join(&b'/') == path.as_bytes()));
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

/// A commit on top of `commit` with the same files, which only says something.
pub(crate) fn same_files_with_message(repo: &Path, commit: &str, message: &str) -> Result<String, String> {
    let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"];
    git_line(repo, &[&who[..], &["commit-tree", &format!("{commit}^{{tree}}"), "-p", commit, "-m", message]].concat())
}

/// A commit on top of `commit` that also has these files, or `commit` itself when it has them. No working tree is needed, so no
/// link of a session can lead the driver to another place.
pub(crate) fn commit_with_files(
    repo: &Path,
    commit: &str,
    files: &BTreeMap<String, String>,
    message: &str,
) -> Result<String, String> {
    let index = Index::new(repo, repo)?;
    index.run(&["read-tree", commit], b"")?;
    let mut entries = Vec::new();
    for (path, text) in files {
        let hash = index.run(&["hash-object", "-w", "--no-filters", "--stdin"], text.as_bytes())?;
        entries.push((format!("100644 blob {}", String::from_utf8_lossy(&hash).trim()), path.clone()));
    }
    index.put(&entries)?;
    index.commit(commit, message)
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
    write_lists(repo, unit, &mut files)?;
    Ok(files)
}

/// Make the lists of the driver name the files that are in `files`. The list of statements has the same form as
/// `scripts/check_statements.py --wire` gives it.
fn write_lists(repo: &Path, unit: &Unit, files: &mut Vec<(String, String)>) -> Result<(), String> {
    let mut modules: Vec<String> = Vec::new();
    let mut statements: Vec<(String, String)> = Vec::new();
    for (_, path) in files.iter() {
        let Some(name) = path.strip_suffix(".rs") else { continue };
        if let ["statements", of, name] = name.split('/').collect::<Vec<_>>()[..] {
            statements.push((of.to_string(), name.to_string()));
        }
        modules.extend(under(name, &unit.directory).filter(|n| !n.contains('/') && *n != "mod").map(str::to_string));
    }
    statements.sort();
    modules.sort();
    let index = Index::new(repo, repo)?;
    let store = |text: String| -> Result<String, String> {
        let hash = index.run(&["hash-object", "-w", "--stdin"], text.as_bytes())?;
        Ok(format!("100644 blob {}", String::from_utf8_lossy(&hash).trim()))
    };
    let (start, end) = ("use vstd::prelude::*;\n\n", "verus! {\n} // verus!\n");

    let module_list = format!("{}/mod.rs", unit.directory);
    let old = files.iter().position(|(_, path)| *path == module_list);
    let mut named: Vec<String> = Vec::new();
    if let Some(i) = old {
        let hash = files[i].0.rsplit(' ').next().unwrap_or_default();
        let text = String::from_utf8_lossy(&git_bytes(repo, &["cat-file", "blob", hash])?).into_owned();
        let name = |l: &str| Some(l.trim().strip_prefix("pub mod ")?.strip_suffix(';')?.to_string());
        named = text.lines().filter_map(name).collect();
        named.sort();
    }
    // A list with the right names stays as it is, so a list in another form gives no change.
    if old.is_none() || named != modules {
        let list: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
        let info = store(format!("{start}{list}\n{end}"))?;
        match old {
            Some(i) => files[i].0 = info,
            None => files.push((info, module_list)),
        }
    }

    if let Some(list) = files.iter_mut().find(|(_, path)| part_of(unit, path) == Part::StatementList) {
        let up = "../".repeat(list.1.matches('/').count());
        let one = |(of, name): &(String, String)| {
            format!("#[path = \"{up}statements/{of}/{name}.rs\"]\npub mod {name};\npub use {name}::*;\n\n")
        };
        list.0 = store(format!("{start}{}{end}", statements.iter().map(one).collect::<String>()))?;
    }
    Ok(())
}

/// Make the folder for a session: the files of `commit` that `position` may read, and nothing else.
pub fn session_folder(repo: &Path, unit: &Unit, position: Position, commit: &str) -> Result<TempDir, String> {
    let folder = TempDir::new("session").map_err(|e| e.to_string())?;
    let index = Index::new(repo, folder.path())?;
    index.put(&visible(repo, unit, position, commit)?)?;
    index.run(&["checkout-index", "--all"], b"")?;
    Ok(folder)
}

/// What changed between two commits, as a diff of the files that `position` may read, so that a reviewer finds no mutant
/// in it.
pub(crate) fn visible_change(
    repo: &Path,
    unit: &Unit,
    position: Position,
    from: &str,
    to: &str,
) -> Result<Vec<u8>, String> {
    let tree = |commit: &str| {
        let index = Index::new(repo, repo)?;
        index.put(&visible(repo, unit, position, commit)?)?;
        index.tree()
    };
    let show = ["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--binary"];
    git_bytes(repo, &[&show[..], &[&tree(from)?, &tree(to)?, "--"]].concat())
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
/// `commit`. The step of the unit started from `start`, which is an older commit when the session is a retry: a red team
/// may repair the mutants of its own round, and not those of an earlier one. The unit branch does not move: that waits for the gates (`move_unit_branch`). Without a change, this gives
/// `commit` back. The files of the driver (the brief, the result, its two lists) are left out, and so is a file that git ignores.
pub fn take_changes(
    repo: &Path,
    unit: &Unit,
    position: Position,
    start: &str,
    commit: &str,
    folder: &Path,
    message: &str,
) -> Result<String, NotTaken> {
    let index = Index::new(repo, folder)?;
    index.put(&visible(repo, unit, position, commit)?)?;
    let before = index.tree()?;
    let ours: Vec<String> = SESSION_FILES.iter().chain(&[".pdd/result-*"]).map(|p| format!(":(exclude){p}")).collect();
    let add = [&["add", "-A", "--", "."][..], &ours.iter().map(String::as_str).collect::<Vec<_>>()].concat();
    index.run(&add, b"")?;
    let after = index.tree()?;

    let out = git_bytes(repo, &["diff-tree", "-r", "-z", "--raw", "--no-renames", &before, &after, "--"])?;
    let (mut changes, mut refused) = (Vec::new(), Vec::new());
    let of_earlier_rounds = files_of(repo, start)?;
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
        if matches!(part_of(unit, path), Part::StatementList | Part::ModuleList) {
            continue;
        }
        if !may_change(unit, position, path) {
            refused.push(format!("{path}: the {} may not change it", position.name()));
        } else if part_of(unit, path) == Part::Mutant && of_earlier_rounds.iter().any(|(_, old)| old == path) {
            // Each round judges every earlier mutant again (duty T2 of the unit `unit_loop`), so none may get easier.
            refused.push(format!(
                "{path}: the {} may add a mutant, and not change or delete an earlier one",
                position.name()
            ));
        } else if mode == "160000" {
            refused.push(format!("{path}: it is a git repository of its own"));
        } else {
            changes.push((format!("{mode} {hash}"), path.to_string()));
        }
    }
    if !refused.is_empty() {
        return Err(NotTaken::Forbidden(refused));
    }
    if changes.is_empty() {
        return Ok(commit.into());
    }
    let mut all = files_of(repo, commit)?;
    all.retain(|(_, path)| !changes.iter().any(|(_, changed)| changed == path));
    all.extend(changes.into_iter().filter(|(info, _)| !info.starts_with("000000")));
    write_lists(repo, unit, &mut all)?;
    let whole = Index::new(repo, folder)?;
    whole.put(&all)?;
    Ok(whole.commit(commit, message)?)
}

/// Take the code out of the unit when its spec or its statements change, so that no writer of them finds code (duty T6
/// of the unit `unit_loop`). Gives the new commit on top of `commit`.
pub fn take_code_out(repo: &Path, unit: &Unit, commit: &str) -> Result<String, String> {
    let mut files = files_of(repo, commit)?;
    files.retain(|(_, path)| part_of(unit, path) != Part::Code);
    write_lists(repo, unit, &mut files)?;
    let index = Index::new(repo, repo)?;
    index.put(&files)?;
    index.commit(commit, &format!("pdd: take the code of unit {} out, its statements change", unit.id))
}

/// What the header of each statement says (duty T7 of the unit `unit_loop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// It may change.
    Red,
    /// The review is done, and the owner did not approve it yet.
    Provisional,
    /// The owner approved it, and it is in the base branch.
    Frozen,
}

/// The name of a header line `// pdd-<name>: <value>`, as stage0/lib.py reads it.
fn header_name(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let line = line.strip_prefix("//").or_else(|| line.strip_prefix('#'))?;
    let (name, _) = line.trim_start().strip_prefix("pdd-")?.split_once(':')?;
    let is_plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (!name.is_empty() && name.bytes().all(is_plain)).then_some(name)
}

/// The hash of a statement without the header lines that may change. It equals `statement_hash` of stage0/lib.py.
fn statement_hash(text: &str) -> String {
    let may_change = |l: &&str| matches!(header_name(l), Some("status" | "stale" | "sha256"));
    hex(&sha256(text.split_inclusive('\n').filter(|l| !may_change(l)).collect::<String>().as_bytes()))
}

fn marked(text: &str, mark: Mark) -> Result<String, String> {
    let (word, locked) = match mark {
        Mark::Red => ("red", false),
        Mark::Provisional => ("provisional", true),
        Mark::Frozen => ("frozen", true),
    };
    let mut out = String::new();
    let mut found = false;
    // Only the first 30 lines are the header, as in stage0/lib.py.
    for (i, line) in text.split_inclusive('\n').enumerate() {
        match header_name(line).filter(|_| i < 30) {
            Some("status") if !found => {
                found = true;
                out.push_str(&format!("// pdd-status: {word}\n"));
                if locked {
                    out.push_str(&format!("// pdd-sha256: {}\n", statement_hash(text)));
                }
            }
            Some("status" | "sha256") => {}
            _ => out.push_str(line),
        }
    }
    if found {
        Ok(out)
    } else {
        Err("it has no line `pdd-status:`".into())
    }
}

/// The statements of the unit in a commit: the path and the text.
pub(crate) fn statements_of(repo: &Path, unit: &Unit, commit: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (info, path) in files_of(repo, commit)? {
        if part_of(unit, &path) == Part::Statement && path.ends_with(".rs") {
            let hash = info.rsplit(' ').next().unwrap_or_default();
            let text = String::from_utf8(git_bytes(repo, &["cat-file", "blob", hash])?);
            out.push((path.clone(), text.map_err(|_| format!("{path} is not UTF-8"))?));
        }
    }
    Ok(out)
}

/// The words of a line `// pdd-NAME: WORDS` in the header of a file.
pub(crate) fn header_words<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let line = text.lines().take(30).find(|l| header_name(l) == Some(name))?;
    line.split_once(':').map(|(_, words)| words.trim()).filter(|w| !w.is_empty())
}

/// Mark every statement of the unit, in a new commit on top of `commit`.
pub(crate) fn mark_statements(repo: &Path, unit: &Unit, commit: &str, mark: Mark) -> Result<String, String> {
    let mut files = files_of(repo, commit)?;
    let index = Index::new(repo, repo)?;
    for (path, text) in statements_of(repo, unit, commit)? {
        let text = marked(&text, mark).map_err(|why| format!("{path}: {why}"))?;
        let hash = index.run(&["hash-object", "-w", "--stdin"], text.as_bytes())?;
        if let Some(file) = files.iter_mut().find(|(_, p)| *p == path) {
            file.0 = format!("100644 blob {}", String::from_utf8_lossy(&hash).trim());
        }
    }
    index.put(&files)?;
    let word = match mark {
        Mark::Red => "red",
        Mark::Provisional => "provisional",
        Mark::Frozen => "frozen",
    };
    index.commit(commit, &format!("pdd: mark the statements of unit {} {word}", unit.id))
}

/// Whether two commits have the same text of the unit: its spec, and its statements whatever their marks say.
pub(crate) fn same_text(repo: &Path, unit: &Unit, one: &str, other: &str) -> Result<bool, String> {
    let hashes = |commit: &str| -> Result<Vec<(String, String)>, String> {
        let mut all: Vec<_> =
            files_of(repo, commit)?.into_iter().filter(|(_, p)| part_of(unit, p) == Part::Spec).collect();
        all.extend(statements_of(repo, unit, commit)?.into_iter().map(|(path, text)| (statement_hash(&text), path)));
        Ok(all)
    };
    Ok(hashes(one)? == hashes(other)?)
}

/// Bring the base branch into the work of the unit: a merge commit of `commit` and `base`, or `commit` when it holds the
/// base already. Two units each add a line to the file that declares them, and git keeps both lines. The driver writes its
/// two lists new. Another conflict is an error that names the files.
pub(crate) fn merge_base_into(repo: &Path, unit: &Unit, commit: &str, base: &str) -> Result<String, String> {
    if is_in(repo, base, commit) {
        return Ok(commit.into());
    }
    let rules = TempDir::new("attributes").map_err(|e| e.to_string())?;
    let file = rules.path().join("attributes");
    let (parent, _) = unit.directory.rsplit_once('/').unwrap_or((".", ""));
    let lines = ["lib.rs", "mod.rs", "statements.rs"].map(|f| format!("/{parent}/{f} merge=union\n"));
    std::fs::write(&file, lines.concat()).map_err(|e| e.to_string())?;
    let out = git(repo)
        .args(["-c", &format!("core.attributesFile={}", file.display())])
        .args(["merge-tree", "--write-tree", "--name-only", "-z", "--no-messages", commit, base])
        .output()
        .map_err(|e| format!("git merge-tree: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut names = text.split('\0').filter(|n| !n.is_empty());
    let tree = names.next().unwrap_or_default().to_string();
    match out.status.code() {
        Some(0) => {}
        Some(1) => {
            let names: Vec<&str> = names.collect();
            return Err(format!(
                "your branch and the unit both changed {}, and git cannot join them",
                names.join(", ")
            ));
        }
        _ => return Err(format!("git merge-tree: {}", String::from_utf8_lossy(&out.stderr).trim())),
    }
    let mut files = files_of(repo, &tree)?;
    write_lists(repo, unit, &mut files)?;
    let index = Index::new(repo, repo)?;
    index.put(&files)?;
    let message = format!("pdd: bring the base branch into unit {}", unit.id);
    let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"];
    git_line(repo, &[&who[..], &["commit-tree", &index.tree()?, "-p", commit, "-p", base, "-m", &message]].concat())
}

/// The branch with the statements that wait for the owner. The owner merges it before the code. The branch of the unit goes
/// on with the code at the same time.
pub fn statements_branch(unit: &Unit) -> String {
    format!("pdd/statements/{}", unit.id)
}

/// The branch of a unit. The steps of the unit build on it, and the owner merges it twice.
pub fn unit_branch(unit: &Unit) -> String {
    format!("pdd/unit/{}", unit.id)
}

/// Make the branch of the unit at `commit`. A branch that exists is an error: it may hold work.
pub fn make_unit_branch(repo: &Path, unit: &Unit, commit: &str) -> Result<(), String> {
    git_bytes(repo, &["branch", "--no-track", &unit_branch(unit), commit]).map(|_| ())
}

/// Bring the branch of the unit to `commit`, where the driver's log says that it is. A crash can leave the branch away or
/// one step behind. A branch with other work is an error, and it stays.
pub(crate) fn bring_unit_branch(repo: &Path, unit: &Unit, commit: &str) -> Result<(), String> {
    bring(repo, &unit_branch(unit), commit)
}

/// The same for the branch with the statements that wait for the owner.
pub(crate) fn bring_statements_branch(repo: &Path, unit: &Unit, commit: &str) -> Result<(), String> {
    bring(repo, &statements_branch(unit), commit)
}

fn bring(repo: &Path, branch: &str, commit: &str) -> Result<(), String> {
    let name = format!("refs/heads/{branch}");
    match git_line(repo, &["rev-parse", "--verify", "-q", &name]) {
        Err(_) => git_bytes(repo, &["branch", "--no-track", branch, commit]).map(|_| ()),
        Ok(at) if at == commit => Ok(()),
        Ok(at) if is_in(repo, &at, commit) => git_bytes(repo, &["update-ref", &name, commit, &at]).map(|_| ()),
        Ok(at) => Err(format!("the branch {branch} has work that is not of pdd: it is at {at}, not {commit}")),
    }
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

    /// The hash must be the one that stage0/gate_frozen.py wants, so this uses a statement that this repository froze.
    #[test]
    fn a_mark_changes_only_the_header_and_has_the_hash_of_stage_0() {
        let frozen = include_str!("../../statements/ready/accepted_plan_has_unique_names.rs");
        let red = marked(frozen, Mark::Red).unwrap();
        assert!(red.starts_with("// pdd-status: red\n// pdd-method-commit:"));
        assert_eq!(marked(&red, Mark::Frozen).unwrap(), frozen);
        let provisional = marked(frozen, Mark::Provisional).unwrap();
        assert_eq!(provisional, frozen.replace("pdd-status: frozen", "pdd-status: provisional"));
        assert_ne!(statement_hash(&frozen.replace("out ==>", "!out ==>")), statement_hash(frozen));
        assert!(marked("fn f() {}\n", Mark::Red).is_err());
    }

    /// Else a session could write a file whose name a hidden file has already, and replace it without knowing.
    #[test]
    fn no_position_may_write_what_it_does_not_see() {
        use Part::*;
        for part in [Spec, Proofs, Candidates, ModuleList, Code, Statement, Mutant, Parent, StatementList, Other] {
            for position in Position::ALL {
                assert!(!(hidden(position, part) && may_write(position, part)), "{position:?} {part:?}");
            }
        }
    }
}
