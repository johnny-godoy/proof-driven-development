//! The `pdd` command.
//!
//! - `pdd check [REPO]`: read and check the configuration, and print the plan and the retry budget of every kind as
//!   JSON.
//! - `pdd run OPERATION KIND [REPO]`: run one operation through the verified core until it is Done, Blocked or
//!   Cancelled (proposal 0009, the first slice), and print how it ended as JSON.
//!
//! Exit code 0 when the check passes or the operation is Done, 1 when the driver must stop or the operation is
//! Blocked or Cancelled, 2 on a usage error.

use pdd_driver::operation::{run_operation, RunEnd, Settings};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: pdd check [REPO] | pdd run OPERATION KIND [REPO]";

fn check(repo: &Path) -> ExitCode {
    match pdd_driver::config::load(repo).and_then(|c| pdd_driver::start::check(&c)) {
        Ok(plans) => {
            println!("{}", serde_json::json!({ "start": "ok", "kinds": plans }));
            ExitCode::SUCCESS
        }
        Err(problems) => {
            println!("{}", serde_json::json!({ "start": "stop", "problems": problems }));
            ExitCode::from(1)
        }
    }
}

fn run(repo: &Path, operation: &str, kind: &str) -> ExitCode {
    let config = match pdd_driver::config::load(repo) {
        Ok(c) => c,
        Err(problems) => {
            println!("{}", serde_json::json!({ "start": "stop", "problems": problems }));
            return ExitCode::from(1);
        }
    };
    let worker = &config.project.worker;
    let settings = Settings {
        worker_command: worker.command.clone(),
        worker_timeout: Duration::from_secs(worker.timeout_seconds),
        gate_timeout: Duration::from_secs(worker.timeout_seconds),
        position: "implementer".into(),
        agent_file: "prompts/loop/implementer.md".into(),
        inputs: vec![],
        model: worker.command.first().cloned().unwrap_or_default(),
    };
    let (json, code) = match run_operation(repo, &config, operation, kind, &settings) {
        Ok(RunEnd::Done { worktree }) => (serde_json::json!({ "end": "done", "worktree": worktree }), 0),
        Ok(RunEnd::Blocked { phase }) => {
            (serde_json::json!({ "end": "blocked", "phase": phase, "pending": "plan/pending.jsonl" }), 1)
        }
        Ok(RunEnd::Cancelled) => (serde_json::json!({ "end": "cancelled" }), 1),
        Ok(RunEnd::Stopped(reason)) => (serde_json::json!({ "end": "stopped", "reason": reason }), 1),
        Err(reason) => (serde_json::json!({ "end": "error", "reason": reason }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["check"] => check(Path::new(".")),
        ["check", repo] => check(&PathBuf::from(repo)),
        ["run", op, kind] => run(Path::new("."), op, kind),
        ["run", op, kind, repo] => run(&PathBuf::from(repo), op, kind),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
