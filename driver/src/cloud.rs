//! One cloud session for each task (proposal 0024, part 1): hand the folder of a session out as a branch, and take the work
//! back from there.
//!
//! This is I/O outside the verified core (SAMPLED ON CODE), and it stands in the place of `run_worker`: the same folder, the same
//! brief, and the same ends. So the rest of the driver does not know where a session ran, and judges its work in the same way.
//!
//! Only a session of Claude can start a cloud session. So the driver leaves a request in `plan/handouts/`, and the session that
//! runs `/pdd:run` starts one cloud session for each request (`pdd handouts`). The task itself is in the commit that the driver
//! pushed. The driver refuses the work when the branch does not go on from that commit, or when one of the files changed that
//! the driver wrote for the session.
//!
//! Nothing here changes what the driver watches during a run (`own_writes.rs`): not the git settings, not the files of the
//! main checkout, and in `plan/` only the directory of the requests.

use crate::config::Problem;
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::operation::nonce;
use crate::review::CHANGE;
use crate::worker::{read_result, stays_inside, Brief, WorkerEnd, SESSION_FILES};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where the requests are. The lead session writes there during a run too.
pub(crate) const HANDOUTS: &str = "plan/handouts";

/// The repository that the cloud sessions work with.
const REMOTE: &str = "origin";

/// How long the driver waits between two looks at the branch: short at first, then longer.
const FIRST_LOOK: Duration = Duration::from_millis(200);
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// One request: a session that the lead session starts.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Handout {
    pub name: String,
    /// What the session is called in the list of sessions.
    pub title: String,
    pub branch: String,
    /// The commit that the driver pushed. The work must go on from it.
    pub commit: String,
    /// The complete prompt. The lead session passes it on word for word.
    pub prompt: String,
    /// "open", "back" when the work came back, or "given up" when the driver no longer waits.
    pub state: String,
}

/// What the lead session does next.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Next {
    pub to_start: Vec<Handout>,
    /// The ids of sessions that the driver no longer waits for, with the names of their requests.
    pub to_stop: Vec<(String, String)>,
    pub run_goes_on: bool,
}

fn request(repo: &Path, name: &str) -> PathBuf {
    repo.join(HANDOUTS).join(format!("{name}.json"))
}

/// The lead session's own note about a request. The driver never writes it, so the two never write the same file.
fn note(repo: &Path, name: &str, kind: &str) -> PathBuf {
    repo.join(HANDOUTS).join(format!("{name}.{kind}"))
}

/// Write through another file, so nobody reads a half of it.
fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let half = path.with_extension("half");
    let write = || {
        fs::create_dir_all(path.parent().unwrap_or(path))?;
        fs::write(&half, text)?;
        fs::rename(&half, path)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

fn store(repo: &Path, h: &Handout) -> Result<(), String> {
    let text = serde_json::to_string_pretty(h).map_err(|e| e.to_string())?;
    write_whole(&request(repo, &h.name), &(text + "\n"))
}

/// Every request, in the order of their names.
fn all(repo: &Path) -> Result<Vec<Handout>, String> {
    let Ok(entries) = fs::read_dir(repo.join(HANDOUTS)) else { return Ok(vec![]) };
    let mut files: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let text = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
        })
        .collect()
}

/// A driver that crashed waits for nothing any more. Its phase starts again with a new request.
pub(crate) fn give_up_old_requests(repo: &Path) -> Result<(), String> {
    for mut h in all(repo)?.into_iter().filter(|h| h.state == "open") {
        h.state = "given up".into();
        store(repo, &h)?;
    }
    Ok(())
}

/// What there is to do for the lead session. It waits up to `longest` for something, and ends at once when no driver runs.
pub fn next(repo: &Path, longest: Duration) -> Result<Next, String> {
    let end = Instant::now() + longest;
    // The run may have started in this moment, and has no lock yet.
    let at_least = Instant::now() + longest.min(Duration::from_secs(3));
    loop {
        // First the lock, then the requests: a request that the driver wrote just before its end still shows.
        let run_goes_on = repo.join("plan/lock").exists();
        let mut next = Next { run_goes_on, ..Next::default() };
        for h in all(repo)? {
            let session = fs::read_to_string(note(repo, &h.name, "session")).ok();
            match (h.state.as_str(), session) {
                ("open", None) => next.to_start.push(h),
                ("given up", Some(id)) if !note(repo, &h.name, "stopped").exists() => {
                    next.to_stop.push((h.name, id.trim().into()))
                }
                _ => {}
            }
        }
        let nothing = next.to_start.is_empty() && next.to_stop.is_empty();
        if !nothing || Instant::now() >= end || (!run_goes_on && Instant::now() >= at_least) {
            return Ok(next);
        }
        std::thread::sleep(FIRST_LOOK);
    }
}

