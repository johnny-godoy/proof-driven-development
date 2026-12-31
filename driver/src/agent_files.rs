//! The agent files: how a session of each position works (proposal 0012, part 1).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). A run reads every file that it needs once, before any session
//! starts, so an update of the plugin in the middle of a run changes nothing. For each position the driver takes the first
//! one that is there:
//!
//! 1. `.claude/agents/<position>.md` of the project.
//! 2. `agents/<position>.md` of the plugin in the directory that `[plugin] directory` of `pdd.toml` names.
//! 3. The same file of the installed plugin. `claude plugin list --json` says where it is.
//!
//! The first two, and the settings in `pdd.toml` that choose them, come from the commit of the plan, not from the working
//! tree. So only a commit on the base branch changes them. An installed plugin is outside the repository, and a session has
//! your rights, so it can change one. The driver does not prevent that: it notices a change during the run (`own_writes.rs`),
//! and no result of that time counts. The next run takes the plugin as it is then.

use crate::config::{read_project, Project};
use crate::gates::TempDir;
use crate::git::git_bytes;
use crate::receipts::{hex, sha256};
use crate::worker::{kill_session, marked};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(crate) const REVIEWER: &str = "reviewer";
pub(crate) const PLANNER: &str = "planner";
/// The plugin and its marketplace, so a plugin of someone else with the same short name does not count.
const PLUGIN: &str = "pdd@proof-driven-development";
/// The driver works with the plugin versions 0.1.*. Change it when a new driver needs new agent files.
const PLUGIN_SERIES: &str = "0.1.";
/// `claude plugin list` answers in about a second.
const ANSWER_TIME: Duration = Duration::from_secs(30);

/// Which agent file a session got. The receipts name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentUsed {
    /// For example "pdd-plugin 0.1.0". `None` for a file of the project, whose commit the history has.
    pub plugin: Option<String>,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub(crate) struct AgentFile {
    pub(crate) text: Vec<u8>,
    pub(crate) used: AgentUsed,
}

/// The agent files of one run.
#[derive(Debug, Default)]
pub(crate) struct AgentFiles {
    by_position: BTreeMap<String, AgentFile>,
    has_reviewer: bool,
    /// The files outside the repository that these came from.
    pub(crate) outside: Vec<PathBuf>,
}

impl AgentFiles {
    pub(crate) fn get(&self, position: &str) -> Option<&AgentFile> {
        self.by_position.get(position)
    }

    /// The file of the session that reads each change, or `None` when `pdd.toml` turns it off.
    pub(crate) fn reviewer(&self) -> Option<&AgentFile> {
        self.get(REVIEWER).filter(|_| self.has_reviewer)
    }

