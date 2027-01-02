//! The driver's own writes to `plan/`, and what someone else changed there or in the main checkout (proposal 0011,
//! section 5).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). While several sessions run, the driver writes its records
//! too. So it keeps what it expects to find, and changes that only with its own writes. Anything else that differs was
//! changed by a session, a gate or a person, and the driver cannot tell which one.
//!
//! This detects a change, it does not prevent one, and it does not see a change that was undone before the next look.

use crate::cloud::HANDOUTS;
use crate::gates::file_sha256;
use crate::git::{git_bytes, git_line};
use crate::operation::{log_path, record_path, store_record, OpRecord, LEFT_ANSWERS};
use crate::receipts::{append_record, read_log, write_receipt, Receipt};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Where the results of the gate controls stay between runs, so a control runs again only when something changed.
pub(crate) const CONTROLS: &str = "plan/controls.json";

/// `git status` of the main checkout, without the driver's own files. `plan/` is hashed file by file, and each session
/// has its worktree under `.pdd/work/`, which shows here when the repository does not ignore it.
fn status(repo: &Path) -> Result<String, String> {
    let out = git_bytes(repo, &["status", "--porcelain=v1", "--untracked-files=all", "--no-renames", "-z"])?;
    let entries = String::from_utf8_lossy(&out).into_owned();
    // Each entry is two letters, a space and the path.
    let is_ours = |path: &str| {
        path.starts_with(".pdd/work/")
            || (path.starts_with("plan/") && !["plan/operations/", "plan/units/"].iter().any(|p| path.starts_with(p)))
    };
    let others = entries.split('\0').filter(|e| e.get(3..).is_some_and(|path| !is_ours(path)));
    Ok(others.collect::<Vec<_>>().join("\n"))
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
    seen.insert("git status of the main checkout".into(), status(repo)?);
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            // Git writes this list by itself when it cleans up.
            if path == git_dir.join("info").join("refs") {
                continue;
            }
            // `pdd answer` writes here during a run. The run lists every answer that it takes.
            if path == repo.join(LEFT_ANSWERS) {
                continue;
            }
            // The threads that wait for cloud sessions and the lead session write here. A request says nothing about the
            // work: that comes from a branch, and it is checked against the commit that the driver pushed.
            if path == repo.join(HANDOUTS) {
                continue;
            }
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
    /// Files outside the repository that this run depends on: the agent files of an installed plugin.
    watched: Vec<PathBuf>,
    /// Files that already differed when the driver was about to write them.
    differed: BTreeSet<String>,
}

impl OwnWrites {
    /// Take what is there now as expected.
    pub fn open(repo: &Path) -> Result<OwnWrites, String> {
        let (expected, watched, differed) = (outside_state(repo)?, Vec::new(), BTreeSet::new());
        Ok(OwnWrites { repo: repo.to_path_buf(), expected, watched, differed })
    }

    /// Look at these files too, from now on.
    pub(crate) fn watch(&mut self, files: &[PathBuf]) -> Result<(), String> {
        self.watched = files.to_vec();
        self.accept_all()
    }

    fn state(&self) -> Result<BTreeMap<String, String>, String> {
        let mut state = outside_state(&self.repo)?;
        let hash = |p: &PathBuf| (p.display().to_string(), file_sha256(p).unwrap_or_default());
        state.extend(self.watched.iter().map(hash));
        Ok(state)
    }

    pub(crate) fn repo(&self) -> &Path {
        &self.repo
    }

    /// Take what is there now as expected. Only when no session and no gate runs: nobody else can be blamed then.
    pub(crate) fn accept_all(&mut self) -> Result<(), String> {
        self.expected = self.state()?;
        self.differed.clear();
        Ok(())
    }

    /// Do one write to `path`, and expect its result from now on.
    fn write<T>(&mut self, path: &Path, write: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        #[cfg(test)]
        crash::count()?;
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

    pub(crate) fn log(&mut self, entry: &Value) -> Result<(), String> {
        let path = log_path(&self.repo);
        self.write(&path, || append_record(&path, entry).map(|_| ()).map_err(|p| format!("{}: {}", p.file, p.reason)))
    }

    /// The number of entries in the log.
    pub(crate) fn log_length(&self) -> Result<u64, String> {
        let log = read_log(&log_path(&self.repo)).map_err(|p| format!("{}: {}", p.file, p.reason))?;
        Ok(log.lines.len() as u64)
    }

    pub(crate) fn receipt(&mut self, receipt: &Receipt) -> Result<(), String> {
        let path = log_path(&self.repo);
        self.write(&path, || {
            let reasons =
                |ps: Vec<crate::config::Problem>| ps.into_iter().map(|p| p.reason).collect::<Vec<_>>().join("; ");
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
        let now = self.state()?;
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

/// A crash of the driver before one of its writes, for the unit tests.
#[cfg(test)]
pub(crate) mod crash {
    use std::cell::Cell;

    thread_local! { static WRITES_LEFT: Cell<Option<u32>> = const { Cell::new(None) } }

    /// Let this many writes of this thread pass, and fail the ones after them. `None` lets all pass.
    pub(crate) fn after(writes: Option<u32>) {
        WRITES_LEFT.set(writes);
    }

    pub(super) fn count() -> Result<(), String> {
        match WRITES_LEFT.get() {
            Some(0) => Err("a crash of the test".into()),
            left => {
                WRITES_LEFT.set(left.map(|n| n - 1));
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::TempDir;

    fn repo() -> TempDir {
        let dir = TempDir::new("own-writes").unwrap();
        fs::create_dir_all(dir.path().join("plan")).unwrap();
        git_bytes(dir.path(), &["init", "-q"]).unwrap();
        commit(&dir);
        dir
    }

    fn commit(dir: &TempDir) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@invalid"];
        git_bytes(dir.path(), &[&who[..], &["commit", "-q", "--allow-empty", "-m", "x"]].concat()).unwrap();
    }

    #[test]
    fn a_write_of_the_driver_is_no_change_and_does_not_hide_one_that_came_before_it() {
        let dir = repo();
        let mut writes = OwnWrites::open(dir.path()).unwrap();
        writes.pending("one").unwrap();
        assert_eq!(writes.changed_by_others(), Ok(None));
        fs::write(dir.path().join("plan/pending.jsonl"), "forged\n").unwrap();
        writes.pending("two").unwrap();
        assert!(writes.changed_by_others().unwrap().unwrap().contains("plan/pending.jsonl"));
        assert_eq!(writes.changed_by_others(), Ok(None), "each change is told once");
    }

    #[test]
    fn a_new_commit_in_the_main_checkout_is_a_change() {
        let dir = repo();
        let mut writes = OwnWrites::open(dir.path()).unwrap();
        commit(&dir);
        assert!(writes.changed_by_others().unwrap().unwrap().contains("the commit of the main checkout"));
    }

    #[test]
    fn a_commit_that_git_does_not_know_is_not_merged() {
        let dir = repo();
        let head = git_line(dir.path(), &["rev-parse", "HEAD"]).unwrap();
        assert!(crate::waits::is_in(dir.path(), &head, &head));
        assert!(!crate::waits::is_in(dir.path(), &"1".repeat(40), &head));
    }
}
