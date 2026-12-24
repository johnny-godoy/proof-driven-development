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
//! The first two come from the commit of the plan, not from the working tree. So a session cannot change the instructions
//! of its reviewer: only a commit of the owner on the base branch does.

use crate::config::Project;
use crate::git::git_bytes;
use crate::receipts::{hex, sha256};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) const REVIEWER: &str = "reviewer";
/// The plugin and its marketplace, so a plugin of someone else with the same short name does not count.
const PLUGIN: &str = "pdd@proof-driven-development";
/// The driver works with the plugin versions 0.1.*. Change it when a new driver needs new agent files.
const PLUGIN_SERIES: &str = "0.1.";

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

/// The agent files of one run, by position.
#[derive(Debug, Default)]
pub(crate) struct AgentFiles(BTreeMap<String, AgentFile>);

impl AgentFiles {
    pub(crate) fn get(&self, position: &str) -> Option<&AgentFile> {
        self.0.get(position)
    }

    /// Read the file of each of these positions, and of the reviewer unless `pdd.toml` turns it off. With no position there
    /// is no session, so nothing is read. An error stops the run before any session starts.
    pub(crate) fn read(
        repo: &Path,
        commit: &str,
        project: &Project,
        positions: impl Iterator<Item = String>,
    ) -> Result<AgentFiles, String> {
        let mut wanted: BTreeSet<String> = positions.collect();
        if !wanted.is_empty() && project.review.has_reviewer() {
            wanted.insert(REVIEWER.into());
        }
        let mut files = BTreeMap::new();
        let mut plugin = None;
        for position in wanted {
            let own = format!(".claude/agents/{position}.md");
            let (text, from) = if let Some(text) = in_commit(repo, commit, &own)? {
                (text, None)
            } else {
                if plugin.is_none() {
                    plugin = Some(Plugin::find(repo, commit, project)?);
                }
                let plugin = plugin.as_ref().ok_or("no plugin")?;
                let text = plugin.file(repo, commit, &format!("agents/{position}.md"))?;
                let missing = || format!("{} has no agent file for the position '{position}': write {own}", plugin.name());
                (text.ok_or_else(missing)?, Some(plugin.name()))
            };
            if text.is_empty() {
                return Err(format!("the agent file of the position '{position}' is empty"));
            }
            let used = AgentUsed { plugin: from, sha256: hex(&sha256(&text)) };
            files.insert(position, AgentFile { text, used });
        }
        Ok(AgentFiles(files))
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
    fn find(repo: &Path, commit: &str, project: &Project) -> Result<Plugin, String> {
        let place = match &project.plugin.directory {
            Some(dir) => Place::InCommit(dir.trim_end_matches('/').into()),
            None => Place::Installed(installed(repo, &project.worker.command)?),
        };
        let mut plugin = Plugin { place, version: String::new() };
        let manifest = ".claude-plugin/plugin.json";
        let text = plugin.file(repo, commit, manifest)?.ok_or_else(|| format!("{} has no {manifest}", plugin.place()))?;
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

/// Ask Claude Code where the plugin is. The worker command names the program when that is a `claude`.
fn installed(repo: &Path, worker: &[String]) -> Result<PathBuf, String> {
    let is_claude = |c: &&String| Path::new(c.as_str()).file_name().is_some_and(|n| n == "claude");
    let claude = worker.first().filter(is_claude).map_or("claude", String::as_str);
    let run = Command::new(claude).args(["plugin", "list", "--json"]).current_dir(repo).stdin(Stdio::null()).output();
    let out = run.map_err(|e| format!("cannot run '{claude} plugin list --json' to find the plugin pdd: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("'{claude} plugin list --json' failed, so the plugin pdd is not found: {}", why.trim()));
    }
    place_in_list(&out.stdout)
}

/// Find the plugin in the answer of `claude plugin list --json`. The format is not documented as stable, so an answer that
/// the driver does not know is an error, never a guess.
fn place_in_list(answer: &[u8]) -> Result<PathBuf, String> {
    let unknown = |what: &str| format!("this driver cannot read the answer of 'claude plugin list --json': {what}");
    let list: Value = serde_json::from_slice(answer).map_err(|e| unknown(&e.to_string()))?;
    let list = list.as_array().ok_or_else(|| unknown("it is no list"))?;
    let ours: Vec<&Value> = list.iter().filter(|p| p["id"] == PLUGIN).collect();
    if ours.is_empty() {
        return Err(format!(
            "the plugin pdd is not installed, and it has the agent files. Install {PLUGIN} in Claude Code, or name its \
             directory in pdd.toml: [plugin] directory = \"...\""
        ));
    }
    let mut places = BTreeSet::new();
    for p in ours {
        match p["enabled"].as_bool() {
            Some(true) => {}
            Some(false) => continue,
            None => return Err(unknown("an entry does not say whether it is enabled")),
        }
        // Claude Code loads a plugin of a marketplace on this computer from its own folder, not from the copy.
        let dir = p["readFromFolder"].as_str().or(p["installPath"].as_str());
        places.insert(PathBuf::from(dir.ok_or_else(|| unknown("an entry names no folder"))?));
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

    const ENTRY: &str = r#"{"id": "pdd@proof-driven-development", "version": "0.1.0", "enabled": true, "installPath": "/a"}"#;

    fn found(list: &str) -> Result<PathBuf, String> {
        place_in_list(list.as_bytes())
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
