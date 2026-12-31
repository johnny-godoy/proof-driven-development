//! The files that `pdd init` writes into a repository, beside the gate for its tests (proposal 0022).
//!
//! They are the files of the directory template/ of this repository, and the program carries them. So the files, the program and
//! the version that CI installs always belong together. This is I/O outside the verified core (SAMPLED ON CODE).

use crate::git::git;
use std::path::{Component, Path};

include!(concat!(env!("OUT_DIR"), "/template.rs"));

/// The system that runs the checks of a pull request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ci {
    GitHub,
    GitLab,
    #[default]
    None,
}

/// What the owner wants beside the gate for the tests.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    /// A crate that Verus verifies, the gates of its units, and the table of claims.
    pub proofs: bool,
    /// The paths whose changes a person can see. A change there needs evidence.
    pub visible: Vec<String>,
    /// Without it, pdd looks at the address of the repository.
    pub ci: Option<Ci>,
}

const CI_SETUP: &str = ".pdd/ci_setup.sh";
pub(crate) const GITLAB_CI: &str = ".gitlab-ci.yml";

fn is_wanted(path: &str, parts: &Parts, ci: Ci) -> bool {
    let visible = !parts.visible.is_empty();
    if path == CI_SETUP || path == ".pdd/tools/install_pdd.sh" {
        return ci != Ci::None;
    }
    if [".pdd/rules.md", ".pdd/repairs.toml"].contains(&path) {
        return true;
    }
    if path.starts_with(".github/") {
        return ci == Ci::GitHub && (visible || path != ".github/workflows/evidence.yml");
    }
    if path == ".pdd/tools/ci_progress.py" {
        return ci == Ci::GitHub;
    }
    if path == GITLAB_CI || path.starts_with(".gitlab/") {
        return ci == Ci::GitLab;
    }
    let shown = [".pdd/controls/shown/", ".pdd/tools/page_check/", "evidence/"].iter().any(|d| path.starts_with(d))
        || [".pdd/gates/shown.toml", ".pdd/tools/gate_shown.py", ".pdd/tools/evidence.py"].contains(&path);
    if shown {
        return visible;
    }
    parts.proofs || visible && [".pdd/tools/lib.py", ".pdd/tools/pins.toml"].contains(&path)
}

/// The list of what no check covers, and of the visible paths. The owner changes it later.
fn trusted(parts: &Parts) -> Option<String> {
    let mut text = String::new();
    if parts.proofs {
        text += "# The trusted base: every construct in verified code that a proof does not cover. Each entry needs a reason and your \
                 approval.\n#\n# [[allow]]\n# path = \"core/src/io.rs\"\n# kind = \"verifier::external_body\"\n\
                 # line = \"#[verifier::external_body]\"\n# reason = \"Reads a file; the boundary is tested, not proved.\"\n\nallow = []\n";
    }
    if !parts.visible.is_empty() {
        let paths = toml::Value::from(parts.visible.clone());
        text += if text.is_empty() { "" } else { "\n" };
        text += "# The paths where a change could be visible to a person. A change there says in a commit how it is shown. A path that \
                 ends\n# in \"/\" is a directory.\n";
        text += &format!("[shown]\npaths = {paths}\n");
    }
    (!text.is_empty()).then_some(text)
}

/// Each file that these parts need, with its content.
pub fn files(parts: &Parts, ci: Ci) -> Vec<(String, Vec<u8>)> {
    let from_template = FILES.iter().filter(|(path, _)| is_wanted(path, parts, ci));
    let mut all: Vec<_> = from_template.map(|(path, content)| (path.to_string(), content.to_vec())).collect();
    all.extend(trusted(parts).map(|text| ("trusted.toml".to_string(), text.into_bytes())));
    all
}

/// Whether the file is only a beginning, which the owner changes. When there is one, it is theirs.
pub(crate) fn is_a_beginning(path: &str) -> bool {
    path == CI_SETUP || path == "evidence/.gitignore" || path.starts_with("core/")
}

/// Whether the owner decides about the file from the first commit on, so an update never changes it.
pub(crate) fn is_of_the_owner(path: &str) -> bool {
    is_a_beginning(path) || ["Cargo.toml", "trusted.toml", GITLAB_CI].contains(&path)
}

/// A path of the project: no way out of it, and not in the directories of git and pdd.
pub(crate) fn valid_visible(path: &str) -> bool {
    let mut parts = Path::new(path).components();
    let normal = parts.clone().all(|c| matches!(c, Component::Normal(_)));
    let first = parts.next().map(|c| c.as_os_str().to_ascii_lowercase());
    normal && !path.contains(['\n', '\r', '*', '\\']) && first.is_some_and(|f| f != ".git" && f != ".pdd")
}

/// The computer that an address of git names, in small letters.
fn host(url: &str) -> Option<String> {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.split('/').next()?,
        // git@github.com:owner/name, and not a path such as /srv/git:x
        None => url.split_once(':').map(|(host, _)| host).filter(|h| !h.contains('/'))?,
    };
    let host = rest.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// The CI for the address of the repository: `origin`, or else any other one.
pub(crate) fn ci_of(repo: &Path) -> Ci {
    let out = git(repo).args(["config", "--get-regexp", r"^remote\..*\.url$"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut remotes: Vec<_> = text.lines().filter_map(|l| l.split_once(' ')).collect();
    remotes.sort_by_key(|(name, _)| *name != "remote.origin.url");
    match remotes.first().and_then(|(_, url)| host(url)) {
        Some(host) if host.split('.').any(|part| part == "github") => Ci::GitHub,
        Some(host) if host.split('.').any(|part| part == "gitlab") => Ci::GitLab,
        _ => Ci::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computer_is_found_in_each_kind_of_address() {
        for (url, want) in [
            ("https://github.com/a/b.git", Some("github.com")),
            ("https://user:secret@GitHub.com:443/a/b", Some("github.com")),
            ("git@github.com:a/b.git", Some("github.com")),
            ("ssh://git@gitlab.example.org:22/a/b", Some("gitlab.example.org")),
            ("/srv/git/github.com:x", None),
            ("../other", None),
        ] {
            assert_eq!(host(url).as_deref(), want, "{url}");
        }
    }

    #[test]
    fn ci_installs_the_version_of_this_program() {
        for file in [".github/workflows/pdd.yml", ".gitlab/pdd.yml"] {
            let (_, text) = FILES.iter().find(|(path, _)| *path == file).unwrap();
            let text = std::str::from_utf8(text).unwrap();
            let version = env!("CARGO_PKG_VERSION");
            assert!(text.contains(&format!("--tag v{version} pdd-driver")), "{file}");
            assert!(text.contains(&format!("install_pdd.sh {version} .pdd/programs.sha256")), "{file}");
        }
    }
}
