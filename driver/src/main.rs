//! The `pdd` command.
//!
//! - `pdd check [REPO]`: read and check the configuration, and print the plan and the retry budget of every kind as
//!   JSON.
//! - `pdd run OPERATION [REPO]`: run the operation of `plan/operations/OPERATION.toml` through the verified core until it is Done, Blocked or
//!   Cancelled (proposal 0009, the first slice), and print how it ended as JSON.
//! - `pdd answer FILE [REPO]`: hand the owner's answer to the blocked operation that FILE names (proposal 0010, part 5).
//!
//! Exit code 0 when the check passes, the operation is Done or the answer settles the block, 1 when the driver must stop or the operation is
//! Blocked or Cancelled, 2 on a usage error, 3 when the operation is Done and nobody reviewed the change.

use pdd_driver::answer::{read_answer, OwnerRules};
use pdd_driver::operation::{answer_operation, run_operation, AnswerEnd, RunEnd, Settings};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: pdd check [REPO] | pdd run OPERATION [REPO] | pdd answer FILE [REPO]";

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

fn run(repo: &Path, operation: &str) -> ExitCode {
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
        model: worker.command.first().cloned().unwrap_or_default(),
    };
    let (json, code) = match run_operation(repo, &config, operation, &settings) {
        Ok(RunEnd::Done { commit, no_reviewer: None }) => {
            (serde_json::json!({ "end": "done", "commit": commit, "next": "read this commit and merge it" }), 0)
        }
        Ok(RunEnd::Done { commit, no_reviewer: Some(why) }) => {
            let warning = format!("NOBODY REVIEWED THIS CHANGE: {why}");
            (serde_json::json!({ "end": "done", "commit": commit, "warning": warning, "next": "review this commit yourself" }), 3)
        }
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

fn answer(repo: &Path, file: &Path) -> ExitCode {
    let read = pdd_driver::config::load(repo).and_then(|c| Ok((c, read_answer(file)?)));
    let (config, answer) = match read {
        Ok(both) => both,
        Err(problems) => {
            println!("{}", serde_json::json!({ "answer": "not read", "problems": problems }));
            return ExitCode::from(1);
        }
    };
    let (json, code) = match answer_operation(repo, &OwnerRules::read(&config.project), &answer) {
        Ok(AnswerEnd::Applied { ignored }) => {
            let warnings: Vec<String> = ignored
                .iter()
                .map(|n| format!("the block has no finding {n}: the decision for it was ignored"))
                .collect();
            let next = format!("pdd run {}", answer.operation);
            (serde_json::json!({ "answer": "applied", "warnings": warnings, "next": next }), 0)
        }
        Ok(AnswerEnd::NotValid(mistakes)) => {
            (serde_json::json!({ "answer": "not valid, nothing changed", "mistakes": mistakes }), 1)
        }
        Ok(AnswerEnd::Old) => {
            (serde_json::json!({ "answer": "for an older block, nothing changed", "block": answer.block }), 1)
        }
        Err(reason) => (serde_json::json!({ "answer": "error", "reason": reason }), 1),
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
        ["run", op] => run(Path::new("."), op),
        ["run", op, repo] => run(&PathBuf::from(repo), op),
        ["answer", file] => answer(Path::new("."), Path::new(file)),
        ["answer", file, repo] => answer(&PathBuf::from(repo), Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
