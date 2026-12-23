//! The paths that a session changed, and whether the operation allows each one (proposal 0010, part 1).
//!
//! The core decides whether a path is allowed (`pdd_core::facts::decide::path_allowed`, PROVEN ON CODE). This module is
//! the I/O around it (SAMPLED ON CODE): it asks git for the changed paths and splits them into parts.

use pdd_core::facts::decide::{part_is_name, path_allowed, ExecAllowedOutput};
use std::path::Path;
use std::process::Command;

/// The modes of a tree entry that point somewhere else. The path check sees only the path of the entry.
const SYMLINK: &str = "120000";
const SUBMODULE: &str = "160000";

fn parts(path: &[u8]) -> Vec<Vec<u8>> {
    path.split(|b| *b == b'/').map(|p| p.to_vec()).collect()
}

/// The entries of `outputs`, as the core reads them: a final `/` marks a directory. An entry with a part that is not a
/// name, such as `./`, `/` or `a//b`, would allow nothing, so it is an error here, before a session starts.
pub fn allowed_outputs(entries: &[String]) -> Result<Vec<ExecAllowedOutput>, String> {
    entries
        .iter()
        .map(|entry| {
            let (path, directory) = match entry.strip_suffix('/') {
                Some(path) => (path, true),
                None => (entry.as_str(), false),
            };
            let path = parts(path.as_bytes());
            if !path.iter().all(part_is_name) {
                return Err(format!("the output '{entry}' does not name a file or a directory of the repository"));
            }
            Ok(if directory { ExecAllowedOutput::Directory(path) } else { ExecAllowedOutput::File(path) })
        })
        .collect()
}

/// Each change between the commits `base` and `candidate` that `outputs` does not allow, in plain words. `base` must be
/// the commit that the operation started from, not the start of its last attempt: a forbidden change of an earlier
/// attempt counts too.
///
/// Renames are not detected, so a rename is a delete and an add, and both paths are checked. Replacement refs are
/// ignored: a session can write them, and they would show git another content for `base`.
pub fn forbidden_changes(
    repo: &Path,
    base: &str,
    candidate: &str,
    outputs: &Vec<ExecAllowedOutput>,
) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["--no-replace-objects", "diff-tree", "-r", "-z", "--raw", "--no-renames", "--ignore-submodules=none"])
        .args([base, candidate, "--"])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git diff-tree: {e}"))?;
    if !out.status.success() {
        return Err(format!("git diff-tree: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let mut forbidden = Vec::new();
    let mut fields = out.stdout.split(|b| *b == 0);
    // Each change is two fields: ":<old mode> <new mode> <old hash> <new hash> <letter>", then the raw path.
    while let Some(info) = fields.next().filter(|f| !f.is_empty()) {
        let info = String::from_utf8_lossy(info).into_owned();
        let path = fields.next().ok_or("git diff-tree gives a change with no path")?;
        let mode = info.split(' ').nth(1).ok_or("git diff-tree gives a change with no mode")?;
        let shown = String::from_utf8_lossy(path);
        if mode == SYMLINK || mode == SUBMODULE {
            let what = if mode == SYMLINK { "a symbolic link" } else { "a submodule" };
            forbidden.push(format!("{shown} is {what}, and an operation may not add or change one"));
        } else if !path_allowed(&parts(path), outputs) {
            forbidden.push(format!("{shown} is not in the outputs of the operation"));
        }
    }
    Ok(forbidden)
}