    /// Read the file of each of these positions, and of the reviewer unless `pdd.toml` turns it off. With no position there
    /// is no session, so nothing is read. An error stops the run before any session starts. `worker` is the command of a
    /// session.
    pub(crate) fn read(
        repo: &Path,
        commit: &str,
        worker: &[String],
        positions: impl Iterator<Item = String>,
    ) -> Result<AgentFiles, String> {
        let mut wanted: BTreeSet<String> = positions.collect();
        if wanted.is_empty() {
            return Ok(AgentFiles::default());
        }
        let text = in_commit(repo, commit, "pdd.toml")?.ok_or("pdd.toml is not in the commit HEAD: commit it")?;
        let project = read_project(Path::new("pdd.toml"), &String::from_utf8_lossy(&text)).map_err(|ps| {
            ps.iter().map(|p| format!("{} of the commit HEAD: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
        })?;
        let has_reviewer = project.review.has_reviewer();
        if has_reviewer {
            wanted.insert(REVIEWER.into());
        }
        let (mut by_position, mut outside) = (BTreeMap::new(), Vec::new());
        let mut plugin = None;
        // Without a planner, a stuck task goes to the owner. So a project whose agent files have none can still run.
        let may_plan = project.plan.has_planner() && !wanted.contains(PLANNER);
        let wanted = wanted.into_iter().map(|p| (p, true)).chain(may_plan.then(|| (PLANNER.to_string(), false)));
        for (position, is_needed) in wanted {
            let own = format!(".claude/agents/{position}.md");
            let (text, from) = if let Some(text) = in_commit(repo, commit, &own)? {
                (text, None)
            } else {
                if !is_needed && plugin.is_none() && project.plugin.directory.is_none() {
                    continue;
                }
                if plugin.is_none() {
                    plugin = Some(Plugin::find(repo, commit, &project, worker)?);
                }
                let plugin = plugin.as_ref().ok_or("no plugin")?;
                let path = format!("agents/{position}.md");
                let text = plugin.file(repo, commit, &path)?;
                if text.is_none() && !is_needed {
                    continue;
                }
                if let Place::Installed(dir) = &plugin.place {
                    outside.push(dir.join(&path));
                }
                let missing =
                    || format!("{} has no agent file for the position '{position}': write {own}", plugin.name());
                (text.ok_or_else(missing)?, Some(plugin.name()))
            };
            if text.is_empty() {
                return Err(format!("the agent file of the position '{position}' is empty"));
            }
            let used = AgentUsed { plugin: from, sha256: hex(&sha256(&text)) };
            by_position.insert(position, AgentFile { text, used });
        }
        Ok(AgentFiles { by_position, has_reviewer, outside })
    }
}

/// The content of a file in a commit, or `None` when the commit has no such file. A link does not count.
fn in_commit(repo: &Path, commit: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let entry = git_bytes(repo, &["--literal-pathspecs", "ls-tree", "-z", commit, "--", path])?;
    // The modes of a file are 100644 and 100755, and the one of a link is 120000.
    if !entry.starts_with(b"100") {
        return Ok(None);
    }
    git_bytes(repo, &["show", &format!("{commit}:{path}")]).map(Some)
}

enum Place {
    /// A directory of the repository, read from the commit.
    InCommit(String),
    /// Where Claude Code keeps the installed plugin.
    Installed(PathBuf),
}

struct Plugin {
    place: Place,
    version: String,
}

impl Plugin {
    fn find(repo: &Path, commit: &str, project: &Project, worker: &[String]) -> Result<Plugin, String> {
        let place = match &project.plugin.directory {
            Some(dir) => Place::InCommit(dir.trim_end_matches('/').into()),
            None => Place::Installed(ask(program(worker), repo, ANSWER_TIME)?),
        };
        let mut plugin = Plugin { place, version: String::new() };
        let manifest = ".claude-plugin/plugin.json";
        let text =
            plugin.file(repo, commit, manifest)?.ok_or_else(|| format!("{} has no {manifest}", plugin.place()))?;
        let json: Value = serde_json::from_slice(&text).map_err(|e| format!("{}: {manifest}: {e}", plugin.place()))?;
        let version = json["version"].as_str().unwrap_or_default();
        if json["name"] != "pdd" || !version.starts_with(PLUGIN_SERIES) {
            return Err(format!(
                "{} is {} {version}, and this driver needs pdd {PLUGIN_SERIES}*: update the plugin or the driver",
                plugin.place(),
                json["name"].as_str().unwrap_or("a plugin with no name"),
            ));
        }
        plugin.version = version.into();
        Ok(plugin)
    }

    /// For messages.
    fn place(&self) -> String {
        match &self.place {
            Place::InCommit(dir) => format!("the plugin in {dir}/ of the commit HEAD"),
            Place::Installed(dir) => format!("the plugin in {}", dir.display()),
        }
    }

    fn name(&self) -> String {
        format!("pdd-plugin {}", self.version)
    }

    fn file(&self, repo: &Path, commit: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
        match &self.place {
            Place::InCommit(dir) => in_commit(repo, commit, &format!("{dir}/{path}")),
            Place::Installed(dir) => match fs::read(dir.join(path)) {
                Ok(text) => Ok(Some(text)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{}: {e}", dir.join(path).display())),
            },
        }
    }
}

/// The program to ask about the plugin: the one of the worker command when that is a `claude`.
fn program(worker: &[String]) -> &str {
    let is_claude = |c: &&String| Path::new(c.as_str()).file_name().is_some_and(|n| n == "claude");
    worker.first().filter(is_claude).map_or("claude", String::as_str)
}

/// Ask Claude Code where the plugin is. The answer depends on the project, so the question runs in the repository.
fn ask(claude: &str, repo: &Path, time: Duration) -> Result<PathBuf, String> {
    let asked = |why: &str| {
        format!(
            "'{claude} plugin list --json' {why}, so the driver cannot find the plugin pdd, which has the agent files. When \
             the sessions use another program, name a directory with the plugin in pdd.toml: [plugin] directory = \"...\""
        )
    };
    let temp = TempDir::new("plugin-list").map_err(|e| e.to_string())?;
    let (out, err) = (temp.path().join("out"), temp.path().join("err"));
    let file = |p: &Path| fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()));
    let command = [claude, "plugin", "list", "--json"].map(String::from);
    let mut child = marked("pdd-plugin-list", &command)
        .current_dir(repo)
        .stdout(file(&out)?)
        .stderr(file(&err)?)
        .spawn()
        .map_err(|e| asked(&format!("cannot start: {e}")))?;
    let until = Instant::now() + time;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            _ => break None,
        }
    };
    kill_session(&mut child);
    match status {
        None => Err(asked(&format!("gave no answer in {} seconds", time.as_secs()))),
        Some(s) if !s.success() => {
            let why = fs::read(&err).unwrap_or_default();
            Err(asked(&format!("failed ({})", String::from_utf8_lossy(&why).trim())))
        }
        Some(_) => place_in_list(&fs::read(&out).map_err(|e| e.to_string())?, repo),
    }
}

