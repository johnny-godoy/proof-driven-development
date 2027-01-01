//! `pdd pull-request NAME`: the title and the text of a pull request for a finished task, or for one of the two merges of a unit
//! (proposal 0021, section 5).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The text has the format of `.github/pull_request_template.md`. pdd
//! fills in what it knows: what the owner decides, the protected files that changed, the level of each claim, and what no check
//! covers. Only the session knows in words what it changed. The text says which words are from a session, because no program
//! checked them.

use crate::config::{read_operation, Config, GateFile, Operation, Unit};
use crate::gates::{checkout, clone_at, BASE};
use crate::git::{entry_type, git_bytes, git_line};
use crate::operation::{load_record, OpRecord};
use crate::plan_picture::in_pull_request;
use crate::protected_files::changed_between;
use crate::repair::{all_new_below, base_of_new_tasks, files_nobody_named, parent_of};
use crate::run::load_records;
use crate::unit_branch::{header_words, statements_branch, statements_of, unit_branch};
use crate::unit_state::{file_text, parse_unit, unit_states, unit_text, UnitState};
use crate::waits::{is_in, is_merged, read_plan, Records};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[derive(Debug)]
pub struct PullRequest {
    pub title: String,
    pub text: String,
    /// The branch to push.
    pub branch: String,
}

/// What the parts of the text say.
struct Parts<'a> {
    lead: String,
    decide: String,
    approved: String,
    changes: Vec<String>,
    strength: Vec<String>,
    limits: Vec<String>,
    /// The work starts at the first commit and ends at the second.
    from: &'a str,
    commit: &'a str,
}

/// Write the text for the task or the unit `name`. An error says why there is nothing to open.
pub fn pull_request(repo: &Path, config: &Config, name: &str) -> Result<PullRequest, String> {
    let head = git_line(repo, &["rev-parse", "HEAD"])?;
    if let Some(text) = unit_text(repo, &head, name)? {
        let state = unit_states(repo)?.remove(name).ok_or(format!("pdd did not start the unit '{name}' yet"))?;
        return of_unit(repo, config, &head, &parse_unit(name, &text)?, &state);
    }
    let record = load_record(repo, name)?.ok_or(format!("pdd knows no task and no unit '{name}' that ran"))?;
    of_task(repo, config, &head, &record)
}

fn of_task(repo: &Path, config: &Config, head: &str, record: &OpRecord) -> Result<PullRequest, String> {
    let name = &record.operation;
    if let Some(unit) = &record.unit {
        return Err(format!("'{name}' is a step of the unit '{unit}': name the unit"));
    }
    if record.state != "Done" {
        return Err(format!("the task '{name}' is {}, not Done", record.state));
    }
    let records = load_records(repo)?;
    if let Some(parent) = parent_of(&records, name).filter(|p| !is_merged(repo, p, head)) {
        return Err(format!(
            "pdd added the task '{name}' for '{}', and its work comes with that one: name '{}'",
            parent.operation, parent.operation
        ));
    }
    // With what pdd added before it, the work starts where the first of those started.
    let first = base_of_new_tasks(record).or(record.base.as_ref());
    let (Some(base), Some(commit)) = (first, &record.last_commit) else {
        return Err(format!("the task '{name}' has no commit"));
    };
    if is_in(repo, commit, head) {
        return Err(format!(
            "the branch that is checked out here has the work of '{name}' already, or the task changed nothing"
        ));
    }
    let path = format!("plan/operations/{name}.toml");
    let text = file_text(repo, base, &path)?.ok_or(format!("{path} is not in the commit where the task started"))?;
    let task = read_operation(Path::new(&path), &text).map_err(|p| format!("{path}: {}", p[0].reason))?;
    let named = format!("refs/heads/pdd/{name}/");
    let branches = git_line(repo, &["for-each-ref", "--points-at", commit, "--format=%(refname:short)", &named])?;
    let branch =
        branches.lines().next().ok_or(format!("no branch pdd/{name}/... is at the commit {commit}"))?.to_string();

    let gates: Vec<&GateFile> = config.gates.iter().filter(|g| g.kinds.contains(&record.kind)).collect();
    let mut strength = vec![format!("SAMPLED ON CODE: {} passed on this work.", names(&gates))];
    strength.extend(changed_claims(repo, config, head, base, commit)?);
    let mut limits = not_reviewed(&record.no_reviewer.iter().cloned().collect::<Vec<_>>());
    limits.extend(concerns(record));
    let parts: Vec<&OpRecord> = all_new_below(&records, name).iter().rev().filter_map(|id| records.get(id)).collect();
    for part in &parts {
        let of = |l: String| format!("In `{}`: {l}", part.operation);
        limits.extend(
            not_reviewed(&part.no_reviewer.iter().cloned().collect::<Vec<_>>())
                .into_iter()
                .chain(concerns(part))
                .map(of),
        );
    }
    limits.push("A test looks at examples, and not at every case.".into());
    let any = |is: fn(&OpRecord) -> bool| is(record) || parts.iter().any(|p| is(p));
    let quoted = if any(|r| !r.answered.is_empty()) {
        "Whether your earlier words fit the question that pdd answered with them. "
    } else {
        ""
    };
    let parts = Parts {
        lead: format!("The task: {}", plain(&task.task)),
        decide: format!("{quoted}{}", decide_merge(any(|r| r.no_reviewer.is_some()))),
        approved: format!("The task file `{path}`"),
        changes: [repaired(repo, &records, record, &parts)?, words_of_session(record), postponed(&task, record)]
            .concat(),
        strength,
        limits,
        from: base,
        commit,
    };
    let text = with_picture(&write(repo, config, &parts)?, &in_pull_request(repo, config, name, Some(record)));
    Ok(PullRequest { title: sentence(&name.replace('-', " ")), text, branch })
}

