//! The `pdd` command.
//!
//! - `pdd init --test COMMAND --broken FILE --as PATH --says TEXT [--time-zone NAME] [--ci github|gitlab|none] [--proofs]
//!   [--visible PATH]...`: prepare the project in this directory (proposals 0012 and 0022). COMMAND runs its tests. With FILE at
//!   PATH they must fail and print TEXT. It tries both, writes only files that do not exist, and prints what it did as JSON. It
//!   also writes the files for CI, for proofs, and for the evidence of a change under a visible PATH.
//! - `pdd update`: bring the files of this version of pdd into the project in this directory, and keep the changes of the owner
//!   (proposal 0022). It starts only when every change is in a commit. Print what it did as JSON.
//! - `pdd --version`: print the version, for example "pdd 0.1.0". The plugin and this program must fit.
//! - `pdd check [REPO]`: read and check the configuration and the plan. Print as JSON the gates and the retry budget of every
//!   kind, and the operations in an order in which they can run. It reads the operation files from the last commit, as `pdd run`
//!   does, and finds these mistakes with the same code: a wait that cannot end, a kind that no gate or budget names, a kind
//!   that changed after the operation ran, and a path that is not allowed. A repository without a commit has no operations yet.
//!   This command writes nothing. `pdd run` can still stop for other reasons before a session starts. For example, `pdd check`
//!   does not check whether each `position` has an agent file, whether someone changed the log `plan/events.jsonl`, the unit
//!   files, whether each gate is in the commit, whether an operation waits for a Cancelled one, or whether the file of a
//!   started operation left the plan.
//! - `pdd run`: run every operation of `plan/operations/` that may start, at most `[pool] sessions` sessions at once,
//!   until nothing runs and nothing can start (proposal 0011). Print how each operation ended as JSON.
//! - `pdd run OPERATION [REPO]`: run one operation until it is Done, Blocked or Cancelled (proposal 0009), and print how
//!   it ended as JSON. An operation that has to wait does not start.
//! - `pdd run UNIT [REPO]`: run the steps of the unit of `plan/units/UNIT.toml`, until it waits for the owner (proposal
//!   0014). `pdd run` does this for every unit too.
//! - `pdd answer FILE [REPO]`: hand the owner's answer to the blocked operation that FILE names (proposal 0010, part 5).
//! - `pdd questions [DIRECTORY]`: write one page with everything that waits for the owner, the question that stops the most
//!   work first, to a new directory outside the repository (proposal 0014, section 7). Print its path as JSON.
//! - `pdd questions --take FILE`: read the text that the owner copied from that page, and hand in each answer.
//! - `pdd claims [REPO]`: print the table of claims, with the strength of the evidence for each one (proposal 0020). It runs
//!   the command of the gate `claims` on the files as they are now, so it shows a new claim before a commit.
//! - `pdd ci --base REV [REPO]`: run the gates of the project on the last commit, and leave out what cannot change against REV
//!   (proposal 0021, section 3). Print one table. The gates come from REV.
//! - `pdd pull-request NAME`: write the title and the text of a pull request for the finished task or the unit NAME (proposal
//!   0021, section 5). The text goes to a new file outside the repository. Print its path and the branch to push as JSON.
//! - `pdd plan [DIRECTORY]`: write a page with a picture of the whole plan, to a new directory outside the repository. Print its
//!   path and how much is done as JSON.
//! - `pdd handouts [--wait SECONDS]`: print the cloud sessions that somebody must start or stop for the run in this directory, and
//!   wait for one (proposal 0024). `--started NAME SESSION` and `--stopped NAME` record that it was done.
//! - `pdd plan --near ID...`: print the part of the plan around these steps, tasks or units, as Markdown for a pull request.
//! - `pdd decide UNIT --text N approve`: the owner read text N of the statements, and each one is right. It counts when their
//!   branch is merged too. `more-rounds` allows all attack rounds again. `change-statements`, `change-spec` and `redo-code`
//!   send the unit back, and need `--why TEXT`. The run that is going on takes the decision, or the next one.
//! - `pdd interview FILE`: make the page of one round of an interview (proposal 0014, section 6), beside FILE, which is outside
//!   the repository.
//! - `pdd interview --check UNIT`: check the requirements, the glossary and the unit file that an interview wrote.
//! - `pdd cancel OPERATION...`: cancel the first operation, for ever. The others must be the unfinished operations that
//!   wait for it, which are cancelled too. When a name is missing, nothing changes and the command says what to type.
//! - `pdd reopen OPERATION... --why TEXT`: do an operation that is Done again. The others must be the operations behind it
//!   that have work, which they drop. It works like `cancel` when a name is missing. The next sessions read TEXT.
//!
//! Exit codes:
//! - 0: the check passes, the operation is Done or merged, the answer settles the block, or the cancel or the reopen
//!   is made. For the whole plan: no operation has a problem. Some may wait, for example for your merge.
//!   For `questions`: the page is written, there is no question, or each answer was taken.
//!   For `claims`: the table is right. For `pull-request`: the text is written. For `ci`: each gate that ran passed.
//!   For `init` and `update`: the project is ready, though a file that exists may need the lines that it prints.
//! - 1: the driver must stop, or an operation is Blocked. For one operation also: it is Cancelled or has to wait. For the
//!   whole plan also: operations wait for each other in a circle. For `init` and `update`: the project is not ready. For `claims`: the table names something that
//!   is not there, or there is no table. For `ci`: a gate did not pass. For `pull-request`: there is nothing to open. For `cancel` and `reopen`: nothing changed, for example
//!   because the command must name more operations.
//! - 2: a usage error.
//! - 3: an operation is Done and nobody reviewed the change.

