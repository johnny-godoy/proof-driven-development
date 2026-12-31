//! `pdd update`: bring the files of this version of pdd into a project, and keep what the owner changed (proposal 0022).
//!
//! `.pdd/files.toml` records each file that pdd wrote, with the git hash of its text. So there are three texts: the one that pdd
//! wrote, the one of the owner in the commit HEAD, and the new one. git joins them. The first one comes from the history of the
//! project. After a join, no commit holds the text of pdd alone, so pdd keeps it in `.pdd/originals/` for the next update.
//!
//! It starts only when everything is in a commit, so git can take an update back. This is I/O outside the verified core
//! (SAMPLED ON CODE).

use crate::config::{check_toml, load, Problem};
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::init::{
    core_is_ours, existing, has_own_format, has_place, ignore_lines, is_tool, new_file, write_new, NewFile, NotWritten,
};
use crate::init::{SCRIPT, SCRIPT_TEXT};
use crate::start::{check, KindPlan};
use crate::template::{self, is_of_the_owner, Ci, Parts};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

pub const RECORD: &str = ".pdd/files.toml";
const RECORD_SCHEMA: &str = include_str!("../../.pdd/schemas/files.schema.json");
const ORIGINALS: &str = ".pdd/originals";
const NOTE: &str = "# Written by pdd. `pdd update` reads here which files are from pdd, so do not change it.\n\n";

/// The parts that the project has. The paths of the visible ones are in trusted.toml, where the owner changes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Has {
    pub ci: Ci,
    pub proofs: bool,
    pub visible: bool,
}

/// What pdd wrote into the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The version of the program that wrote the files.
    pub version: String,
    pub parts: Has,
    /// Each file with the git hash of the text that pdd wrote, which is not always the text that is there now.
    pub files: BTreeMap<String, String>,
}

pub fn read_record(path: &Path, text: &str) -> Result<Record, Vec<Problem>> {
    let json = check_toml(path, text, RECORD_SCHEMA)?;
    serde_json::from_value(json).map_err(|e| vec![Problem { file: path.display().to_string(), reason: e.to_string() }])
}

/// The record of the project, or `None` when `pdd init` never ran there.
pub(crate) fn record_of(repo: &Path) -> Result<Option<Record>, String> {
    // Behind a link or a file there is nothing that pdd wrote.
    if !has_place(repo, RECORD) {
        return Ok(None);
    }
    match fs::read_to_string(repo.join(RECORD)) {
        Ok(text) => read_record(Path::new(RECORD), &text).map(Some).map_err(|ps| {
            let why = ps.into_iter().map(|p| p.reason).collect::<Vec<_>>().join("; ");
            format!("{RECORD}: {why}")
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{RECORD}: {e}")),
    }
}

pub(crate) fn write_record(repo: &Path, record: &Record) -> Result<(), String> {
    if !has_place(repo, RECORD) {
        return Err(format!("{RECORD} is a link or a directory, or is behind one"));
    }
    let text = toml::to_string(record).map_err(|e| e.to_string())?;
    fs::write(repo.join(RECORD), format!("{NOTE}{text}")).map_err(|e| format!("{RECORD}: {e}"))
}

/// The git hash of each text, as this repository makes it.
pub(crate) fn hashes(repo: &Path, files: &[&NewFile]) -> Result<Vec<String>, String> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let dir = TempDir::new("hashes").map_err(|e| e.to_string())?;
    let mut paths = Vec::new();
    for (n, file) in files.iter().enumerate() {
        let path = dir.path().join(n.to_string());
        fs::write(&path, &file.content).map_err(|e| e.to_string())?;
        paths.push(path.to_str().ok_or("the temporary directory has a name that is no text")?.to_string());
    }
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let out = git_bytes(repo, &[&["hash-object", "--no-filters", "--"], &paths[..]].concat())?;
    Ok(String::from_utf8_lossy(&out).lines().map(str::to_string).collect())
}

/// A file that pdd left as it is, and why.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Left {
    pub file: String,
    pub why: &'static str,
}