fn of_unit(repo: &Path, config: &Config, head: &str, unit: &Unit, state: &UnitState) -> Result<PullRequest, String> {
    let id = &unit.id;
    let done = state.at.stage == "Done";
    let commit = if done { Some(&state.commit) } else { state.statements.as_ref() };
    let commit =
        commit.ok_or(format!("the unit '{id}' has nothing to merge yet: it is at the step {}", state.at.stage))?;
    if is_in(repo, commit, head) {
        return Err(format!("the branch that is checked out here has this work of the unit '{id}' already"));
    }
    let from = git_line(repo, &["merge-base", head, commit])?;
    let mut claims = Vec::new();
    for (path, text) in statements_of(repo, unit, commit)? {
        claims.push(format!(
            "{} (`{path}`)",
            plain(header_words(&text, "claim").unwrap_or("This statement names no claim."))
        ));
    }
    let level = if done { "PROVEN ON CODE" } else { "PROVEN ON MODEL" };
    let mut strength: Vec<String> = claims.iter().map(|c| format!("{level}: {c}")).collect();
    let mut limits = not_reviewed(&state.not_reviewed);
    let title = format!("Unit {id}: {}", if done { "the code" } else { "the statements" });
    let (decide, approved, changes, branch) = if done {
        strength.push("The last attack found no wrong code that the statements allow.".into());
        limits.push("What no statement says about the unit is not checked.".into());
        let writers = (1..=state.step).rev().map(|n| load_record(repo, &format!("{id}.{n}-code")));
        let writer = writers.filter_map(Result::transpose).next().transpose()?;
        limits.extend(writer.iter().flat_map(concerns));
        let words = writer.as_ref().map_or_else(|| vec![NO_WORDS.into()], words_of_session);
        let approved = format!("Your approval of the statements, text {}", state.at.text);
        (decide_merge(!state.not_reviewed.is_empty()), approved, words, unit_branch(unit))
    } else {
        limits.push(
            "This has no code. The statements are about the spec, and the code comes in a second pull request.".into(),
        );
        let say = format!("`pdd decide {id} --text {} approve`", state.at.text);
        let (decide, approved) = if state.said_yes {
            (
                format!("Only the merge. You typed {say} already. {KEEP}"),
                format!("Your approval of text {}", state.at.text),
            )
        } else {
            let decide = format!("Whether each statement is what you want. When it is, merge, and type {say}. {KEEP}");
            (decide, "Nothing yet".into())
        };
        let changes = [vec!["The unit gets these statements. A session wrote the words, and the verifier checks only the statement in the file:".into()], claims].concat();
        (decide, approved, changes, statements_branch(unit))
    };
    let lead = format!("The unit `{id}`: {}", plain(&unit.purpose));
    let parts = Parts { lead, decide, approved, changes, strength, limits, from: &from, commit };
    let text = with_picture(&write(repo, config, &parts)?, &in_pull_request(repo, config, id, None));
    Ok(PullRequest { title, text, branch })
}

/// The place of the work in the plan comes right after the table, where a person sees it without scrolling.
fn with_picture(text: &str, picture: &str) -> String {
    text.replacen("\n## What changes", &format!("{picture}\n## What changes"), 1)
}

const NO_WORDS: &str = "The session left no words about its change.";
/// pdd looks for the commit in the history, so a squash would hide the merge.
const KEEP: &str = "Use a merge commit, and no squash or rebase, because pdd looks for the commit.";

fn decide_merge(nobody_reviewed: bool) -> String {
    let what =
        if nobody_reviewed { "Whether the change is right, because nobody reviewed it." } else { "Only the merge." };
    format!("{what} {KEEP}")
}

