//! Where the driver finds the agent files, and what a session gets (proposal 0012, part 1).
//!
//! A shell script with the name `claude` stands for Claude Code: it answers `plugin list --json` with a file that the test
//! writes, and it does each session like the stub of `plan.rs`.

use pdd_driver::config::load;
use pdd_driver::operation::{load_record, RunEnd, Settings};
use pdd_driver::receipts::{hex, read_log, sha256};
use pdd_driver::run::{run_plan, PlanEnd};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const RESULT_SCHEMA: &str = include_str!("../../.pdd/schemas/result.schema.json");

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
    let out = Command::new("git").args(who).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A new project with one operation and one gate. It has no agent file and no schema.
struct Project {
    root: PathBuf,
    repo: PathBuf,
}

fn project(test: &str, tables: &str) -> Project {
    let root = std::env::temp_dir().join(format!("pdd-agents-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let p = Project { repo: root.join("repo"), root };
    fs::create_dir_all(p.root.join("notes")).unwrap();
    let claude = p.root.join("claude");
    let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan/stub-claude.sh");
    fs::write(&claude, format!(
        "#!/bin/sh\nif [ \"$1 $2 $3\" = 'plugin list --json' ]; then exec cat {root}/list; fi\n\
         exec sh {} {root}/notes 'a=pass' \"$1\"\n",
        stub.display(), root = p.root.display(),
    )).unwrap();
    assert!(Command::new("chmod").arg("+x").arg(&claude).status().unwrap().success());
    p.write("pdd.toml", &format!("[budgets.retries]\ncode = 0\n[worker]\ncommand = [\"{}\"]\n{tables}", claude.display()));
    p.write(
        ".pdd/gates/no-no.toml",
        "name = \"no-no\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"if grep -qx no *.txt; then exit 1; fi\"]\ninputs = []\n\
         negative_controls = [\"says-no\"]\n",
    );
    p.write(".pdd/controls/no-no/says-no/x.txt", "no\n");
    p.write(
        "plan/operations/a.toml",
        "id = \"a\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"Write yes.\"\ninputs = []\noutputs = [\"a.txt\"]\n",
    );
    p.write(".gitignore", "plan/*\n!plan/operations/\n.pdd/work/\n");
    git(&p.repo, &["init", "-q"]);
    p.commit();
    p
}

impl Project {
    fn write(&self, path: &str, text: &str) {
        let path = self.repo.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn commit(&self) {
        git(&self.repo, &["add", "-A"]);
        git(&self.repo, &["commit", "-qm", "x"]);
    }

    /// Put a plugin in `dir`, below the root of the test.
    fn plugin(&self, dir: &str, version: &str) -> PathBuf {
        let dir = self.root.join(dir);
        fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
        fs::create_dir_all(dir.join("agents")).unwrap();
        let manifest = json!({ "name": "pdd", "version": version }).to_string();
        fs::write(dir.join(".claude-plugin/plugin.json"), manifest).unwrap();
        fs::write(dir.join("agents/implementer.md"), "The plugin says: implement.\n").unwrap();
        fs::write(dir.join("agents/reviewer.md"), "The plugin says: review.\n").unwrap();
        dir
    }

    /// What `claude plugin list --json` answers.
    fn install(&self, dir: &Path) {
        let entry = json!([{ "id": "pdd@proof-driven-development", "enabled": true, "installPath": dir }]);
        fs::write(self.root.join("list"), entry.to_string()).unwrap();
    }

    fn run(&self) -> Result<PlanEnd, String> {
        let config = load(&self.repo).unwrap();
        let s = Settings {
            worker_command: config.project.worker.command.clone(),
            worker_timeout: Duration::from_secs(20),
            gate_timeout: Duration::from_secs(20),
            model: "stub".into(),
        };
        run_plan(&self.repo, &config, &s)
    }

    /// Run, expect that the operation is Done, and return why nobody reviewed it.
    fn done(&self) -> Option<String> {
        match self.run().unwrap().operations.pop().unwrap().1 {
            RunEnd::Done { no_reviewer, .. } => no_reviewer,
            end => panic!("{end:?}"),
        }
    }

    /// The error of a run that must start nothing.
    fn refused(&self) -> String {
        let why = self.run().unwrap_err();
        assert!(!self.root.join("notes/sessions").exists(), "no session starts");
        assert!(load_record(&self.repo, "a").unwrap().is_none(), "nothing is stored");
        why
    }

    /// The agent file that the worker session read.
    fn agent_file(&self) -> String {
        let work = load_record(&self.repo, "a").unwrap().unwrap().worktree.unwrap();
        fs::read_to_string(Path::new(&work).join(".pdd/agent.md")).unwrap()
    }

    fn log(&self) -> Vec<Value> {
        let log = read_log(&self.repo.join("plan/events.jsonl")).unwrap();
        log.entries.iter().map(|e| serde_json::from_slice(&e.content).unwrap()).collect()
    }
}

#[test]
fn a_new_project_gets_the_agent_files_of_the_installed_plugin_and_a_review() {
    let p = project("installed", "");
    p.install(&p.plugin("cache", "0.1.7"));
    assert_eq!(p.done(), None, "a reviewer read the change");
    assert_eq!(p.agent_file(), "The plugin says: implement.\n");
    let record = load_record(&p.repo, "a").unwrap().unwrap();
    let work = PathBuf::from(record.worktree.unwrap());
    assert_eq!(fs::read_to_string(work.join(".pdd/result-schema.json")).unwrap(), RESULT_SCHEMA);
    let changed = git(&p.repo, &["diff", "--name-only", &record.base.unwrap(), &record.last_commit.unwrap()]);
    assert_eq!(changed, "a.txt\n", "the change holds none of the driver's files");

    let log = p.log();
    let receipt = log.iter().find(|e| e["gate"] == "no-no").unwrap();
    assert_eq!(receipt["tool_versions"], json!(["pdd-plugin 0.1.7"]));
    assert_eq!(receipt["input_hashes"], json!([hex(&sha256(b"The plugin says: implement.\n"))]));
    let review = log.iter().find(|e| e["type"] == "review-start").unwrap();
    assert_eq!(review["agent"]["sha256"], json!(hex(&sha256(b"The plugin says: review.\n"))));
}

#[test]
fn a_plugin_directory_and_a_file_of_the_project_count_as_they_are_in_the_commit() {
    let p = project("directory", "[plugin]\ndirectory = \"tools/plugin\"\n");
    p.plugin("repo/tools/plugin", "0.1.0");
    p.commit();
    p.write("tools/plugin/agents/implementer.md", "Not committed.\n");
    assert_eq!(p.done(), None);
    assert_eq!(p.agent_file(), "The plugin says: implement.\n");

    let p = project("own", "[plugin]\ndirectory = \"tools/plugin\"\n");
    p.plugin("repo/tools/plugin", "0.1.0");
    p.write(".claude/agents/implementer.md", "The project says: implement.\n");
    p.commit();
    p.write(".claude/agents/implementer.md", "Not committed.\n");
    assert_eq!(p.done(), None);
    assert_eq!(p.agent_file(), "The project says: implement.\n");
    let log = p.log();
    assert_eq!(log.iter().find(|e| e["gate"] == "no-no").unwrap()["tool_versions"], json!([]));
}

#[test]
fn a_run_with_no_usable_plugin_starts_nothing_and_says_why() {
    let p = project("refused", "");
    assert!(p.refused().contains("plugin list --json' failed"));
    fs::write(p.root.join("list"), "[]").unwrap();
    assert!(p.refused().contains("not installed"));
    for version in ["0.0.9", "0.2.0", "1.0.0", "0.10.0"] {
        p.install(&p.plugin("cache", version));
        assert!(p.refused().contains(&format!("is pdd {version}, and this driver needs pdd 0.1.*")));
    }
    let dir = p.plugin("cache", "0.1.0");
    fs::write(dir.join(".claude-plugin/plugin.json"), "{\"name\": \"other\", \"version\": \"0.1.0\"}").unwrap();
    assert!(p.refused().contains("is other 0.1.0"));
    fs::remove_file(dir.join(".claude-plugin/plugin.json")).unwrap();
    assert!(p.refused().contains("has no .claude-plugin/plugin.json"));
    let dir = p.plugin("cache", "0.1.0");
    fs::write(dir.join("agents/reviewer.md"), "").unwrap();
    assert!(p.refused().contains("'reviewer' is empty"));
    fs::remove_file(dir.join("agents/reviewer.md")).unwrap();
    assert!(p.refused().contains("no agent file for the position 'reviewer': write .claude/agents/reviewer.md"));
}

#[test]
fn a_link_is_no_agent_file() {
    let p = project("link", "[plugin]\ndirectory = \"tools/plugin\"\n");
    p.plugin("repo/tools/plugin", "0.1.0");
    fs::remove_file(p.repo.join("tools/plugin/agents/implementer.md")).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", p.repo.join("tools/plugin/agents/implementer.md")).unwrap();
    p.commit();
    assert!(p.refused().contains("no agent file for the position 'implementer'"));
}

#[test]
fn with_the_reviewer_turned_off_its_file_is_not_needed() {
    let p = project("no-reviewer", "[review]\nreviewer = false\n");
    p.write(".claude/agents/implementer.md", "Implement.\n");
    p.commit();
    // There is no plugin, so a look for one would fail.
    assert!(p.done().unwrap().contains("pdd.toml turns the reviewer off"));
    // Nothing is left to do, so the next run needs no agent file at all.
    git(&p.repo, &["rm", "-q", ".claude/agents/implementer.md"]);
    p.commit();
    assert!(p.done().is_some());
}

/// CI runs this with the pinned Claude Code: `CLAUDE=/path/to/claude cargo test --test agent_files -- --ignored`. It needs
/// no sign-in, and it writes only below the directory of the test.
#[test]
#[ignore = "needs the program that CLAUDE names"]
fn the_driver_finds_the_plugin_that_the_real_claude_code_installed() {
    let claude = std::env::var("CLAUDE").expect("CLAUDE names the program");
    let p = project("real", "");
    let market = p.root.join("market");
    fs::create_dir_all(market.join(".claude-plugin")).unwrap();
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin");
    assert!(Command::new("cp").arg("-r").args([&plugin, &market.join("plugin")]).status().unwrap().success());
    let list = json!({
        "name": "proof-driven-development", "description": "x", "owner": { "name": "x" },
        "plugins": [{ "name": "pdd", "source": "./plugin", "description": "x" }],
    });
    fs::write(market.join(".claude-plugin/marketplace.json"), list.to_string()).unwrap();
    let run = |args: &[&str]| {
        let mut command = Command::new(&claude);
        let out = command.args(args).env("CLAUDE_CONFIG_DIR", p.root.join("config")).current_dir(&p.repo).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    };
    run(&["plugin", "marketplace", "add", market.to_str().unwrap()]);
    run(&["plugin", "install", "pdd@proof-driven-development"]);
    fs::write(p.root.join("list"), run(&["plugin", "list", "--json"])).unwrap();
    assert_eq!(p.done(), None);
    assert_eq!(p.agent_file(), fs::read_to_string(plugin.join("agents/implementer.md")).unwrap());
}