fn known(repo: &Path, name: &str) -> Result<(), String> {
    all(repo)?.iter().any(|h| h.name == name).then_some(()).ok_or(format!("there is no request '{name}'"))
}

/// The lead session started the session `id` for this request.
pub fn started(repo: &Path, name: &str, id: &str) -> Result<(), String> {
    known(repo, name)?;
    let path = note(repo, name, "session");
    if let Ok(before) = fs::read_to_string(&path) {
        return Err(format!("the session {} was started for '{name}' already", before.trim()));
    }
    let is_id = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if !is_id {
        return Err(format!("'{id}' is not the id of a session"));
    }
    write_whole(&path, &format!("{id}\n"))
}

/// The lead session stopped the session of this request.
pub fn stopped(repo: &Path, name: &str) -> Result<(), String> {
    known(repo, name)?;
    write_whole(&note(repo, name, "stopped"), "")
}

/// What makes OpenSSH fail instead of asking, and end when it cannot connect or the other side is silent for a minute.
const QUIET_SSH: &str = "-o BatchMode=yes -o ConnectTimeout=60 -o ServerAliveInterval=15 -o ServerAliveCountMax=4";

/// The SSH command that git would use, with the options of `QUIET_SSH`. They come last, and ssh takes the first value of an
/// option, so the options in the user's own command win. `None` leaves the command to git: the program is known to take other
/// options, or nothing can be added to it. `env` gives the value of an environment variable, and `setting` that of a git setting.
fn quiet_ssh(env: impl Fn(&str) -> Option<OsString>, setting: impl Fn(&str) -> Option<String>) -> Option<String> {
    let text = |name: &str| env(name).map(OsString::into_string).transpose().ok();
    // The same order as in git. Only the value of GIT_SSH is a path and not a line for the shell.
    let (command, program) = match text("GIT_SSH_COMMAND")?.or_else(|| setting("core.sshCommand")) {
        Some(line) => {
            let program = line.split_whitespace().next()?.to_string();
            (line, program)
        }
        None => match text("GIT_SSH")? {
            Some(path) => (format!("'{}'", path.replace('\'', r"'\''")), path),
            None => ("ssh".into(), "ssh".into()),
        },
    };
    let name = program.rsplit('/').next().unwrap_or_default();
    // With `auto`, git looks at the name of the program, as without a variant.
    let variant = text("GIT_SSH_VARIANT")?.or_else(|| setting("ssh.variant")).filter(|v| v != "auto");
    let is_openssh = match variant.as_deref() {
        Some("plink" | "putty" | "tortoiseplink" | "simple") => return None,
        Some(_) => true,
        None if name == "ssh" || name == "ssh.exe" => true,
        None if command.to_lowercase().contains("plink") => return None,
        None => false,
    };
    if is_openssh {
        return Some(format!("{command} {QUIET_SSH}"));
    }
    // A program of the user, for example a script that calls ssh. As git does, ask it with `-G` whether it takes the options of
    // OpenSSH. The shell asks, so this happens only when git uses SSH. It asks in a subshell, because the command can start with
    // `exec` and would end the shell.
    Some(format!(
        "pdd_ssh() {{ if ({command} {QUIET_SSH} -G pdd.invalid) </dev/null >/dev/null 2>&1; then {command} {QUIET_SSH} \"$@\"; \
         else {command} \"$@\"; fi; }}; pdd_ssh"
    ))
}