fn not_reviewed(why: &[String]) -> Vec<String> {
    why.iter().map(|w| format!("**Nobody reviewed this:** {}", plain(w))).collect()
}

fn words_of_session(record: &OpRecord) -> Vec<String> {
    let words: Vec<String> = record.notes.iter().map(|n| plain(n)).collect();
    if words.is_empty() {
        return vec![NO_WORDS.into()];
    }
    [vec!["These are the words of the session that did the work. No program checked them:".into()], words].concat()
}

/// How pdd changed the plan for this work, and what each new task did. First of all, the files that no task of the owner names.
fn repaired(repo: &Path, records: &Records, record: &OpRecord, parts: &[&OpRecord]) -> Result<Vec<String>, String> {
    let of: Vec<&OpRecord> = std::iter::once(record).chain(parts.iter().copied()).collect();
    let mut lines = Vec::new();
    for r in &of {
        lines.extend(r.answered.iter().map(|a| {
            format!(
                "**pdd answered a question of `{}` with your earlier words.** It asked: {} You wrote in `{}`: \"{}\" The planner says: {}",
                r.operation, plain(&a.question), a.file.replace('`', ""), plain(&a.quote), plain(&a.why)
            )
        }));
    }
    if record.repairs.is_empty() {
        return Ok(lines);
    }
    let plan = read_plan(repo)?;
    for r in &of {
        let files = files_nobody_named(&plan, r)?;
        if !files.is_empty() {
            let files: Vec<String> = files.iter().map(|f| format!("`{}`", f.replace('`', ""))).collect();
            lines.push(format!("**pdd let a new task change what no task of yours names:** {}.", files.join(", ")));
        }
    }
    for r in &of {
        for repair in &r.repairs {
            if repair.tasks.is_empty() {
                let of: Vec<String> = repair.waits.iter().chain(&repair.units).map(|w| format!("`{w}`")).collect();
                let why = plain(&repair.why);
                lines.push(format!(
                    "**pdd let `{}` wait for {}**, because it was stuck. The planner says: {why}",
                    r.operation,
                    of.join(", ")
                ));
                continue;
            }
            let ids: Vec<String> = repair.tasks.iter().map(|t| format!("`{}`", t.id)).collect();
            let did = if repair.repair == "split" { "pdd split the task" } else { "pdd added a task before" };
            lines.push(format!(
                "**{did} `{}`**, because it was stuck. New: {}. The planner says: {}",
                r.operation,
                ids.join(", "),
                plain(&repair.why)
            ));
        }
    }
    for part in parts {
        let words: Vec<String> = records[&part.operation].notes.iter().map(|n| plain(n)).collect();
        if !words.is_empty() {
            lines.push(format!("Its session says about `{}`: {}", part.operation, words.join(" ")));
        }
        lines.extend(part.postponed.iter().map(|p| {
            format!(
                "pdd adds the task `{}` for a problem that you postponed until {}: {}",
                p.id,
                p.due,
                plain(&p.finding)
            )
        }));
    }
    Ok(lines)
}

/// What pdd itself wrote into the plan with this work.
fn postponed(task: &Operation, record: &OpRecord) -> Vec<String> {
    let solved = task.due.as_ref().map(|due| {
        format!(
            "pdd takes the date {due} out of the task `{}`, because this work solves that postponed problem.",
            task.id
        )
    });
    let new = record.postponed.iter().map(|p| {
        format!("pdd adds the task `{}` for a problem that you postponed until {}: {}", p.id, p.due, plain(&p.finding))
    });
    solved.into_iter().chain(new).collect()
}

/// What the session wants a reviewer to look at, and the findings of the reviewer that the owner decided.
fn concerns(record: &OpRecord) -> Vec<String> {
    let concerns = record.concerns.iter().map(|c| format!("The session is not sure about this: {}", plain(c)));
    concerns
        .chain(record.decided.iter().map(|d| format!("A finding of the review, with your decision: {}", plain(d))))
        .collect()
}

fn names(gates: &[&GateFile]) -> String {
    let all: Vec<String> = gates.iter().map(|g| format!("`{}`", g.name)).collect();
    format!("the {} {}", if all.len() == 1 { "gate" } else { "gates" }, all.join(", "))
}

