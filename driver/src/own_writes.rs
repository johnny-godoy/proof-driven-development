//! The driver's own writes to `plan/`, and what someone else changed there or in the main checkout (proposal 0011,
//! section 5).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). While several sessions run, the driver writes its records
//! too. So it keeps what it expects to find, and changes that only with its own writes. Anything else that differs was
//! changed by a session, a gate or a person, and the driver cannot tell which one.
//!
//! This detects a change, it does not prevent one, and it does not see a change that was undone before the next look.

use crate::gates::file_sha256;
use crate::git::{git_bytes, git_line};
use crate::operation::{log_path, record_path, store_record, OpRecord};
use crate::receipts::{append_record, write_receipt, Receipt};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Where the results of the gate controls stay between runs, so a control runs again only when something changed.
pub(crate) const CONTROLS: &str = "plan/controls.json";

const STATUS: &str = "git status of the main checkout";

fn status(repo: &Path) -> Result<String, String> {
    let out = git_bytes(repo, &["status", "--porcelain=v1", "--untracked-files=all"])?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// What a session or a gate could change outside its own directory: for each name, a hash or a text. It holds every file
/// under `plan/`, the main checkout's commit and `git status`, and what every worktree shares with the main checkout: the
/// git configuration, attributes, hooks and replacement refs. Other branches are not here, because the owner may work on
/// them at the same time.
fn outside_state(repo: &Path) -> Result<BTreeMap<String, String>, String> {
    let git_dir = repo.join(git_line(repo, &["rev-parse", "--git-common-dir"])?);
    let mut dirs = vec![repo.join("plan"), git_dir.join("hooks"), git_dir.join("info")];
    let mut seen = BTreeMap::new();
    seen.insert("the git configuration".into(), file_sha256(&git_dir.join("config")).unwrap_or_default());
    seen.insert("the commit of the main checkout".into(), git_line(repo, &["rev-parse", "HEAD"])?);
    let refs = git_bytes(repo, &["for-each-ref", "refs/replace/"])?;
    seen.insert("the replacement refs".into(), String::from_utf8_lossy(&refs).into_owned());
    seen.insert(STATUS.into(), status(repo)?);
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                seen.insert(name_of(repo, &path), file_sha256(&path).unwrap_or_default());
            }
        }
    }
    Ok(seen)
}

fn name_of(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo).unwrap_or(path).display().to_string()
}

/// Every write of the driver to `plan/` goes through this value.
pub struct OwnWrites {
    repo: PathBuf,
    expected: BTreeMap<String, String>,
    /// Files that already differed when the driver was about to write them.
    differed: BTreeSet<String>,
}

impl OwnWrites {
    /// Take what is there now as expected.
    pub fn open(repo: &Path) -> Result<OwnWrites, String> {
        Ok(OwnWrites { repo: repo.to_path_buf(), expected: outside_state(repo)?, differed: BTreeSet::new() })
    }

    pub(crate) fn repo(&self) -> &Path {
        &self.repo
    }

    /// Take what is there now as expected. Only when no session and no gate runs: nobody else can be blamed then.
    pub(crate) fn accept_all(&mut self) -> Result<(), String> {
        self.expected = outside_state(&self.repo)?;
        self.differed.clear();
        Ok(())
    }

    /// Do one write to `path`, and expect its result from now on.
    fn write<T>(&mut self, path: &Path, write: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let name = name_of(&self.repo, path);
        if file_sha256(path) != self.expected.get(&name).cloned() {
            self.differed.insert(name.clone());
        }
        let done = write();
        match file_sha256(path) {
            Some(hash) => self.expected.insert(name, hash),
            None => self.expected.remove(&name),
        };
        done
    }

    /// Do one git command of the driver that can change what `git status` of the main checkout says: a new worktree
    /// shows there when the repository does not ignore it.
    pub(crate) fn change_worktrees<T>(&mut self, change: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
        if self.expected.get(STATUS) != Some(&status(&self.repo)?) {
            self.differed.insert(STATUS.into());
        }
        let done = change(&self.repo);
        self.expected.insert(STATUS.into(), status(&self.repo)?);
        done
    }

    pub(crate) fn log(&mut self, entry: &Value) -> Result<(), String> {
        let path = log_path(&self.repo);
        self.write(&path, || append_record(&path, entry).map(|_| ()).map_err(|p| format!("{}: {}", p.file, p.reason)))
    }

    pub(crate) fn receipt(&mut self, receipt: &Receipt) -> Result<(), String> {
        let path = log_path(&self.repo);
        self.write(&path, || {
            let reasons = |ps: Vec<crate::config::Problem>| ps.into_iter().map(|p| p.reason).collect::<Vec<_>>().join("; ");
            write_receipt(&path, receipt).map(|_| ()).map_err(reasons)
        })
    }

    pub(crate) fn store(&mut self, record: &OpRecord) -> Result<(), String> {
        let repo = self.repo.clone();
        self.write(&record_path(&repo, &record.operation), || store_record(&repo, record))
    }

    pub(crate) fn pending(&mut self, line: &str) -> Result<(), String> {
        use std::io::Write;
        let path = self.repo.join("plan").join("pending.jsonl");
        self.write(&path, || {
            let mut file = fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
            writeln!(file, "{line}").map_err(|e| format!("{}: {e}", path.display()))
        })
    }

    /// Keep the results of the gate controls that a gate run wrote to `from`.
    pub(crate) fn controls(&mut self, from: &Path) -> Result<(), String> {
        let path = self.repo.join(CONTROLS);
        self.write(&path, || fs::copy(from, &path).map(|_| ()).map_err(|e| format!("{CONTROLS}: {e}")))
    }

    /// What someone else changed since the last look, in plain words. Then forget the results of the gate controls, which
    /// may be forged, so the controls run again, and take the rest as expected.
    pub(crate) fn changed_by_others(&mut self) -> Result<Option<String>, String> {
        let now = outside_state(&self.repo)?;
        let mut names = std::mem::take(&mut self.differed);
        let all: BTreeSet<&String> = self.expected.keys().chain(now.keys()).collect();
        names.extend(all.into_iter().filter(|k| self.expected.get(*k) != now.get(*k)).cloned());
        self.expected = now;
        if names.is_empty() {
            return Ok(None);
        }
        let _ = fs::remove_file(self.repo.join(CONTROLS));
        self.expected.remove(CONTROLS);
        let names: Vec<String> = names.into_iter().collect();
        Ok(Some(format!("something outside the session's directory changed while it ran: {}", names.join(", "))))
    }
}