/// Whether an entry of the list counts in `repo`: it is for this project, or for no single project.
fn is_for(entry: &Value, repo: &Path) -> bool {
    let same = |p: &str| p == repo.as_os_str() || fs::canonicalize(p).is_ok_and(|p| p == repo);
    entry["projectPath"].as_str().is_none_or(same)
}

/// Find the plugin in the answer of `claude plugin list --json`. The format is not documented as stable, so an answer that
/// the driver does not know is an error, never a guess.
///
/// The list also has the entries of other projects, and says that they are enabled when this project enables the plugin.
/// `projectPath` tells them apart. Of the entries that count here, the one with the narrowest scope wins.
fn place_in_list(answer: &[u8], repo: &Path) -> Result<PathBuf, String> {
    let unknown = |what: &str| format!("this driver cannot read the answer of 'claude plugin list --json': {what}");
    let list: Value = serde_json::from_slice(answer).map_err(|e| unknown(&e.to_string()))?;
    let list = list.as_array().ok_or_else(|| unknown("it is no list"))?;
    let ours: Vec<&Value> = list.iter().filter(|p| p["id"] == PLUGIN && is_for(p, repo)).collect();
    if ours.is_empty() {
        return Err(format!(
            "the plugin pdd is not installed, and it has the agent files. Install {PLUGIN} in Claude Code, or name its \
             directory in pdd.toml: [plugin] directory = \"...\""
        ));
    }
    let mut places = BTreeSet::new();
    let mut narrowest = u8::MAX;
    for p in ours {
        match p["enabled"].as_bool() {
            Some(true) => {}
            Some(false) => continue,
            None => return Err(unknown("an entry does not say whether it is enabled")),
        }
        // Claude Code loads a plugin of a marketplace on this computer from its own folder, not from the copy.
        let dir = p["readFromFolder"].as_str().or(p["installPath"].as_str());
        let dir = PathBuf::from(dir.ok_or_else(|| unknown("an entry names no folder"))?);
        let scope = match p["scope"].as_str() {
            Some("managed") => 0,
            Some("local") => 1,
            Some("project") => 2,
            _ => 3,
        };
        if scope < narrowest {
            narrowest = scope;
            places.clear();
        }
        if scope == narrowest {
            places.insert(dir);
        }
    }
    match (places.pop_first(), places.pop_first()) {
        (None, _) => Err(format!("the plugin {PLUGIN} is installed but not enabled: enable it in Claude Code")),
        (Some(one), None) => Ok(one),
        (Some(a), Some(b)) => {
            Err(format!("the plugin pdd is installed twice, in {} and {}: remove one", a.display(), b.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str =
        r#"{"id": "pdd@proof-driven-development", "version": "0.1.0", "enabled": true, "installPath": "/a"}"#;

    fn found(list: &str) -> Result<PathBuf, String> {
        place_in_list(list.as_bytes(), Path::new("/here"))
    }

    /// The entry for one project, with its own folder.
    fn for_project(scope: &str, project: &str, folder: &str) -> String {
        let more = format!("\"scope\": \"{scope}\", \"projectPath\": \"{project}\", \"id\"");
        ENTRY.replace("\"id\"", &more).replace("/a", folder)
    }

    #[test]
    fn an_installation_for_another_project_does_not_count() {
        let (here, there) = (for_project("project", "/here", "/new"), for_project("project", "/there", "/old"));
        assert_eq!(found(&format!("[{there}, {here}]")), Ok("/new".into()));
        assert_eq!(found(&format!("[{there}, {ENTRY}]")), Ok("/a".into()));
        assert!(found(&format!("[{there}]")).unwrap_err().contains("not installed"));
    }

    #[test]
    fn the_narrowest_scope_wins() {
        let (project, local) = (for_project("project", "/here", "/p"), for_project("local", "/here", "/l"));
        assert_eq!(found(&format!("[{ENTRY}, {project}]")), Ok("/p".into()));
        assert_eq!(found(&format!("[{local}, {project}, {ENTRY}]")), Ok("/l".into()));
    }

    #[test]
    fn only_a_worker_that_is_claude_is_asked_about_plugins() {
        let command = |c: &str| vec![c.to_string(), "-p".into()];
        assert_eq!(program(&command("/opt/claude")), "/opt/claude");
        assert_eq!(program(&command("sh")), "claude");
        assert_eq!(program(&[]), "claude");
    }

    #[test]
    fn a_program_that_gives_no_answer_is_stopped() {
        let dir = TempDir::new("hang").unwrap();
        let slow = dir.path().join("claude");
        fs::write(&slow, "#!/bin/sh\nsleep 60\n").unwrap();
        fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let start = Instant::now();
        let end = ask(slow.to_str().unwrap(), dir.path(), Duration::from_millis(200)).unwrap_err();
        assert!(end.contains("gave no answer") && start.elapsed() < Duration::from_secs(20), "{end}");
    }

    #[test]
    fn the_folder_of_the_enabled_plugin_counts() {
        assert_eq!(found(&format!("[{ENTRY}]")), Ok("/a".into()));
        assert_eq!(found(&format!("[{ENTRY}, {ENTRY}]")), Ok("/a".into()), "two scopes, one folder");
        let off = ENTRY.replace("true", "false").replace("/a", "/off");
        assert_eq!(found(&format!("[{off}, {ENTRY}]")), Ok("/a".into()));
        let local = ENTRY.replace("\"/a\"", "\"/a\", \"readFromFolder\": \"/local\"");
        assert_eq!(found(&format!("[{local}]")), Ok("/local".into()));
    }

    #[test]
    fn an_answer_that_names_no_single_folder_is_an_error_that_says_why() {
        let other = ENTRY.replace("@proof-driven-development", "@someone-else");
        let cases = [
            ("[]".to_string(), "not installed"),
            (format!("[{other}]"), "not installed"),
            (format!("[{}]", ENTRY.replace("true", "false")), "not enabled"),
            (format!("[{ENTRY}, {}]", ENTRY.replace("/a", "/b")), "installed twice"),
            (format!("[{}]", ENTRY.replace("enabled", "on")), "cannot read the answer"),
            (format!("[{}]", ENTRY.replace("installPath", "path")), "cannot read the answer"),
            ("{\"plugins\": []}".into(), "cannot read the answer"),
            ("Installed plugins:".into(), "cannot read the answer"),
        ];
        for (list, why) in cases {
            let end = found(&list).unwrap_err();
            assert!(end.contains(why), "{list}: {end}");
        }
    }
}