/// The claims about the whole program that this work adds or changes, each with the level that the gate `claims` gives it now.
fn changed_claims(repo: &Path, config: &Config, head: &str, base: &str, commit: &str) -> Result<Vec<String>, String> {
    let out = git_bytes(
        repo,
        &["diff", "--name-only", "--no-renames", "--diff-filter=d", "-z", base, commit, "--", "claims/"],
    )?;
    let mut claims = Vec::new();
    for path in String::from_utf8_lossy(&out).split('\0').filter(|p| p.ends_with(".toml")) {
        let text = file_text(repo, commit, path)?.unwrap_or_default();
        let claim = text.parse::<toml::Table>().ok().and_then(|t| Some(t.get("claim")?.as_str()?.to_string()));
        claims.push(claim.ok_or(format!("{path} has no claim"))?);
    }
    let Some(gate) = config.gates.iter().find(|g| g.name == "claims").filter(|_| !claims.is_empty()) else {
        return Ok(claims.iter().map(|c| format!("MISSING: {} No gate looked at this claim.", plain(c))).collect());
    };
    let (place, approved) = (clone_at(repo, commit)?, checkout(repo, head)?);
    // As in `pdd claims`, and not as a gate, because the driver keeps only the end of what a gate prints.
    let command: Vec<String> =
        gate.command.iter().map(|a| a.replace(BASE, &approved.path().display().to_string())).collect();
    let ran = Command::new(&command[0]).args(&command[1..]).current_dir(place.path()).output();
    let printed =
        ran.map(|r| String::from_utf8_lossy(&r.stdout).into_owned()).map_err(|e| format!("{}: {e}", command[0]))?;
    let level = |claim: &str| {
        let mut lines = printed.lines().skip_while(|l| l.starts_with(' ') || !l.ends_with(&format!("  {claim}")));
        let first = lines.next()?.strip_suffix(claim)?.trim().to_string();
        // A claim with parts has no level of its own yet, so its parts say theirs.
        let parts = lines.take_while(|l| l.starts_with(' ')).filter(|l| {
            !l.starts_with("     ")
                && ["PROVEN", "SAMPLED", "MISSING"].iter().any(|level| l.contains(&format!(": {level}")))
        });
        Some((first, parts.map(plain).collect::<Vec<_>>()))
    };
    Ok(claims
        .iter()
        .map(|claim| match level(claim) {
            Some((level, parts)) if parts.is_empty() => format!("{level}: {}", plain(claim)),
            Some((level, parts)) => format!("{level}: {} Its parts: {}", plain(claim), parts.join(" ")),
            None => format!("MISSING: {} The gate `claims` gave no level for it.", plain(claim)),
        })
        .collect())
}

/// How a person sees the change: what the lines `Shown-By` of its commits say.
fn see_it(repo: &Path, from: &str, commit: &str) -> Result<String, String> {
    let range = format!("{from}..{commit}");
    let lines = git_line(repo, &["log", "--format=%(trailers:key=Shown-By,valueonly,unfold)", &range])?;
    let in_ci = entry_type(repo, commit, ".github/workflows/evidence.yml")?.is_some();
    let mut said = Vec::new();
    for line in lines.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let one = match line.strip_prefix("nothing to see, ") {
            Some(why) => format!("Nothing to see: {}", plain(why)),
            None if in_ci => format!("The comment Evidence below, which CI makes with `{line}`"),
            None => format!("Run `bash {line}`"),
        };
        if !said.contains(&one) {
            said.push(one);
        }
    }
    Ok(if said.is_empty() { "Nothing: no commit says how to see the change".into() } else { said.join(". ") })
}

fn write(repo: &Path, config: &Config, parts: &Parts) -> Result<String, String> {
    let files: Vec<String> =
        changed_between(repo, config, parts.from, parts.commit)?.iter().map(|f| format!("`{f}`")).collect();
    let protected = if files.is_empty() { "None".into() } else { format!("Read them with care: {}", files.join(", ")) };
    let list = |lines: &[String]| {
        // A line that ends in a colon introduces the points after it.
        lines.iter().map(|l| if l.ends_with(':') { format!("{l}\n\n") } else { format!("- {l}\n") }).collect::<String>()
    };
    let limits = if parts.limits.is_empty() { vec!["None known".to_string()] } else { parts.limits.clone() };
    Ok(format!(
        "{}\n\n| At a glance | |\n| --- | --- |\n| **You decide** | {} |\n| **Approved by** | {} |\n| **Protected files** | {protected} |\n\
         | **See it** | {} |\n\n## What changes\n\n{}\n## How strong this is\n\n{}\n## Limits\n\n{}",
        parts.lead,
        parts.decide,
        parts.approved,
        see_it(repo, parts.from, parts.commit)?,
        list(&parts.changes),
        list(&parts.strength),
        list(&limits),
    ))
}

/// Text of a session or of the project, on one line, which cannot become a link, a tag, a table or a message to a person.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '@' => out += "@\u{200b}",
            '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '!' | '|' | '~' => out.extend(['\\', c]),
            _ => out.push(c),
        }
    }
    out
}

fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

/// What the command prints, with the text in a file of its own outside the repository.
pub fn as_json(p: &PullRequest, file: &Path) -> Value {
    serde_json::json!({
        "pull_request": "ready", "branch": p.branch, "title": p.title, "text": file,
        "next": "read the text, push the branch, and open the pull request",
    })
}