use pdd_driver::answer::{read_answer, Answer, OwnerRules};
use pdd_driver::cancel_and_reopen::{cancel, reopen, Change};
use pdd_driver::config::{Config, Problem};
use pdd_driver::gates::BASE;
use pdd_driver::init::{init, Refused, Wanted};
use pdd_driver::interview::{check_files, make_round, Round};
use pdd_driver::operation::{answer_operation, AnswerEnd, RunEnd, Settings};
use pdd_driver::questions::{read_answers, waiting};
use pdd_driver::run::{
    has_no_commit_yet, problems_of_operations, problems_of_unread_plan, run_operation, run_plan, run_unit,
    OpenApproval, PlanEnd, UnitEnd,
};
use pdd_driver::start::KindPlan;
use pdd_driver::template::{Ci, Parts};
use pdd_driver::unit_decision::{leave_decision, UnitDecision, Wish};
use pdd_driver::update::update;
use pdd_driver::waits::read_plan;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: pdd init --test COMMAND --broken FILE --as PATH --says TEXT [--time-zone NAME] \
                     [--ci github|gitlab|none] [--proofs] [--visible PATH]... | pdd update | \
                     pdd check [REPO] | pdd run | pdd run OPERATION-OR-UNIT [REPO] | pdd answer FILE [REPO] | \
                     pdd decide UNIT --text N approve|more-rounds | \
                     pdd decide UNIT --text N change-statements|change-spec|redo-code --why TEXT | \
                     pdd questions [NEW-DIRECTORY] | pdd questions --take FILE | \
                     pdd interview FILE | pdd interview --check UNIT | pdd claims [REPO] | \
                     pdd ci --base REV [REPO] | pdd pull-request NAME | \
                     pdd plan [NEW-DIRECTORY] | pdd plan --near ID... | pdd handouts [--wait SECONDS] | \
                     pdd handouts --started NAME SESSION | pdd handouts --stopped NAME | \
                     pdd cancel OPERATION... | pdd reopen OPERATION... --why TEXT | pdd --version";

/// Check the configuration and the plan. The problems of both are printed together, so one does not hide the other.
fn check(repo: &Path) -> ExitCode {
    let kinds = pdd_driver::config::load(repo).and_then(|c| pdd_driver::start::check(&c));
    let plan = ids_of_plan(repo, kinds.as_deref().ok());
    match (kinds, plan) {
        (Ok(kinds), Ok(ids)) => {
            println!("{}", json!({ "start": "ok", "kinds": kinds, "plan": ids }));
            ExitCode::SUCCESS
        }
        (kinds, plan) => {
            let problems: Vec<Problem> = kinds.err().into_iter().chain(plan.err()).flatten().collect();
            println!("{}", json!({ "start": "stop", "problems": problems }));
            ExitCode::from(1)
        }
    }
}