/// Git for the network: it never asks a question, and it ends when nothing moves for a minute.
pub(crate) fn remote_git(repo: &Path) -> Command {
    let mut command = git(repo);
    command.args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=60"]).env("GIT_TERMINAL_PROMPT", "0");
    let setting = |name: &str| {
        let value = git_bytes(repo, &["config", "--get", name]).ok()?;
        Some(String::from_utf8_lossy(&value).trim_end_matches('\n').to_string())
    };
    if let Some(ssh) = quiet_ssh(|name| std::env::var_os(name), setting) {
        command.env("GIT_SSH_COMMAND", ssh);
    }
    command
}

fn done(command: &mut Command, what: &str) -> Result<Vec<u8>, String> {
    let out = command.output().map_err(|e| format!("cannot {what}: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("cannot {what}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).lines().next().unwrap_or_default().to_string()
}

/// The objects of the repository with the folder of the session as the working tree.
struct Folder<'a> {
    dir: &'a Path,
    objects: PathBuf,
}

impl Folder<'_> {
    fn git(&self) -> Command {
        let mut command = git(self.dir);
        command.env("GIT_DIR", &self.objects).env("GIT_WORK_TREE", self.dir);
        command
    }

    /// The folder as one commit. A folder that is a git worktree gets its history. The others were cut off from it, because
    /// their position may not see everything, so their commit has none, and every file in them is there on purpose.
    fn commit(&self, name: &str) -> Result<String, String> {
        let scratch = TempDir::new("index").map_err(|e| e.to_string())?;
        let index = scratch.path().join("index");
        let git = || {
            let mut command = self.git();
            command.env("GIT_INDEX_FILE", &index);
            command
        };
        let has_history = self.dir.join(".git").exists();
        if has_history {
            done(git().args(["add", "-A", "--", "."]), "read the folder of the session")?;
            done(git().args(["add", "-f", "--"]).args(SESSION_FILES), "read the brief")?;
        } else {
            done(git().args(["add", "-A", "-f", "--", "."]), "read the folder of the session")?;
        }
        let tree = line(done(git().arg("write-tree"), "store the folder of the session")?);
        let mut commit = self.git();
        commit.args(["-c", "user.name=pdd", "-c", "user.email=pdd@invalid", "commit-tree", "--no-gpg-sign", &tree]);
        if has_history {
            commit.args(["-p", &git_line(self.dir, &["rev-parse", "--verify", "HEAD^{commit}"])?]);
        }
        Ok(line(done(commit.args(["-m", &format!("chore: hand out {name}")]), "commit the folder of the session")?))
    }

    /// Put what changed between the two commits into the folder.
    fn take(&self, from: &str, to: &str) -> Result<(), String> {
        let show = ["diff", "--binary", "--no-ext-diff", "--no-textconv", "--no-renames", "--ignore-submodules=none"];
        let patch = done(self.git().args(show).args([from, to, "--"]), "read the work")?;
        let mut child = self
            .git()
            .args(["apply", "--whitespace=nowarn", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        // Git reads all of its input before it says what is wrong.
        let written = child.stdin.take().map(|mut input| input.write_all(&patch));
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() || !matches!(written, Some(Ok(()))) {
            return Err(format!(
                "the work does not fit into the folder of the session: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(())
    }
}

/// The prompt of a cloud session. `cut_off` says that its branch holds only what its position may read.
fn prompt(brief: &Brief, branch: &str, cut_off: bool) -> String {
    let is_reviewer = brief.change.is_some();
    let mut text = format!(
        "Read {} in the root of this repository and do exactly what it says. The file that its agent_file field names tells you how to \
         work.\n\nYou run in a cloud session of your own, so you hand the work back in another way than that file says. After you wrote the \
         result file, make one commit on the current branch, {branch}, with ",
        SESSION_FILES[0],
    );
    if is_reviewer {
        text += &format!("only the result file (`git add -f {}`)", brief.result_file);
    } else {
        text += &format!(
            "everything that you changed and the result file (`git add -A && git add -f {}`)",
            brief.result_file
        );
    }
    text += ", and push it to that branch. Push nothing before the work is finished, because pdd takes the first push that has the result \
             file. Push to no other branch, open no pull request, write no comment on GitHub, and do not change the commit that you started \
             from. Do not change the files that pdd wrote for you: the brief, the agent file and the schema.";
    if let Some(unit) = &brief.unit {
        text += &format!(" Set the environment variable PDD_UNIT to {unit} for each command that checks your work.");
    }
    if cut_off {
        text += "\n\nThis branch holds only what your position may read. Use git only to commit and push: do not fetch or read other \
                 branches or the history of the repository.";
    }
    text + "\n\nNobody reads what you write in this conversation, and nobody can answer a question here. When you need to know something, \
            end with the status need-info in the result file, and push it."
}

/// Push the folder as a new branch, and leave the request for the lead session.
fn hand_out(repo: &Path, folder: &Folder, brief: &Brief) -> Result<Handout, String> {
    let name = format!("{}-{}-{}-{}", brief.operation, brief.phase, brief.position, nonce());
    let commit = folder.commit(&name)?;
    let branch = format!("claude/pdd-task-{name}");
    let push = || {
        done(remote_git(repo).args(["push", "-q", REMOTE, &format!("{commit}:refs/heads/{branch}")]), "push the task")
    };
    // A network that fails once is no reason to lose the attempt of a task.
    push().or_else(|_| {
        std::thread::sleep(Duration::from_secs(2));
        push()
    })?;
    let title = format!("pdd: {} ({})", brief.operation, brief.position);
    let prompt = prompt(brief, &branch, !folder.dir.join(".git").exists());
    let handout = Handout { name, title, branch, commit, prompt, state: "open".into() };
    store(repo, &handout)?;
    Ok(handout)
}

/// The commit with the result file on the branch, when it is there. An error of the network is no answer: look again later.
fn look(repo: &Path, h: &Handout, result_file: &str) -> Option<String> {
    let there =
        done(remote_git(repo).args(["ls-remote", REMOTE, &format!("refs/heads/{}", h.branch)]), "look at the branch")
            .ok()?;
    let tip = line(there).split_whitespace().next()?.to_string();
    if tip == h.commit {
        return None;
    }
    // A reference of our own: FETCH_HEAD is one file for all the threads that wait.
    let ours = format!("refs/pdd/handouts/{}", h.name);
    let what = format!("+refs/heads/{}:{ours}", h.branch);
    done(remote_git(repo).args(["fetch", "-q", "--no-tags", "--no-write-fetch-head", REMOTE, &what]), "fetch the work")
        .ok()?;
    let tip = git_line(repo, &["rev-parse", "--verify", &ours]).ok()?;
    let there = git(repo).args(["cat-file", "-e", &format!("{tip}:{result_file}")]).output().ok()?;
    there.status.success().then_some(tip)
}

/// Check the work and put it into the folder of the session.
fn take_back(repo: &Path, folder: &Folder, h: &Handout, tip: &str) -> Result<(), String> {
    let goes_on =
        git(repo).args(["merge-base", "--is-ancestor", &h.commit, tip]).output().map_err(|e| e.to_string())?;
    if !goes_on.status.success() {
        return Err(format!("the branch {} does not go on from the commit that pdd handed out", h.branch));
    }
    let names = ["diff", "--name-only", "--no-renames", "-z", &h.commit, tip, "--"];
    let changed = done(git(repo).args(names), "read the names of the changed files")?;
    let changed = String::from_utf8_lossy(&changed).into_owned();
    if let Some(file) = changed.split('\0').find(|f| *f == CHANGE || SESSION_FILES.contains(f)) {
        return Err(format!("the session changed {file}, which pdd wrote for it"));
    }
    folder.take(&h.commit, tip)
}

/// Run one session in the cloud: hand its folder out, wait for the work, and take it back. It ends like `run_worker`.
pub fn run_in_cloud(repo: &Path, dir: &Path, brief: &Brief, timeout: Duration, stop: &AtomicBool) -> WorkerEnd {
    let result_path = dir.join(&brief.result_file);
    let problem = |reason: String| Problem { file: result_path.display().to_string(), reason };
    if !stays_inside(&brief.result_file) {
        return WorkerEnd::NoValidResult(vec![problem(
            "the result file path must be relative to the worktree and stay inside it".into(),
        )]);
    }
    let _ = fs::remove_file(&result_path);
    let end = Instant::now() + timeout;
    let objects = match git_line(repo, &["rev-parse", "--git-common-dir"]) {
        Ok(path) => repo.join(path),
        Err(why) => return WorkerEnd::NotStarted(problem(why)),
    };
    let folder = Folder { dir, objects };
    let mut handout = match hand_out(repo, &folder, brief) {
        Ok(h) => h,
        Err(why) => return WorkerEnd::NotStarted(problem(why)),
    };
    let mut wait = FIRST_LOOK;
    let found = loop {
        if let Some(tip) = look(repo, &handout, &brief.result_file) {
            break Ok(tip);
        }
        let next_look = Instant::now() + wait;
        while Instant::now() < next_look && Instant::now() < end && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
        if stop.load(Ordering::Relaxed) {
            break Err(WorkerEnd::NoValidResult(vec![problem("the driver stopped the session".into())]));
        }
        if Instant::now() >= end {
            break Err(WorkerEnd::TimedOut);
        }
        wait = (wait * 2).min(LONGEST_WAIT);
    };
    handout.state = if found.is_ok() { "back" } else { "given up" }.into();
    if let Err(why) = store(repo, &handout) {
        return WorkerEnd::NoValidResult(vec![problem(why)]);
    }
    let taken = match found {
        Ok(tip) => take_back(repo, &folder, &handout, &tip),
        Err(ended) => return ended,
    };
    let _ = git(repo).args(["update-ref", "-d", &format!("refs/pdd/handouts/{}", handout.name)]).output();
    match taken {
        Err(why) => WorkerEnd::NoValidResult(vec![problem(why)]),
        Ok(()) => match read_result(&result_path) {
            Ok(result) => WorkerEnd::Result(result),
            Err(problems) => WorkerEnd::NoValidResult(problems),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With this value of `core.sshCommand` when it is not empty, and with no other setting. The variables and the git settings of
    /// the developer do not count here.
    fn quiet(ssh_command: &str, env: &[(&str, &str)]) -> Option<String> {
        let value = |name: &str| env.iter().find(|(n, _)| *n == name).map(|(_, v)| OsString::from(v));
        let setting =
            |name: &str| (name == "core.sshCommand" && !ssh_command.is_empty()).then(|| ssh_command.to_string());
        quiet_ssh(value, setting)
    }

    #[test]
    fn the_ssh_command_of_the_user_stays_and_gets_the_options_that_end_it() {
        let with = |command: &str| Some(format!("{command} {QUIET_SSH}"));
        assert_eq!(quiet("", &[]), with("ssh"));
        assert_eq!(quiet("ssh -i mine", &[]), with("ssh -i mine"));
        // The same order as in git.
        let both = [("GIT_SSH_COMMAND", "/usr/bin/ssh -p 2"), ("GIT_SSH", "/other/ssh")];
        assert_eq!(quiet("ssh -i mine", &both), with("/usr/bin/ssh -p 2"));
        assert_eq!(quiet("ssh -i mine", &both[1..]), with("ssh -i mine"));
        assert_eq!(quiet("", &[("GIT_SSH", "/it's mine/ssh")]), with(r"'/it'\''s mine/ssh'"));
        assert_eq!(quiet("", &[("GIT_SSH_COMMAND", "mine"), ("GIT_SSH_VARIANT", "ssh")]), with("mine"));
    }

    #[test]
    fn a_program_that_takes_no_options_of_openssh_is_left_alone() {
        assert_eq!(quiet("plink -i mine", &[]), None);
        assert_eq!(quiet("", &[("GIT_SSH", "/opt/TortoisePlink.exe")]), None);
        assert_eq!(quiet("mine", &[("GIT_SSH_VARIANT", "simple")]), None);
        assert_eq!(quiet(" ", &[]), None);
    }

    #[test]
    fn with_the_variant_auto_the_name_of_the_program_counts_as_without_a_variant() {
        let auto = ("GIT_SSH_VARIANT", "auto");
        assert_eq!(quiet("/opt/plink -i mine", &[auto]), None);
        assert_eq!(quiet("", &[("GIT_SSH", "/opt/plink"), auto]), None);
        for command in ["ssh -i mine", "my-script"] {
            assert_eq!(quiet(command, &[auto]), quiet(command, &[]));
        }
        let setting = |name: &str| {
            let value = match name {
                "core.sshCommand" => "plink",
                "ssh.variant" => "auto",
                _ => return None,
            };
            Some(value.to_string())
        };
        assert_eq!(quiet_ssh(|_| None, setting), None);
    }
}