/// What `pdd update` did.
#[derive(Debug, Serialize)]
pub struct Updated {
    pub from: String,
    pub to: String,
    /// New files, and files that the owner had not changed.
    pub written: Vec<String>,
    /// Files that hold the changes of the owner and of the new version now.
    pub joined: Vec<String>,
    /// The same, but both changed the same place. The marks of git show where, and the owner decides.
    pub conflicts: Vec<String>,
    /// Files that the new version does not have, and that the owner had not changed.
    pub removed: Vec<String>,
    pub left: Vec<Left>,
    /// Files that need the new text, and pdd cannot put it there.
    pub not_written: Vec<NotWritten>,
    /// Files that did not change, because a tool on which they depend is in `not_written`.
    pub held_back: Vec<String>,
    pub warnings: Vec<String>,
    /// The result of the check of the configuration afterwards. `pdd check` also checks the operation files of the last commit,
    /// and this does not.
    pub check: Result<Vec<KindPlan>, Vec<Problem>>,
}

/// What happens to one file.
enum Step {
    /// The new text goes there as it is.
    Write,
    Join {
        text: Vec<u8>,
        conflict: bool,
    },
    Remove,
    Leave(&'static str),
    CannotWrite,
    /// The owner joined the texts and put the new one of pdd into the originals.
    Accept,
    Nothing,
}

/// The numbers of a version such as 0.1.0, so 0.10.0 comes after 0.9.0.
fn numbers(version: &str) -> Vec<u64> {
    version.split(['.', '-', '+']).map_while(|n| n.parse().ok()).collect()
}

/// The normal files in the commit HEAD, with their hash. Something else, such as a link, has none.
fn in_head(repo: &Path) -> Result<HashMap<String, Option<String>>, String> {
    let out = git_bytes(repo, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"])?;
    let entry = |line: &str| {
        // "<mode> <type> <hash>\t<path>"
        let (head, path) = line.split_once('\t')?;
        let mut head = head.split(' ');
        let normal = head.next()?.starts_with("100");
        Some((path.to_string(), head.nth(1).filter(|_| normal).map(str::to_string)))
    };
    Ok(String::from_utf8_lossy(&out).split('\0').filter_map(entry).collect())
}

fn blob(repo: &Path, hash: &str) -> Option<Vec<u8>> {
    git_bytes(repo, &["cat-file", "blob", hash]).ok()
}

/// Join the changes of the owner and of the new version. The result says whether both changed the same place. `None` when git
/// cannot join them, for example because they are not text.
fn join(repo: &Path, old: &[u8], own: &[u8], new: &[u8], names: [&str; 3]) -> Result<Option<(Vec<u8>, bool)>, String> {
    let dir = TempDir::new("join").map_err(|e| e.to_string())?;
    let mut command = git(repo);
    command.args(["merge-file", "-p", "-q"]);
    for name in names {
        command.args(["-L", name]);
    }
    for (name, text) in [("own", own), ("old", old), ("new", new)] {
        let path = dir.path().join(name);
        fs::write(&path, text).map_err(|e| e.to_string())?;
        command.arg(path);
    }
    let out = command.output().map_err(|e| format!("git merge-file: {e}"))?;
    // The exit code is the number of conflicts, up to 127.
    Ok(out.status.code().filter(|code| (0..=127).contains(code)).map(|code| (out.stdout, code > 0)))
}

/// Bring the files of this program into the project at `repo`.
pub fn update(repo: &Path) -> Result<Updated, String> {
    let files_of = |parts: &Parts, ci| {
        let mut files = template::files(parts, ci);
        // The paths of the visible ones are not known here, and trusted.toml belongs to the owner.
        files.retain(|(path, _)| path != "trusted.toml");
        files.push((SCRIPT.into(), SCRIPT_TEXT.into()));
        files
    };
    update_to(repo, env!("CARGO_PKG_VERSION"), files_of)
}

/// The same with the files of another version, for the tests.
pub fn update_to(
    repo: &Path,
    version: &str,
    files_of: impl Fn(&Parts, Ci) -> Vec<(String, Vec<u8>)>,
) -> Result<Updated, String> {
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let top = git_line(repo, &["rev-parse", "--show-toplevel"])?;
    if fs::canonicalize(&top).ok().as_deref() != Some(repo) {
        return Err(format!("run this in the top directory of the repository: {top}"));
    }
    let record =
        record_of(repo)?.ok_or_else(|| format!("{RECORD} is not there: prepare the project with pdd init first"))?;
    if numbers(&record.version) > numbers(version) {
        return Err(format!(
            "pdd {} wrote the files of this project, and this is pdd {version}: install the newer one",
            record.version
        ));
    }
    let changed = git_bytes(repo, &["status", "--porcelain", "--untracked-files=all"])?;
    if !changed.is_empty() {
        let list = String::from_utf8_lossy(&changed).lines().take(5).collect::<Vec<_>>().join(", ");
        return Err(format!(
            "some changes are in no commit: {list}. Commit or stash them, so you can take the update back"
        ));
    }

    let has = &record.parts;
    let visible = if has.visible { vec![String::new()] } else { Vec::new() };
    let new: Vec<NewFile> = files_of(&Parts { proofs: has.proofs, visible, ci: Some(has.ci) }, has.ci)
        .into_iter()
        .map(|(path, content)| new_file(path, content))
        .collect();
    let new_hashes = hashes(repo, &new.iter().collect::<Vec<_>>())?;
    let head = in_head(repo)?;
    let core_fits = core_is_ours(repo);
    let marks = [format!("pdd {}", record.version), format!("pdd {version}")];

    // First decide about every file, and then write.
    let mut steps: Vec<(&NewFile, Step)> = Vec::new();
    for (file, new_hash) in new.iter().zip(&new_hashes) {
        let path = file.path.as_str();
        let old_hash = record.files.get(path);
        let kept = head.get(&format!("{ORIGINALS}/{path}")).cloned().flatten();
        let step = match (old_hash, head.get(path)) {
            (Some(_), _) if is_of_the_owner(path) => Step::Nothing,
            (_, Some(Some(now))) if now == new_hash => Step::Nothing,
            (Some(old), Some(Some(now))) if now == old => Step::Write,
            (Some(old), Some(Some(_))) if old == new_hash => Step::Nothing,
            (_, Some(_)) if kept.as_ref() == Some(new_hash) => Step::Accept,
            (Some(old), Some(Some(now))) => {
                let joined = match (blob(repo, old), blob(repo, now)) {
                    (Some(old), Some(own)) => join(repo, &old, &own, &file.content, ["yours", &marks[0], &marks[1]])?,
                    _ => None,
                };
                match joined {
                    Some((text, _)) if text == file.content => Step::Write,
                    Some((text, conflict)) => Step::Join { text, conflict },
                    None => Step::CannotWrite,
                }
            }
            (Some(_), None) => Step::Leave("you removed it"),
            (None, there) => match (there, existing(repo, file)) {
                (None, None) if path.starts_with("core/") && !core_fits => {
                    Step::Leave("the directory core/ holds something else")
                }
                (None, None) if has_own_format(repo, path) => Step::Leave("you have your own format"),
                (None, None) => Step::Write,
                _ if is_of_the_owner(path) => Step::Nothing,
                _ if is_tool(path) => Step::CannotWrite,
                _ => Step::Leave("it was there before pdd"),
            },
            // It is a link now, or something else that is no normal file.
            (Some(_), Some(None)) => Step::CannotWrite,
        };
        steps.push((file, step));
    }
    let gone: Vec<NewFile> = record
        .files
        .keys()
        .filter(|p| !is_of_the_owner(p) && !new.iter().any(|f| f.path == **p))
        .map(|p| new_file(p.as_str(), ""))
        .collect();
    for file in &gone {
        steps.push((
            file,
            match head.get(&file.path) {
                None => Step::Nothing,
                Some(now) if now.as_ref() == record.files.get(&file.path) => Step::Remove,
                Some(_) => Step::Leave("pdd does not use it any more, and you changed it"),
            },
        ));
    }

    // The gates and CI call the tools, and nobody tried a mix of old and new ones. So then no file changes.
    let tools_fit = !steps.iter().any(|(f, step)| is_tool(&f.path) && matches!(step, Step::CannotWrite));
    let mut done = Updated {
        from: record.version.clone(),
        to: version.into(),
        written: Vec::new(),
        joined: Vec::new(),
        conflicts: Vec::new(),
        removed: Vec::new(),
        left: Vec::new(),
        not_written: Vec::new(),
        held_back: Vec::new(),
        warnings: Vec::new(),
        check: Ok(Vec::new()),
    };
    let mut files = record.files.clone();
    let put = |path: &str, text: &[u8]| -> Result<(), String> {
        if !has_place(repo, path) {
            return Err(format!(
                "{path} is behind a link or a file. Take the update back with git stash --include-untracked"
            ));
        }
        if repo.join(path).exists() {
            fs::write(repo.join(path), text).map_err(|e| format!("{path}: {e}"))
        } else {
            write_new(repo, &new_file(path, text))
        }
    };
    let take_away = |path: &str| -> Result<(), String> {
        if head.contains_key(path) && has_place(repo, path) {
            fs::remove_file(repo.join(path)).map_err(|e| format!("{path}: {e}"))?;
            // git keeps no empty directory either. The call fails for one that holds something.
            for dir in Path::new(path).ancestors().skip(1).take_while(|d| !d.as_os_str().is_empty()) {
                if fs::remove_dir(repo.join(dir)).is_err() {
                    break;
                }
            }
        }
        Ok(())
    };
    let hash_of: HashMap<&str, &String> = new.iter().map(|f| f.path.as_str()).zip(&new_hashes).collect();
    for (file, step) in steps {
        let path = file.path.clone();
        let acts = matches!(step, Step::Write | Step::Join { .. } | Step::Remove);
        if acts && !tools_fit {
            done.held_back.push(path);
            continue;
        }
        let original = format!("{ORIGINALS}/{path}");
        match step {
            Step::Write => {
                put(&path, &file.content)?;
                take_away(&original)?;
                files.insert(path.clone(), hash_of[path.as_str()].clone());
                done.written.push(path);
            }
            Step::Join { text, conflict } => {
                put(&path, &text)?;
                put(&original, &file.content)?;
                files.insert(path.clone(), hash_of[path.as_str()].clone());
                if conflict { &mut done.conflicts } else { &mut done.joined }.push(path);
            }
            Step::Remove => {
                take_away(&path)?;
                take_away(&original)?;
                files.remove(&path);
                done.removed.push(path);
            }
            Step::Leave(why) => {
                if !hash_of.contains_key(path.as_str()) {
                    take_away(&original)?;
                    files.remove(&path);
                }
                done.left.push(Left { file: path, why });
            }
            Step::CannotWrite => done
                .not_written
                .push(NotWritten { file: path, content: String::from_utf8_lossy(&file.content).into_owned() }),
            Step::Accept => {
                files.insert(path.clone(), hash_of[path.as_str()].clone());
            }
            Step::Nothing => match hash_of.get(path.as_str()) {
                Some(hash) if head.get(&path).cloned().flatten().as_ref() == Some(hash) => {
                    take_away(&original)?;
                    files.insert(path, hash.to_string());
                }
                Some(_) => {}
                None => {
                    files.remove(&path);
                }
            },
        }
    }
    let complete = done.not_written.is_empty() && done.held_back.is_empty();
    // An update that is not complete goes on later from the old version, so the marks of a conflict name the right one.
    let version = if complete { version.to_string() } else { record.version.clone() };
    let now = Record { version, parts: record.parts.clone(), files };
    if now != record {
        write_record(repo, &now)?;
    }
    let lines = ignore_lines(repo, has.proofs, has.visible);
    if !lines.is_empty() {
        done.warnings.push(format!("these lines are missing in .gitignore: {}", lines.join(" ")));
    }
    done.check = load(repo).and_then(|c| check(&c));
    Ok(done)
}

impl Updated {
    /// The report as JSON, and whether the project is ready.
    pub fn report(&self) -> (serde_json::Value, bool) {
        let ready =
            self.conflicts.is_empty() && self.not_written.is_empty() && self.held_back.is_empty() && self.check.is_ok();
        let nothing = [&self.written, &self.joined, &self.removed].iter().all(|l| l.is_empty());
        let next = if !self.conflicts.is_empty() {
            "you and the new version changed the same place: decide in each file of conflicts, and remove the marks of git"
        } else if !self.not_written.is_empty() {
            "pdd does not find the text that it wrote before. When this clone has not the whole history, type git fetch --unshallow and \
             pdd update again. Or join the content in not_written with your file, save the content alone in .pdd/originals/ under \
             the same path, commit both, and type pdd update again"
        } else if self.check.is_err() {
            "the configuration has the problems listed in check: solve them, and type: pdd check"
        } else if nothing {
            "nothing changed: the project has the files of this version"
        } else {
            "read the changes with git diff, and commit them. Or git stash --include-untracked takes them all back"
        };
        let check = match &self.check {
            Ok(kinds) => json!({ "start": "ok", "kinds": kinds }),
            Err(problems) => json!({ "start": "stop", "problems": problems }),
        };
        let json = json!({
            "update": if ready { "done" } else { "not complete" },
            "from": self.from, "to": self.to, "written": self.written, "joined": self.joined, "conflicts": self.conflicts,
            "removed": self.removed, "left": self.left, "not_written": self.not_written, "held_back": self.held_back,
            "warnings": self.warnings, "check": check, "next": next,
        });
        (json, ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_compared_by_its_numbers() {
        assert!(
            numbers("0.10.0") > numbers("0.9.2")
                && numbers("1.0.0") > numbers("0.99.0")
                && numbers("0.1.0") == numbers("0.1.0")
        );
    }
}
