//! Every git command of the driver starts here.
//!
//! A session shares the repository's git directory, so it can write replacement refs (`git replace`), which make git
//! show another content for a commit or a file. The driver ignores them in every command, so a hash that the driver
//! stored always names the content that the hash was made from.

use std::path::Path;
use std::process::{Command, Stdio};

/// A git command in `dir`, with no replacement refs, no hooks, no file system monitor, and no cleanup in the background,
/// which would change shared files while a session runs.
pub(crate) fn git(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"])
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .current_dir(dir)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stdin(Stdio::null());
    command
}

/// The output of a git command that must succeed, as raw bytes.
pub(crate) fn git_bytes(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = git(dir).args(args).output().map_err(|e| format!("git {args:?}: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// The first line that a git command prints.
pub(crate) fn git_line(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = git_bytes(dir, args)?;
    Ok(String::from_utf8_lossy(&out).lines().next().unwrap_or_default().to_string())
}

/// The type of the entry that `commit` has at `path` ("blob", "tree" or "commit" for a submodule), or `None` when it has
/// nothing there.
pub(crate) fn entry_type(repo: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    // "<mode> <type> <hash>\t<path>"
    let out = git_bytes(repo, &["--literal-pathspecs", "ls-tree", "-z", commit, "--", path])?;
    Ok(String::from_utf8_lossy(&out).split(' ').nth(1).map(str::to_string))
}