/// What the session that leads a run does next, when the sessions run in the cloud.
fn handouts(options: &[&str]) -> Option<ExitCode> {
    use pdd_driver::cloud::{next, started, stopped};
    let repo = Path::new(".");
    let wait = |seconds: u64| next(repo, Duration::from_secs(seconds)).map(|n| json!(n));
    let said = match options {
        [] => wait(0),
        ["--wait", seconds] => wait(seconds.parse().ok()?),
        ["--started", name, session] => started(repo, name, session).map(|()| json!({ "started": name })),
        ["--stopped", name] => stopped(repo, name).map(|()| json!({ "stopped": name })),
        _ => return None,
    };
    let (json, code) = said.map_or_else(|why| (json!({ "handouts": "error", "reason": why }), 1), |json| (json, 0));
    println!("{json}");
    Some(ExitCode::from(code))
}

/// The ids of the operations in an order in which they can run, or the problems of the plan. `kinds` is `None` when the
/// configuration has a problem, and then nothing looks for a kind that no gate or budget names. These are not always all
/// problems. When the plan cannot be read or has no order, for example because two operations wait for each other, or when a
/// record or the log cannot be read, wrong kinds and paths do not show. They show after that problem is solved.
fn ids_of_plan(repo: &Path, kinds: Option<&[KindPlan]>) -> Result<Vec<String>, Vec<Problem>> {
    if has_no_commit_yet(repo).map_err(|reason| vec![Problem { file: ".".into(), reason }])? {
        return Ok(Vec::new());
    }
    let plan = read_plan(repo).map_err(|reason| problems_of_unread_plan(repo, reason))?;
    let problems = problems_of_operations(repo, &plan, kinds);
    if problems.is_empty() {
        Ok(plan.operations.into_iter().map(|o| o.id).collect())
    } else {
        Err(problems)
    }
}

/// Print the table of claims. The command writes to the terminal itself, because a table has no limit on its length.
fn claims(repo: &Path) -> ExitCode {
    let stop = |problems: Value| {
        println!("{}", json!({ "claims": "stop", "problems": problems }));
        ExitCode::from(1)
    };
    let config = match pdd_driver::config::load(repo) {
        Ok(c) => c,
        Err(problems) => return stop(json!(problems)),
    };
    let Some(gate) = config.gates.iter().find(|g| g.name == "claims") else {
        return stop(json!([
            "this project has no gate `claims`, so nothing knows its claims: add .pdd/gates/claims.toml"
        ]));
    };
    let here = match repo.canonicalize() {
        Ok(path) => path,
        Err(e) => return stop(json!([format!("{}: {e}", repo.display())])),
    };
    let command: Vec<String> = gate.command.iter().map(|a| a.replace(BASE, &here.display().to_string())).collect();
    match std::process::Command::new(&command[0]).args(&command[1..]).current_dir(&here).status().map(|s| s.code()) {
        Ok(Some(0)) => ExitCode::SUCCESS,
        Ok(Some(1)) => ExitCode::from(1),
        Ok(code) => stop(json!([format!("the gate `claims` gave no result ({code:?})")])),
        Err(e) => stop(json!([format!("{}: {e}", command[0])])),
    }
}

fn ci(repo: &Path, base: &str) -> ExitCode {
    match pdd_driver::ci::check_change(repo, base) {
        Ok(checked) => {
            print!("{}", pdd_driver::ci::as_markdown(&checked));
            ExitCode::from(if checked.passed { 0 } else { 1 })
        }
        Err(reason) => {
            println!("This change was not checked: {reason}");
            ExitCode::from(1)
        }
    }
}

