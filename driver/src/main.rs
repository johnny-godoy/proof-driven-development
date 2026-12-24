//! The `pdd` command.
//!
//! - `pdd check [REPO]`: read and check the configuration, and print the plan and the retry budget of every kind as
//!   JSON.
//! - `pdd run`: run every operation of `plan/operations/` that may start, at most `[pool] sessions` sessions at once,
//!   until nothing runs and nothing can start (proposal 0011). Print how each operation ended as JSON.
//! - `pdd run OPERATION [REPO]`: run one operation until it is Done, Blocked or Cancelled (proposal 0009), and print how
//!   it ended as JSON. An operation that has to wait does not start.
//! - `pdd answer FILE [REPO]`: hand the owner's answer to the blocked operation that FILE names (proposal 0010, part 5).
//!
//! Exit codes:
//! - 0: the check passes, the operation is Done or merged, or the answer settles the block. For the whole plan: no
//!   operation has a problem. Some may wait, for example for your merge.
//! - 1: the driver must stop, or an operation is Blocked. For one operation also: it is Cancelled or has to wait. For the
//!   whole plan also: operations wait for each other in a circle.
//! - 2: a usage error.
//! - 3: an operation is Done and nobody reviewed the change.

use pdd_driver::answer::{read_answer, OwnerRules};
use pdd_driver::operation::{answer_operation, AnswerEnd, RunEnd, Settings};
use pdd_driver::run::{run_operation, run_plan, PlanEnd};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: pdd check [REPO] | pdd run | pdd run OPERATION [REPO] | pdd answer FILE [REPO]";

fn check(repo: &Path) -> ExitCode {
    match pdd_driver::config::load(repo).and_then(|c| pdd_driver::start::check(&c)) {
        Ok(plans) => {
            println!("{}", json!({ "start": "ok", "kinds": plans }));
            ExitCode::SUCCESS
        }
        Err(problems) => {
            println!("{}", json!({ "start": "stop", "problems": problems }));
            ExitCode::from(1)
        }
    }
}

/// The end of one operation as JSON, and the exit code that it gives.
fn end_as_json(end: RunEnd) -> (Value, u8) {
    match end {
        RunEnd::Done { commit, no_reviewer: None } => {
            (json!({ "end": "done", "commit": commit, "next": "read this commit and merge it" }), 0)
        }
        RunEnd::Done { commit, no_reviewer: Some(why) } => {
            let warning = format!("NOBODY REVIEWED THIS CHANGE: {why}");
            (json!({ "end": "done", "commit": commit, "warning": warning, "next": "review this commit yourself" }), 3)
        }
        RunEnd::NoChange { no_reviewer } => {
            let next = "nothing to merge: the operation changed nothing";
            let mut json = json!({ "end": "done", "next": next });
            if let Some(why) = &no_reviewer {
                json["warning"] = format!("NOBODY REVIEWED THIS: {why}").into();
            }
            (json, if no_reviewer.is_some() { 3 } else { 0 })
        }
        RunEnd::Merged { commit } => (json!({ "end": "merged", "commit": commit }), 0),
        RunEnd::Blocked { phase } => (json!({ "end": "blocked", "phase": phase, "pending": "plan/pending.jsonl" }), 1),
        RunEnd::Waiting(waits) => (json!({ "end": "waiting", "waits": waits }), 1),
        RunEnd::Cancelled => (json!({ "end": "cancelled" }), 1),
        RunEnd::Stopped(reason) => (json!({ "end": "stopped", "reason": reason }), 1),
        RunEnd::Failed(reason) => (json!({ "end": "error", "reason": reason }), 1),
    }
}

/// The end of a run of the whole plan. An operation that waits, or that the owner cancelled, is no problem by itself.
fn plan_as_json(end: PlanEnd) -> (Value, u8) {
    let mut code = if end.circles.is_empty() { 0 } else { 1 };
    let mut operations = Vec::new();
    for (name, end) in end.operations {
        let harmless = matches!(end, RunEnd::Waiting(_) | RunEnd::Cancelled);
        let (mut json, its) = end_as_json(end);
        json["operation"] = name.into();
        operations.push(json);
        // 1 (a problem) counts more than 3 (nobody reviewed).
        code = match (code, if harmless { 0 } else { its }) {
            (1, _) | (_, 1) => 1,
            (a, b) => a.max(b),
        };
    }
    (json!({ "end": "plan", "operations": operations, "wait_for_each_other": end.circles }), code)
}

fn run(repo: &Path, operation: Option<&str>) -> ExitCode {
    let config = match pdd_driver::config::load(repo) {
        Ok(c) => c,
        Err(problems) => {
            println!("{}", json!({ "start": "stop", "problems": problems }));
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
    let end = match operation {
        Some(name) => run_operation(repo, &config, name, &settings).map(end_as_json),
        None => run_plan(repo, &config, &settings).map(plan_as_json),
    };
    let (json, code) = end.unwrap_or_else(|reason| (json!({ "end": "error", "reason": reason }), 1));
    println!("{json}");
    ExitCode::from(code)
}

fn answer(repo: &Path, file: &Path) -> ExitCode {
    let read = pdd_driver::config::load(repo).and_then(|c| Ok((c, read_answer(file)?)));
    let (config, answer) = match read {
        Ok(both) => both,
        Err(problems) => {
            println!("{}", json!({ "answer": "not read", "problems": problems }));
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
            (json!({ "answer": "applied", "warnings": warnings, "next": next }), 0)
        }
        Ok(AnswerEnd::NotValid(mistakes)) => {
            (json!({ "answer": "not valid, nothing changed", "mistakes": mistakes }), 1)
        }
        Ok(AnswerEnd::Old) => {
            (json!({ "answer": "for an older block, nothing changed", "block": answer.block }), 1)
        }
        Err(reason) => (json!({ "answer": "error", "reason": reason }), 1),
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
        ["run"] => run(Path::new("."), None),
        ["run", op] => run(Path::new("."), Some(op)),
        ["run", op, repo] => run(&PathBuf::from(repo), Some(op)),
        ["answer", file] => answer(Path::new("."), Path::new(file)),
        ["answer", file, repo] => answer(&PathBuf::from(repo), Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
