//! Whether each commit of a change is small enough to read (proposal 0021, section 8).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It counts the lines that a commit adds and removes. A moved file counts only
//! with the lines that differ. Not counted are merges, lock files, files in `.pdd/`, which `pdd update` writes, and the
//! commits of pdd itself: the task file limits those, and nobody can split them. The author of a commit is easy to
//! imitate, so this rule helps the reader and protects nothing.

use crate::git::git_bytes;
use std::path::Path;

const LOCK_FILES: [&str; 4] = ["package-lock.json", "npm-shrinkwrap.json", "pnpm-lock.yaml", "go.sum"];

pub(crate) struct Sizes {
    /// One line for each commit that is too large and gives no reason.
    pub too_large: Vec<String>,
    /// One note for each larger commit with its reason, so a person can disagree.
    pub with_a_reason: Vec<String>,
}

fn counts(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    !path.starts_with(".pdd/") && !name.ends_with(".lock") && !LOCK_FILES.contains(&name)
}

/// The lines in the output of `git log --numstat -z` for one commit. A moved file has an empty name, and then its two names.
fn lines(numbers: &str) -> u64 {
    let mut parts = numbers.split('\0').map(|p| p.trim_start_matches('\n'));
    let mut sum = 0;
    while let Some(part) = parts.next() {
        let mut fields = part.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (fields.next(), fields.next(), fields.next()) else { continue };
        let path = if path.is_empty() { parts.next().and(parts.next()).unwrap_or_default() } else { path };
        if counts(path) {
            // git writes `-` for a file that is no text.
            sum += added.parse::<u64>().unwrap_or(0) + removed.parse::<u64>().unwrap_or(0);
        }
    }
    sum
}

/// Look at each commit after `from`, up to `to`.
pub(crate) fn check(repo: &Path, from: &str, to: &str, most: u32) -> Result<Sizes, String> {
    let format = "--format=%x1e%h%x1f%ae%x1f%s%x1f%(trailers:key=Large-Commit,valueonly,unfold,separator=%x20)%x1f";
    let range = format!("{from}..{to}");
    let out =
        git_bytes(repo, &["log", "--no-merges", "--no-show-signature", "-M", "--numstat", "-z", format, &range, "--"])?;
    let mut sizes = Sizes { too_large: vec![], with_a_reason: vec![] };
    for commit in String::from_utf8_lossy(&out).split('\x1e').skip(1) {
        let fields: Vec<&str> = commit.splitn(5, '\x1f').collect();
        let [hash, author, title, reason, numbers] = fields[..] else {
            return Err("git log printed something else than asked".into());
        };
        let size = lines(numbers);
        if size <= u64::from(most) || author == "pdd@invalid" {
            continue;
        }
        if reason.trim().is_empty() {
            sizes.too_large.push(format!(
                "{hash} \"{title}\" changes {size} lines, and the most is {most}. Split it, or end its message with the line `Large-Commit: <reason>`"
            ));
        } else {
            sizes.with_a_reason.push(format!("The commit {hash} changes {size} lines. Its reason: {}", reason.trim()));
        }
    }
    Ok(sizes)
}