fn pull_request(repo: &Path, name: &str) -> ExitCode {
    use pdd_driver::pull_request::{as_json, pull_request};
    let write = |config: Config| -> Result<Value, String> {
        let made = pull_request(repo, &config, name)?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let directory = std::env::temp_dir().join(format!("pdd-pull-request-{nanos}"));
        std::fs::create_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        let file = directory.join("text.md");
        std::fs::write(&file, &made.text).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(as_json(&made, &file))
    };
    let (json, code) = match pdd_driver::config::load(repo).map(write) {
        Ok(Ok(json)) => (json, 0),
        Ok(Err(reason)) => (json!({ "pull_request": "nothing to open", "reason": reason }), 1),
        Err(problems) => (json!({ "pull_request": "error", "problems": problems }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

/// Draw the whole plan on a page.
fn plan(repo: &Path, config: &Config, directory: Option<&Path>) -> Result<(Value, u8), String> {
    use pdd_driver::plan_picture::{picture, State};
    let all = picture(repo, config)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let page = all.write_page(repo, directory.unwrap_or(&std::env::temp_dir().join(format!("pdd-plan-{nanos}"))))?;
    Ok((
        json!({
            "plan": all.title, "page": page, "done": all.count(State::Done), "in_work": all.count(State::Now),
            "waits_for_you": all.count(State::You), "can_start": all.count(State::Next), "waits": all.count(State::Waits),
        }),
        0,
    ))
}

/// Print the part of the plan around some of its boxes.
fn plan_near(repo: &Path, ids: &[&str]) -> ExitCode {
    let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    let config = pdd_driver::config::load(repo)
        .map_err(|p| p.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "));
    match config.and_then(|c| pdd_driver::plan_picture::picture(repo, &c)).and_then(|p| p.near(&ids)) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("{reason}");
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
        RunEnd::Part { of, commit } => {
            (json!({ "end": "part", "of": of, "commit": commit, "next": format!("nothing: it comes with {of}") }), 0)
        }
        RunEnd::Merged { commit } => (json!({ "end": "merged", "commit": commit }), 0),
        RunEnd::Blocked { phase } => (json!({ "end": "blocked", "phase": phase, "pending": "plan/pending.jsonl" }), 1),
        RunEnd::Waiting(waits) => (json!({ "end": "waiting", "waits": waits }), 1),
        RunEnd::Cancelled => (json!({ "end": "cancelled" }), 1),
        RunEnd::Stopped(reason) => (json!({ "end": "stopped", "reason": reason }), 1),
        RunEnd::Failed(reason) => (json!({ "end": "error", "reason": reason }), 1),
    }
}

/// The statements that wait for the owner, with what is missing.
fn approval_as_json(unit: &str, open: &OpenApproval) -> Value {
    let OpenApproval { text, branch, said_yes, merged } = open;
    let say = format!("pdd decide {unit} --text {text} approve");
    let next = match (said_yes, merged) {
        (false, false) => {
            format!("read the statements on {branch}; when they are right, merge that branch and type: {say}")
        }
        (true, _) => format!("merge {branch} into your branch"),
        (false, true) => format!("the statements are merged; when they are right, type: {say}"),
    };
    json!({ "text": text, "branch": branch, "next": next })
}

/// The end of the work on one unit, with what the owner does next.
fn unit_as_json(unit: &str, end: UnitEnd) -> (Value, u8) {
    let warn = |mut json: Value, not_reviewed: Vec<String>| {
        if !not_reviewed.is_empty() {
            json["warning"] = format!("NOBODY REVIEWED THIS: {}", not_reviewed.join("; ")).into();
        }
        (json, if not_reviewed.is_empty() { 0 } else { 3 })
    };
    match end {
        UnitEnd::WaitForApproval { not_reviewed } => warn(json!({ "end": "waits for your approval" }), not_reviewed),
        UnitEnd::AskAfterLastRound { text, survivors } => {
            let choices = Wish::ALL.into_iter().filter(|w| !matches!(w, Wish::Approve | Wish::RedoCode));
            let typed = |w: Wish| {
                format!(
                    "pdd decide {unit} --text {text} {}{}",
                    w.name(),
                    if w.needs_why() { " --why '...'" } else { "" }
                )
            };
            let choices: Vec<String> = choices.map(typed).collect();
            (json!({ "end": "no attack round is left", "still_open": survivors, "choose": choices }), 1)
        }
        UnitEnd::Blocked { step, phase } => {
            (json!({ "end": "blocked", "step": step, "phase": phase, "pending": "plan/pending.jsonl" }), 1)
        }
        UnitEnd::Waiting(waits) => (json!({ "end": "waiting", "waits": waits }), 0),
        UnitEnd::Finished { branch, merged: true, .. } => (json!({ "end": "merged", "branch": branch }), 0),
        UnitEnd::Finished { branch, merged: false, not_reviewed } => {
            warn(json!({ "end": "done", "branch": branch, "next": "read this branch and merge it" }), not_reviewed)
        }
        UnitEnd::Stopped(reason) => (json!({ "end": "stopped", "reason": reason }), 1),
    }
}

/// The unit that a name stands for: the name of its file, or the name of one of its steps, such as `holders.3-attack`.
fn unit_of<'a>(repo: &Path, name: &'a str) -> Option<&'a str> {
    let unit = name.split('.').next()?;
    repo.join("plan").join("units").join(format!("{unit}.toml")).is_file().then_some(unit)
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
    let mut json = json!({ "end": "plan", "operations": operations, "wait_for_each_other": end.circles });
    let end_approvals = end.approvals;
    if !end.units.is_empty() {
        let units = end.units.into_iter().map(|(name, end)| {
            let (mut json, its) = unit_as_json(&name, end);
            if let Some(open) = end_approvals.get(&name) {
                json["approval"] = approval_as_json(&name, open);
            }
            json["unit"] = name.into();
            code = if code == 1 || its == 1 { 1 } else { code.max(its) };
            json
        });
        json["units"] = units.collect::<Vec<_>>().into();
    }
    if !end.answers.is_empty() {
        json["answers_taken"] = json!(end.answers);
    }
    if !end.decisions.is_empty() {
        json["decisions_taken"] = json!(end.decisions);
    }
    (json, code)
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
        place: worker.place,
        model: worker.command.first().cloned().unwrap_or_default(),
    };
    let end = match operation {
        Some(name) if unit_of(repo, name).is_some() => {
            run_unit(repo, &config, unit_of(repo, name).unwrap_or(name), &settings).map(plan_as_json)
        }
        Some(name) => run_operation(repo, &config, name, &settings).map(end_as_json),
        None => run_plan(repo, &config, &settings).map(plan_as_json),
    };
    let (json, code) = end.unwrap_or_else(|reason| (json!({ "end": "error", "reason": reason }), 1));
    println!("{json}");
    ExitCode::from(code)
}

/// Leave a decision of the owner about a whole unit.
fn decision_as_json(repo: &Path, d: &UnitDecision) -> (Value, u8) {
    match leave_decision(repo, d) {
        Ok(old) => {
            let next = format!("pdd run {}, if no run is going on", d.unit);
            let mut json = json!({ "decide": "left for the run", "next": next });
            if let Some(old) = old {
                json["replaces"] = json!(old);
            }
            (json, 0)
        }
        Err(reason) => (json!({ "decide": "nothing changed", "reason": reason }), 1),
    }
}

fn decide(repo: &Path, unit: &str, text: &str, wish: &str, why: &str) -> ExitCode {
    let wish = Wish::ALL.into_iter().find(|w| w.name() == wish);
    let (Some(decision), Ok(text)) = (wish, text.parse()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (json, code) = decision_as_json(repo, &UnitDecision { unit: unit.into(), text, decision, why: why.into() });
    println!("{json}");
    ExitCode::from(code)
}

/// Hand one answer to its operation, and say what became of it.
fn answer_as_json(repo: &Path, config: &Config, answer: &Answer) -> (Value, u8) {
    match answer_operation(repo, &OwnerRules::read(&config.project), answer) {
        Ok(AnswerEnd::Applied { ignored }) => {
            let warnings: Vec<String> = ignored
                .iter()
                .map(|n| format!("the block has no finding {n}: the decision for it was ignored"))
                .collect();
            let next = format!("pdd run {}", answer.operation);
            (json!({ "answer": "applied", "warnings": warnings, "next": next }), 0)
        }
        Ok(AnswerEnd::Left) => {
            let next = format!(
                "the run that is going on takes it; if no pdd runs, remove plan/lock and type: pdd run {}",
                answer.operation
            );
            (json!({ "answer": "left for the run", "next": next }), 0)
        }
        Ok(AnswerEnd::NotValid(mistakes)) => {
            (json!({ "answer": "not valid, nothing changed", "mistakes": mistakes }), 1)
        }
        Ok(AnswerEnd::Old) => (json!({ "answer": "for an older block, nothing changed", "block": answer.block }), 1),
        Err(reason) => (json!({ "answer": "error", "reason": reason }), 1),
    }
}

fn answer(repo: &Path, file: &Path) -> ExitCode {
    let (json, code) = match pdd_driver::config::load(repo).and_then(|c| Ok((c, read_answer(file)?))) {
        Ok((config, answer)) => answer_as_json(repo, &config, &answer),
        Err(problems) => (json!({ "answer": "not read", "problems": problems }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

/// Write the page with everything that waits for the owner.
fn ask(repo: &Path, config: &Config, directory: Option<&Path>) -> Result<(Value, u8), String> {
    let waiting = waiting(repo, config)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let new = std::env::temp_dir().join(format!("pdd-questions-{nanos}"));
    let mut json = json!({ "questions": 0, "merges": waiting.merges });
    if let Some(page) = waiting.write_page(repo, directory.unwrap_or(&new))? {
        json["questions"] = page.questions.into();
        json["on_the_next_page"] = page.later.into();
        json["page"] = json!(page.html);
        json["next"] = "open the page, copy the answer into a file, and type: pdd questions --take FILE".into();
    }
    Ok((json, 0))
}

/// Take the text that the owner copied from the page. Each answer goes the way of `pdd answer` and `pdd decide`.
fn take(repo: &Path, config: &Config, file: &Path) -> Result<(Value, u8), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let from = read_answers(&waiting(repo, config)?, &text)?;
    let mut code = if from.problems.is_empty() { 0 } else { 1 };
    let mut taken = Vec::new();
    for a in &from.answers {
        let (mut json, its) = answer_as_json(repo, config, a);
        json["given"] = json!(a);
        taken.push(json);
        code = code.max(its);
    }
    for d in &from.decisions {
        let (mut json, its) = decision_as_json(repo, d);
        json["given"] = json!(d);
        taken.push(json);
        code = code.max(its);
    }
    Ok((json!({ "taken": taken, "not_taken": from.problems }), code))
}

fn questions(work: impl Fn(&Path, &Config) -> Result<(Value, u8), String>) -> ExitCode {
    let repo = Path::new(".");
    let (json, code) = match pdd_driver::config::load(repo) {
        Ok(config) => {
            work(repo, &config).unwrap_or_else(|reason| (json!({ "questions": "error", "reason": reason }), 1))
        }
        Err(problems) => (json!({ "questions": "error", "problems": problems }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

fn interview(file: &Path) -> ExitCode {
    let (json, code) = match make_round(Path::new("."), file) {
        Ok(Round { page, round, questions }) => {
            (json!({ "interview": "page made", "round": round, "questions": questions, "page": page }), 0)
        }
        Err(reason) => (json!({ "interview": "error", "reason": reason }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

fn check_interview(unit: &str) -> ExitCode {
    let (json, code) = match check_files(Path::new("."), unit) {
        Ok(read) => {
            let next = format!("read and commit the files, then type: pdd run {unit}");
            (json!({ "interview": "ready", "requirements": read.requirement.len(), "next": next }), 0)
        }
        Err(problems) => (json!({ "interview": "not ready", "problems": problems }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

/// Print what a cancel or a reopen did, or what the owner must type to confirm it. `end` is the rest of that command.
fn change(verb: &str, end: &str, target: &str, made: Result<Change, String>) -> ExitCode {
    let (json, code) = match made {
        Ok(Change::Made(reach)) => (
            json!({
                verb: "done", "reopened": reach.reopened, "start_over_from_the_base_branch": reach.start_over,
                "cancelled": reach.cancelled, "next": "pdd run",
            }),
            0,
        ),
        Ok(Change::MustName(reach)) => {
            let others = reach.reopened.iter().chain(&reach.cancelled).filter(|n| *n != target);
            let names = others.fold(target.to_string(), |all, n| format!("{all} {n}"));
            let reason =
                "this command changes exactly the operations listed here: a cancel is final, and an operation that \
                          starts over drops its unmerged work; name them all to confirm";
            (
                json!({
                    verb: "nothing changed", "reason": reason, "would_reopen": reach.reopened,
                    "would_start_over_from_the_base_branch": reach.start_over, "would_cancel": reach.cancelled,
                    "next": format!("pdd {verb} {names}{end}"),
                }),
                1,
            )
        }
        Err(reason) => (json!({ verb: "error", "reason": reason }), 1),
    };
    println!("{json}");
    ExitCode::from(code)
}

/// Read the options of `pdd init`. Each one comes at most once, but `--visible` can come again. `None` is a usage error.
fn init_options(args: &[&str]) -> Option<(Wanted, PathBuf)> {
    let (mut test, mut broken, mut path, mut says, mut time_zone, mut ci) = (None, None, None, None, None, None);
    let mut parts = Parts::default();
    let mut args = args.iter();
    while let Some(name) = args.next() {
        if *name == "--proofs" {
            if std::mem::replace(&mut parts.proofs, true) {
                return None;
            }
            continue;
        }
        let value = args.next()?.to_string();
        let place = match *name {
            "--visible" => {
                parts.visible.push(value);
                continue;
            }
            "--test" => &mut test,
            "--broken" => &mut broken,
            "--as" => &mut path,
            "--says" => &mut says,
            "--time-zone" => &mut time_zone,
            "--ci" => &mut ci,
            _ => return None,
        };
        if place.replace(value).is_some() {
            return None;
        }
    }
    parts.ci = match ci.as_deref() {
        None => None,
        Some("github") => Some(Ci::GitHub),
        Some("gitlab") => Some(Ci::GitLab),
        Some("none") => Some(Ci::None),
        Some(_) => return None,
    };
    Some((Wanted { test: test?, broken: Vec::new(), broken_path: path?, says, time_zone, parts }, broken?.into()))
}

fn prepare(mut wanted: Wanted, broken: &Path) -> ExitCode {
    let made =
        std::fs::read(broken).map_err(|e| Refused::from(format!("--broken {}: {e}", broken.display()))).and_then(|b| {
            wanted.broken = b;
            init(Path::new("."), &wanted, Duration::from_secs(3600))
        });
    let (json, ready) = match made {
        Ok(prepared) => prepared.report(),
        Err(Refused { reason, output }) => (json!({ "init": "not done", "reason": reason, "output": output }), false),
    };
    println!("{json}");
    ExitCode::from(if ready { 0 } else { 1 })
}

fn update_files() -> ExitCode {
    let (json, ready) = match update(Path::new(".")) {
        Ok(updated) => updated.report(),
        Err(reason) => (json!({ "update": "not done", "reason": reason }), false),
    };
    println!("{json}");
    ExitCode::from(if ready { 0 } else { 1 })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["init", options @ ..] => match init_options(options) {
            Some((wanted, broken)) => prepare(wanted, &broken),
            None => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        ["update"] => update_files(),
        ["--version"] => {
            println!("pdd {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["check"] => check(Path::new(".")),
        ["check", repo] => check(&PathBuf::from(repo)),
        ["claims"] => claims(Path::new(".")),
        ["claims", repo] => claims(&PathBuf::from(repo)),
        ["ci", "--base", base] => ci(Path::new("."), base),
        ["ci", "--base", base, repo] => ci(&PathBuf::from(repo), base),
        ["plan"] => questions(|repo, config| plan(repo, config, None)),
        ["plan", "--near", ids @ ..] if !ids.is_empty() => plan_near(Path::new("."), ids),
        ["plan", directory] if !directory.starts_with('-') => {
            questions(|repo, config| plan(repo, config, Some(Path::new(directory))))
        }
        ["handouts", options @ ..] => handouts(options).unwrap_or_else(|| {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }),
        ["pull-request", name] => pull_request(Path::new("."), name),
        ["run"] => run(Path::new("."), None),
        ["run", op] => run(Path::new("."), Some(op)),
        ["run", op, repo] => run(&PathBuf::from(repo), Some(op)),
        ["answer", file] => answer(Path::new("."), Path::new(file)),
        ["answer", file, repo] => answer(&PathBuf::from(repo), Path::new(file)),
        ["questions"] => questions(|repo, config| ask(repo, config, None)),
        ["questions", "--take", file] => questions(|repo, config| take(repo, config, Path::new(file))),
        ["questions", directory] if !directory.starts_with('-') => {
            questions(|repo, config| ask(repo, config, Some(Path::new(directory))))
        }
        ["interview", "--check", unit] => check_interview(unit),
        ["interview", file] if !file.starts_with('-') => interview(Path::new(file)),
        ["decide", unit, "--text", text, wish] => decide(Path::new("."), unit, text, wish, ""),
        ["decide", unit, "--text", text, wish, "--why", why] => decide(Path::new("."), unit, text, wish, why),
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
