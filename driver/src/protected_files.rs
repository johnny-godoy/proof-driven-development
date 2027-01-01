//! What changed since the last approval of the owner in the files that decide what counts as checked (proposal 0020, part 5 of the
//! report).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). A changed gate or control can let wrong work pass, and no other check
//! sees that. So the page of an approval lists each one. The files are `pdd.toml`, `trusted.toml`, all of `.pdd/`, the CI files
//! of GitHub and GitLab, each script that a gate command names, a statement that was there before, and the paths of `[protected]` in `pdd.toml`. A
//! script that such a script starts is not found.

use crate::config::{lists, Config, GateFile};
use crate::gates::BASE;
use crate::git::{git_bytes, git_line};
use crate::operation::log_path;
use crate::receipts::log_contents;
use crate::unit_state::file_text;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The most files that the page names.
const MOST: usize = 20;

/// The commit of the base branch when the driver took the last approval of any unit.
fn last_approval(repo: &Path) -> Result<Option<String>, String> {
    let log = log_path(repo);
    if !log.exists() {
        return Ok(None);
    }
    let mut last = None;
    let mut of_unit: BTreeMap<String, String> = BTreeMap::new();
    for e in log_contents(&log).map_err(|p| format!("{}: {}", p.file, p.reason))? {
        let (Some(unit), Some(commit)) = (e["unit"].as_str(), e["state"]["yes_at"].as_str()) else { continue };
        // Each later entry of the unit repeats it.
        if of_unit.insert(unit.into(), commit.into()).as_deref() != Some(commit) {
            last = Some(commit.to_string());
        }
    }
    Ok(last)
}

/// The scripts of the repository that the gate commands name.
pub(crate) fn scripts(gates: &[GateFile]) -> Vec<&str> {
    let words = gates
        .iter()
        .flat_map(|g| &g.command)
        .flat_map(|a| a.split(|c: char| c.is_whitespace() || "'\";|&()<>".contains(c)));
    words.filter_map(|w| w.strip_prefix(BASE)?.strip_prefix('/')).collect()
}

/// The text of a statement without its status, which the driver changes itself. Only a person writes `reopened`, which ends an
/// approval, so that one stays.
fn without_status(text: Option<String>) -> Option<String> {
    text.map(|t| {
        t.lines().filter(|l| !l.starts_with("// pdd-status:") || l.contains("reopened")).collect::<Vec<_>>().join("\n")
    })
}

fn is_protected(repo: &Path, scripts: &[&str], path: &str, old: &str, new: &str) -> Result<bool, String> {
    if path.starts_with("statements/") {
        // The owner reads a new statement on a card.
        let before = file_text(repo, old, path)?;
        return Ok(before.is_some() && without_status(before) != without_status(file_text(repo, new, path)?));
    }
    Ok(matches!(path, "pdd.toml" | "trusted.toml")
        || path.starts_with(".pdd/")
        || path.starts_with(".github/workflows/")
        || path == ".gitlab-ci.yml"
        || path.starts_with(".gitlab/") && [".yml", ".yaml"].iter().any(|end| path.ends_with(end))
        || scripts.contains(&path))
}

/// The paths that the project protects itself, in its `pdd.toml` at this commit. A file with an error in it lists none.
fn own_paths(repo: &Path, commit: &str) -> Result<Vec<String>, String> {
    let text = file_text(repo, commit, "pdd.toml")?.unwrap_or_default();
    let file = text.parse::<toml::Table>().unwrap_or_default();
    let paths = file.get("protected").and_then(|p| p.get("paths")).and_then(|p| p.as_array());
    Ok(paths.into_iter().flatten().filter_map(|p| p.as_str().map(str::to_string)).collect())
}

/// Each of these files that differs between two commits.
pub(crate) fn changed_between(repo: &Path, config: &Config, old: &str, new: &str) -> Result<Vec<String>, String> {
    // Without renames, the old place of a moved file counts too.
    let out = git_bytes(repo, &["diff", "--name-only", "--no-renames", "-z", old, new])?;
    let scripts = scripts(&config.gates);
    // A change that takes a path off the list still shows what it did to that path.
    let own = [own_paths(repo, old)?, own_paths(repo, new)?, config.project.protected.paths.clone()].concat();
    let mut files = Vec::new();
    for path in String::from_utf8_lossy(&out).split('\0').filter(|p| !p.is_empty()) {
        if lists(&own, path) || is_protected(repo, &scripts, path, old, new)? {
            files.push(path.to_string());
        }
    }
    Ok(files)
}

/// What the page says about these files, up to the commit `head` of the base branch.
pub(crate) fn changed_since_the_last_approval(repo: &Path, config: &Config, head: &str) -> Result<Value, String> {
    let Some(old) = last_approval(repo)? else {
        let note = "This is the first approval that pdd knows, so there is nothing to compare with.";
        return Ok(json!({ "note": note, "files": [] }));
    };
    let day = git_line(repo, &["log", "-1", "--format=%cs", &old])?;
    let since = format!("since your last approval (commit {} of {day})", old.get(..10).unwrap_or(&old));
    let files = changed_between(repo, config, &old, head)?;
    let note = match files.len() {
        0 => format!("Nothing changed {since}."),
        1 => format!("One file changed {since}. After the name comes its last change."),
        n => format!("{n} files changed {since}. After each name comes its last change."),
    };
    let more = files.len().saturating_sub(MOST);
    let mut lines = Vec::new();
    for path in files.iter().take(MOST) {
        let range = format!("{old}..{head}");
        let why = git_line(repo, &["--literal-pathspecs", "log", "-1", "--format=%s", &range, "--", path])?;
        lines.push(if why.is_empty() { path.clone() } else { format!("{path}: {why}") });
    }
    if more > 0 {
        lines.push(format!("And {more} more. All of them: git diff --name-only {old} {head}"));
    }
    Ok(json!({ "note": note, "files": lines }))
}
