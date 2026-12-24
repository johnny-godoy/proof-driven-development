//! The `pdd` command.
//!
//! - `pdd check [REPO]`: read and check the configuration, and print the plan and the retry budget of every kind as
//!   JSON.
//! - `pdd run`: run every operation of `plan/operations/` that may start, at most `[pool] sessions` sessions at once,
//!   until nothing runs and nothing can start (proposal 0011). Print how each operation ended as JSON.
//! - `pdd run OPERATION [REPO]`: run one operation until it is Done, Blocked or Cancelled (proposal 0009), and print how
//!   it ended as JSON. An operation that has to wait does not start.
//! - `pdd answer FILE [REPO]`: hand the owner's answer to the blocked operation that FILE names (proposal 0010, part 5).
//! - `pdd cancel OPERATION...`: cancel the first operation, for ever. The others must be the unfinished operations that
//!   wait for it, which are cancelled too. When a name is missing, nothing changes and the command says what to type.
//! - `pdd reopen OPERATION... --why TEXT`: do an operation that is Done again. The others must be the operations behind it
//!   that have work, which they drop. It works like `cancel` when a name is missing. The next sessions read TEXT.
//!
//! Exit codes:
//! - 0: the check passes, the operation is Done or merged, the answer settles the block, or the cancel or the reopen
//!   is made. For the whole plan: no operation has a problem. Some may wait, for example for your merge.
//! - 1: the driver must stop, or an operation is Blocked. For one operation also: it is Cancelled or has to wait. For the
//!   whole plan also: operations wait for each other in a circle. For `cancel` and `reopen`: nothing changed, for example
//!   because the command must name more operations.
//! - 2: a usage error.
//! - 3: an operation is Done and nobody reviewed the change.

use pdd_driver::answer::{read_answer, OwnerRules};
use pdd_driver::cancel_and_reopen::{cancel, reopen, Change};
use pdd_driver::operation::{answer_operation, AnswerEnd, RunEnd, Settings};
use pdd_driver::run::{run_operation, run_plan, PlanEnd};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: pdd check [REPO] | pdd run | pdd run OPERATION [REPO] | pdd answer FILE [REPO] | \
                     pdd cancel OPERATION... | pdd reopen OPERATION... --why TEXT";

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

/// Print what a cancel or a reopen did, or what the owner must type to confirm it. `end` is the rest of that command.
fn change(verb: &str, end: &str, target: &str, made: Result<Change, String>) -> ExitCode {
    let (json, code) = match made {
        Ok(Change::Made(reach)) => {
            (json!({
                verb: "done", "reopened": reach.reopened, "start_over_from_the_base_branch": reach.start_over,
                "cancelled": reach.cancelled, "next": "pdd run",
            }), 0)
        }
        Ok(Change::MustName(reach)) => {
            let others = reach.reopened.iter().chain(&reach.cancelled).filter(|n| *n != target);
            let names = others.fold(target.to_string(), |all, n| format!("{all} {n}"));
            let reason = "this command changes exactly the operations listed here: a cancel is final, and an operation that \
                          starts over drops its unmerged work; name them all to confirm";
            (json!({
                verb: "nothing changed", "reason": reason, "would_reopen": reach.reopened,
                "would_start_over_from_the_base_branch": reach.start_over, "would_cancel": reach.cancelled,
                "next": format!("pdd {verb} {names}{end}"),
            }), 1)
        }
        Err(reason) => (json!({ verb: "error", "reason": reason }), 1),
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
        ["cancel", names @ ..] if !names.is_empty() => {
            let owned: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            change("cancel", "", names[0], cancel(Path::new("."), &owned))
        }
        ["reopen", names @ .., "--why", why] if !names.is_empty() => {
            let owned: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            // In quotes for the shell, so the owner can paste the command.
            let end = format!(" --why '{}'", why.replace('\'', r"'\''"));
            change("reopen", &end, names[0], reopen(Path::new("."), &owned, why))
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
