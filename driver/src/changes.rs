//! The paths that a session changed, and whether the operation allows each one (proposal 0010, part 1).
//!
//! The core decides whether a path is allowed (`pdd_core::facts::decide::path_allowed`, PROVEN ON CODE). This module is
//! the I/O around it (SAMPLED ON CODE): it asks git for the changed paths and splits them into parts.

use crate::git::{entry_type, git_bytes};
use pdd_core::facts::decide::{part_is_name, path_allowed, ExecAllowedOutput};
use std::path::Path;

fn parts(path: &[u8]) -> Vec<Vec<u8>> {
    path.split(|b| *b == b'/').map(|p| p.to_vec()).collect()
}

/// The parts of one entry of `inputs` or `outputs`. An entry with a part that is not a name, such as `./`, `/` or `a//b`,
/// is an error.
pub(crate) fn entry_parts(entry: &str) -> Result<Vec<Vec<u8>>, String> {
    let path = parts(entry.strip_suffix('/').unwrap_or(entry).as_bytes());
    if path.iter().all(part_is_name) {
        Ok(path)
    } else {
        Err(format!("the entry '{entry}' does not name a file or a directory of the repository"))
    }
}

/// The entries of `outputs`, as the core reads them. The commit `base`, where the operation starts, says whether an entry
/// is a directory (decision 0009). For a path that does not exist there, a final `/` says that it will be one.
///
/// An entry with a part that is not a name, such as `./`, `/` or `a//b`, would allow nothing, and an entry such as
/// `file.rs/` contradicts the repository. Both are errors here, before a session starts.
pub fn allowed_outputs(repo: &Path, base: &str, entries: &[String]) -> Result<Vec<ExecAllowedOutput>, String> {
    let mut outputs = Vec::new();
    for entry in entries {
        let name = entry.strip_suffix('/').unwrap_or(entry);
        let path = entry_parts(entry)?;
        let directory = match entry_type(repo, base, name)?.map(|kind| kind == "tree") {
            Some(false) if name != entry => {
                return Err(format!("the output '{entry}' ends in /, but {name} is not a directory"))
            }
            Some(directory) => directory,
            None => name != entry,
        };
        outputs.push(if directory { ExecAllowedOutput::Directory(path) } else { ExecAllowedOutput::File(path) });
    }
    Ok(outputs)
}

/// Each change between the commits `base` and `candidate` that `outputs` does not allow, in plain words. `base` must be
/// the commit that the operation started from, not the start of its last attempt: a forbidden change of an earlier
/// attempt counts too.
///
/// Renames are not detected, so a rename is a delete and an add, and both paths are checked. Replacement refs are
/// ignored: a session can write them, and they would show git another content for `base`. A symbolic link or a submodule
/// follows the same rule as a file: the check sees its own path, not where it points (decision 0009).
pub fn forbidden_changes(
    repo: &Path,
    base: &str,
    candidate: &str,
    outputs: &Vec<ExecAllowedOutput>,
) -> Result<Vec<String>, String> {
    let how = ["diff-tree", "-r", "-z", "--raw", "--no-renames", "--ignore-submodules=none", base, candidate, "--"];
    let out = git_bytes(repo, &how)?;
    let mut forbidden = Vec::new();
    let mut fields = out.split(|b| *b == 0);
    // Each change is two fields: ":<old mode> <new mode> <old hash> <new hash> <letter>", then the raw path.
    while fields.next().is_some_and(|info| !info.is_empty()) {
        let path = fields.next().ok_or("git diff-tree gives a change with no path")?;
        if !path_allowed(&parts(path), outputs) {
            forbidden.push(format!("{} is not in the outputs of the operation", String::from_utf8_lossy(path)));
        }
    }
    Ok(forbidden)
}
