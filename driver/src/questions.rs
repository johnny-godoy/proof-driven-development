//! `pdd questions`: everything that waits for the owner, on one page (proposal 0014, section 7; proposal 0013, "Waiting for
//! the owner").
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It only reads `plan/`, so it also works during a run. What stops
//! the most other work comes first. A page has at most seven questions, and the questions of one block stay together, because
//! one answer must decide all of its findings.
//!
//! The page gives the owner a text to copy, with one line for this program. `read_answers` finds the same questions again and
//! turns that line into the answers that `pdd answer` and `pdd decide` take. The id of a question has the number of its block
//! or of its text, so an answer to an old question finds nothing.

use crate::answer::{day_number, Answer, Decision, OwnerRules};
use crate::config::{Config, Operation, Unit};
use crate::gates::file_sha256;
use crate::operation::{left_answer, Finding, OpRecord};
use crate::postponed::open_near;
use crate::protected_files::changed_since_the_last_approval;
use crate::repair::parent_of;
use crate::run::{fill_in_held_files, load_records, TRIED};
use crate::unit_branch::{directories, header_words, statements_branch, statements_of, unit_branch};
use crate::unit_decision::{left_decision, UnitDecision, Wish};
use crate::unit_state::{file_text, parse_unit, unit_ids, unit_states, unit_text, UnitState};
use crate::waits::{is_in, is_merged, read_plan, waits_for, Plan, Records};
use pdd_core::unit_loop::decide::next_work;
use pdd_core::unit_loop::spec::Work;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The most questions of one page (proposal 0013).
const MOST: usize = 7;
/// The page shows at most this many characters of the words of a session or a gate.
const LONGEST: usize = 1500;
/// The program that makes the page. It is in this one, so `pdd` needs no file of this repository.
const RENDER: &str = include_str!("../../scripts/render_questionnaire.py");

const TRY_AGAIN: &str = "Nothing is wrong with the task. Do it again.";

/// What one group of questions decides.
enum About {
    /// An open block of an operation or of a step of a unit.
    Block { operation: String, block: u32, findings: Vec<Finding>, is_question: bool },
    /// A decision about a whole unit. The wishes are the answers, in the order of the page.
    Unit { unit: String, text: u64, wishes: Vec<Wish> },
}

/// Questions that the owner answers together.
struct Group {
    about: About,
    section: Value,
    questions: Vec<Value>,
    /// Each operation or unit that waits for this answer.
    stops: BTreeSet<String>,
}

/// What waits for the owner now.
pub struct Waiting {
    groups: Vec<Group>,
    /// What is no question, such as a merge.
    pub merges: Vec<String>,
}

/// The page of the first questions.
pub struct Page {
    pub html: PathBuf,
    pub toml: PathBuf,
    pub questions: usize,
    /// How many come on the next page, after these are answered.
    pub later: usize,
}

/// Collect everything that waits.
pub fn waiting(repo: &Path, config: &Config) -> Result<Waiting, String> {
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let plan = read_plan(repo)?;
    let mut records = load_records(repo)?;
    fill_in_held_files(repo, &plan, &mut records)?;
    let units = Units::read(repo, &plan)?;
    let stops = who_waits(repo, &plan, &records, &units)?;
    let stopped_by = |name: &str| stops.get(name).cloned().unwrap_or_default();
    let owner = OwnerRules::read(&config.project);
    let mut groups = Vec::new();
    let mut merges = Vec::new();

    for (name, r) in &records {
        // A step whose unit is gone, or an operation whose file is gone, still holds its files until it gets an answer.
        if r.state == "Blocked" && !left_answer(repo, name) {
            let unit = r.unit.as_ref().and_then(|u| units.files.get(u));
            let who = r.unit.clone().unwrap_or_else(|| name.clone());
            let what = plan.get(name).map(|o| o.task.as_str()).or(unit.map(|u| u.purpose.as_str())).unwrap_or_default();
            let later = Later::of(name, r, &plan, config);
            groups.push(of_block(name, r, what, stopped_by(&who), &owner, &later)?);
        }
        let changed = r.last_commit != r.base;
        if r.unit.is_none()
            && r.state == "Done"
            && changed
            && !is_merged(repo, r, &plan.commit)
            && parent_of(&records, name).is_none()
        {
            let commit = r.last_commit.as_deref().unwrap_or_default();
            merges.push(format!(
                "Read the finished work of {name}, and merge the commit {}.",
                commit.get(..10).unwrap_or(commit)
            ));
        }
    }
    merges.extend(late_problems(&plan, &owner));
    for (id, unit) in &units.files {
        let Some(state) = units.states.get(id) else { continue };
        if state.at.stage == "Done" && !is_in(repo, &state.commit, &plan.commit) {
            merges.push(format!("Read the finished unit {id}, and merge the branch {}.", unit_branch(unit)));
        }
        let read = state.statements.as_ref().filter(|_| !state.at.approved);
        let is_statements_merged = read.is_some_and(|c| is_in(repo, c, &plan.commit));
        let decision = left_decision(repo, id)?;
        let said_yes = state.said_yes || decision.as_ref().is_some_and(|d| d.decision == Wish::Approve);
        if read.is_some() && said_yes && !is_statements_merged {
            merges.push(format!("You approved the statements of {id}. Merge the branch {}.", statements_branch(unit)));
        }
        if decision.is_some() {
            continue;
        }
        if let Some(commit) = read.filter(|_| !state.said_yes) {
            let cards = cards(repo, unit, state, commit)?;
            let mut group = of_approval(unit, state, cards, is_statements_merged, stopped_by(id));
            group.questions[0]["protected"] = changed_since_the_last_approval(repo, config, &plan.commit)?;
            groups.push(group);
        } else if matches!(next_work(&state.at.core()?).work, Work::AskAfterLastRound) {
            groups.push(of_last_round(unit, state, stopped_by(id)));
        }
    }
    // An approval waits while other steps go on, so with the same number of waiting tasks it comes after a block.
    groups.sort_by_key(|g| (std::cmp::Reverse(g.stops.len()), matches!(g.about, About::Unit { .. })));
    Ok(Waiting { groups, merges })
}

struct Units {
    files: BTreeMap<String, Unit>,
    states: BTreeMap<String, UnitState>,
}

impl Units {
    fn read(repo: &Path, plan: &Plan) -> Result<Units, String> {
        let states = unit_states(repo)?;
        let mut files = BTreeMap::new();
        for id in unit_ids(repo, &plan.commit)? {
            let commit = states.get(&id).map_or(&plan.commit, |s| &s.start);
            if let Some(text) = unit_text(repo, commit, &id)? {
                files.insert(id.clone(), parse_unit(&id, &text)?);
            }
        }
        Ok(Units { files, states })
    }

    fn is_finished(&self, repo: &Path, id: &str, base: &str) -> bool {
        self.states.get(id).is_some_and(|s| s.at.stage == "Done" && is_in(repo, &s.commit, base))
    }
}

/// For each operation and unit: every other one that cannot go on before it, also through others.
fn who_waits(
    repo: &Path,
    plan: &Plan,
    records: &Records,
    units: &Units,
) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let base = &plan.commit;
    // A step of a unit holds files for the unit.
    let owner_of = |name: &str| records.get(name).and_then(|r| r.unit.clone()).unwrap_or_else(|| name.to_string());
    let mut waits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for op in &plan.operations {
        let state = records.get(&op.id).map_or("Planned", |r| r.state.as_str());
        if matches!(state, "Planned" | "Ready") {
            let of = waits_for(repo, plan, records, op)?.into_iter().map(|w| owner_of(&w.operation));
            waits.insert(op.id.clone(), of.collect());
        }
    }
    for (id, unit) in &units.files {
        if units.states.contains_key(id) {
            continue;
        }
        let as_operation = Operation {
            id: id.clone(),
            kind: String::new(),
            position: String::new(),
            task: String::new(),
            inputs: unit.requirements.iter().chain(&unit.inputs).cloned().collect(),
            outputs: directories(unit).into(),
            after: vec![],
            due: None,
            reason: None,
            repairs: None,
            added_waits: vec![],
            after_units: vec![],
            step: None,
        };
        let mut of: BTreeSet<String> =
            unit.after.iter().filter(|u| !units.is_finished(repo, u, base)).cloned().collect();
        of.extend(waits_for(repo, plan, records, &as_operation)?.into_iter().map(|w| owner_of(&w.operation)));
        waits.insert(id.clone(), of);
    }
    let mut stops: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for name in waits.keys() {
        let mut seen = BTreeSet::new();
        let mut next = vec![name];
        while let Some(at) = next.pop() {
            for other in waits.get(at).into_iter().flatten().filter(|o| *o != name) {
                if seen.insert(other) {
                    next.push(other);
                }
            }
        }
        for other in seen {
            stops.entry(other.clone()).or_default().insert(name.clone());
        }
    }
    Ok(stops)
}

/// The part of the page for one group: whose question it is, and what waits for the answer.
fn section(id: &str, title: String, what: &str, stops: &BTreeSet<String>) -> Value {
    let waits = match stops.len() {
        0 => "No other work waits for this.".to_string(),
        1 => format!("One other task waits for this: {}.", stops.first().map_or("", |s| s)),
        n => format!("{n} other tasks wait for this: {}.", stops.iter().cloned().collect::<Vec<_>>().join(", ")),
    };
    let what = shortened(what, 300);
    json!({ "id": format!("about-{id}"), "title": title, "note": format!("{waits} {what}").trim_end() })
}

fn shortened(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.into();
    }
    text.chars().take(most).collect::<String>() + " …"
}

fn of_block(
    name: &str,
    r: &OpRecord,
    what: &str,
    stops: BTreeSet<String>,
    owner: &OwnerRules,
    later: &Later,
) -> Result<Group, String> {
    let id = format!("{name}-block-{}", r.phase);
    let section = section(&id, format!("The task {name}"), what, &stops);
    let of = section["id"].clone();
    let event = r.pending.as_ref().map_or("", |p| p.event.as_str());
    let is_question = r.findings.is_empty() && event == "NeedInfo";
    let why = r.pending.as_ref().map_or("", |p| p.why.as_str());
    let earlier = r.answered.last().filter(|_| r.repaired > 0).map_or(String::new(), |a| {
        let (asked, quote) = (shortened(&a.question, LONGEST), shortened(&a.quote, LONGEST));
        format!("\n\npdd answered an earlier question with your words, and the task is stuck again. The question: {asked}\nYour words, in {}: \"{quote}\"", a.file)
    });
    // A long log must not push out what the planner found.
    let (why, planner) = why
        .find(TRIED)
        .map_or((why, String::new()), |i| (why[..i].trim_end(), format!("\n\n{}", shortened(&why[i..], LONGEST))));
    let questions = if !r.findings.is_empty() {
        r.findings.iter().map(|f| of_finding(&id, name, &of, f, r.unit.is_some(), owner, later)).collect()
    } else if is_question {
        vec![json!({
            "id": id, "section": of, "kind": "open", "title": format!("A question from {name}"),
            "question": "What is your answer to the session?",
            "said": shortened(r.failure_log.as_deref().unwrap_or("The session did not say what it needs."), LONGEST) + &planner + &earlier,
            "no_picture": "a question of a session has no answers to compare",
        })]
    } else {
        vec![json!({
            "id": id, "section": of, "kind": "decision", "title": format!("{name} did not get through"),
            "question": "What should the next session do?",
            "said": shortened(if why.is_empty() { "The record gives no reason." } else { why }, LONGEST) + &planner + &earlier,
            "alternatives": [TRY_AGAIN, "Try again, and follow this:"],
            "asks": { "2": [{ "name": "text", "label": "What should it know or change?" }] },
            "path": {
                "1": ["A new session gets the same task", "The checks run again"],
                "2": ["A new session gets the task and your words", "The checks run again"],
            },
        })]
    };
    let about = About::Block { operation: name.into(), block: r.phase, findings: r.findings.clone(), is_question };
    Ok(Group { about, section, questions, stops })
}

/// What the owner must know before a postponement.
#[derive(Default)]
struct Later {
    /// One line for each reason to think twice.
    warnings: Vec<String>,
}

impl Later {
    fn of(name: &str, r: &OpRecord, plan: &Plan, config: &Config) -> Later {
        let mut warnings = Vec::new();
        let Some(op) = plan.get(name).filter(|_| r.unit.is_none()) else { return Later::default() };
        if op.due.is_some() {
            warnings.push("This task solves a problem that you postponed before. With the answer \"later\" you postpone a second time.".into());
        }
        let open = open_near(&plan.operations, &op.outputs).iter().filter(|o| o.id != name).count();
        // The ones of this work are not merged yet.
        let open = open + r.postponed.iter().filter(|p| plan.get(&p.id).is_none()).count();
        if let Some(most) = config.project.review.max_open_deferrals_per_area.filter(|most| open >= *most as usize) {
            warnings.push(format!(
                "These files have {open} open {} that you postponed, and pdd.toml sets the limit {most}. With one more, they go \
                 before other new work.",
                if open == 1 { "problem" } else { "problems" }
            ));
        }
        Later { warnings }
    }
}

/// Each postponed problem whose date is over: `pdd ci` stops changes of its files.
fn late_problems(plan: &Plan, owner: &OwnerRules) -> Vec<String> {
    let Ok(today) = owner.today else { return vec![] };
    let late = plan
        .operations
        .iter()
        .filter_map(|o| Some((o, o.due.as_ref()?)))
        .filter(|(_, due)| day_number(due).is_ok_and(|d| d < today));
    late.map(|(o, due)| {
        format!("The postponed problem {} is late since {due}. Until it is solved, no change of these files can be merged: {}.", o.id, o.outputs.join(", "))
    })
    .collect()
}

fn of_finding(
    block: &str,
    name: &str,
    section: &Value,
    f: &Finding,
    is_unit: bool,
    owner: &OwnerRules,
    later: &Later,
) -> Value {
    let mut q = json!({
        "id": format!("{block}-finding-{}", f.number), "section": section, "kind": "decision",
        "title": format!("Finding {} about {name}", f.number),
        "question": "Is the reviewer right?", "said": f.text,
        "alternatives": ["Yes. Fix it.", "No. A rule or the task allows this."],
        "asks": { "2": [{ "name": "clause", "label": "Which rule, or which words of the task?" }] },
        "path": {
            "1": [if is_unit { "The unit goes back, and it is fixed" } else { "A new session fixes it" }, "The checks and the review run again"],
            "2": ["The finding is closed", "The next reviewer reads your reason"],
        },
    });
    // The core refuses a later date, so the page does not offer one.
    if let Some((first, last)) = owner.first_and_last_due() {
        if let Some(answers) = q["alternatives"].as_array_mut() {
            answers.push("Yes, but later.".into());
        }
        q["asks"]["3"] = json!([
            { "name": "reason", "label": "Why later?" },
            { "name": "due", "label": format!("Until which day? The last one is {last}."), "date": true, "min": first, "max": last },
        ]);
        q["path"]["3"] = json!(["It stays as it is for now", "You: remember the day, pdd does not remind you yet"]);
        if !is_unit {
            if let Some(asks) = q["asks"]["3"].as_array_mut() {
                asks.push(json!({ "name": "after", "label": "Must another task be finished first? Then write its id.", "may_be_empty": true }));
            }
            q["path"]["3"] = json!([
                "It stays as it is for now",
                "pdd makes it a task with this date",
                "The task starts by itself, at the latest a week before",
                "After the date, changes of the same files wait for it",
            ]);
        }
        if !later.warnings.is_empty() {
            q["items"] = json!(later.warnings);
        }
    }
    q
}

/// One card for each statement (proposal 0020): how strong it is, what it says, where that comes from, and a wrong version that
/// it rejects. The words are those of the headers, and nothing here checks them.
fn cards(repo: &Path, unit: &Unit, state: &UnitState, commit: &str) -> Result<Vec<Value>, String> {
    // The level rests on the gate of the last step that says something about each statement.
    let (level, why) = match state.at.stage.as_str() {
        "CodeReview" | "BranchCheck" => ("PROVEN ON CODE", "The gate unit-code passed: the code keeps to it."),
        _ => ("PROVEN ON MODEL", "It holds for the spec. No code is checked against it yet."),
    };
    let card = |(path, text): (String, String)| {
        let claim = header_words(&text, "claim")
            .map_or_else(|| format!("{path} does not say its claim. Read the file."), str::to_string);
        let code: String = text.split_inclusive('\n').filter(|l| !l.starts_with("// pdd-")).collect();
        let mut card = json!({ "level": level, "why": why, "claim": claim, "file": path, "text": shortened(code.trim(), 4 * LONGEST) });
        if let Some(source) = header_words(&text, "source") {
            card["source"] = source.into();
        }
        let mutant = state.rejected.get(&path).map(|m| file_text(repo, commit, m)).transpose()?.flatten();
        if let Some(idea) = mutant.as_deref().and_then(|m| header_words(m, "idea")) {
            card["wrong"] = idea.into();
        }
        Ok(card)
    };
    statements_of(repo, unit, commit)?.into_iter().map(card).collect()
}

fn of_approval(unit: &Unit, state: &UnitState, cards: Vec<Value>, is_merged: bool, stops: BTreeSet<String>) -> Group {
    let text = state.at.text;
    let id = format!("{}-text-{text}", unit.id);
    let branch = statements_branch(unit);
    let mut section = section(&id, format!("The unit {}", unit.id), &unit.purpose, &stops);
    let merge = if is_merged { "They are merged already.".into() } else { format!("They are on the branch {branch}.") };
    section["note"] = format!("{} {merge}", section["note"].as_str().unwrap_or_default()).into();
    let yes = if is_merged { "pdd uses your merge of them" } else { "You: merge the branch with the statements" };
    let mut question = json!({
        "id": id, "section": section["id"], "kind": "decision", "title": format!("The statements of {}", unit.id),
        "question": "Is each of these statements right, and is none missing?", "cards": cards,
        "alternatives": ["Yes. Each one is right.", "No. The statements must change.", "No. The spec behind them is wrong."],
        "asks": {
            "2": [{ "name": "why", "label": "Which one is wrong, or what is missing?" }],
            "3": [{ "name": "why", "label": "What is wrong in the spec?" }],
        },
        "path": {
            "1": [yes, "pdd checks the whole unit once more", "You: merge the code"],
            "2": ["A session changes the statements", "They are attacked and reviewed again", "You: read the new ones here"],
            "3": ["A session changes the spec", "New statements come from it", "You: read them here"],
        },
    });
    if !state.not_reviewed.is_empty() {
        question["items"] =
            state.not_reviewed.iter().map(|r| format!("NOBODY REVIEWED THIS. {r}")).collect::<Vec<_>>().into();
    }
    let wishes = vec![Wish::Approve, Wish::ChangeStatements, Wish::ChangeSpec];
    Group { about: About::Unit { unit: unit.id.clone(), text, wishes }, section, questions: vec![question], stops }
}

fn of_last_round(unit: &Unit, state: &UnitState, stops: BTreeSet<String>) -> Group {
    let text = state.at.text;
    let id = format!("{}-rounds-{text}", unit.id);
    let section = section(&id, format!("The unit {}", unit.id), &unit.purpose, &stops);
    let question = json!({
        "id": id, "section": section["id"], "kind": "decision", "title": format!("No attack round is left for {}", unit.id),
        "question": "The statements still accept wrong code. How does the unit go on?",
        "said": shortened(state.survivors.as_deref().unwrap_or("The log does not say which."), LONGEST),
        "alternatives": ["Allow all attack rounds again.", "The statements must change.", "The spec is wrong, or too big."],
        "asks": {
            "2": [{ "name": "why", "label": "What should change in them?" }],
            "3": [{ "name": "why", "label": "What should change in the spec?" }],
        },
        "path": {
            "1": ["A session closes these gaps", "The attack goes on"],
            "2": ["A session writes the statements again", "The attack starts from the beginning"],
            "3": ["A session writes the spec again", "Then the statements", "The attack starts from the beginning"],
        },
    });
    let wishes = vec![Wish::MoreRounds, Wish::ChangeStatements, Wish::ChangeSpec];
    Group { about: About::Unit { unit: unit.id.clone(), text, wishes }, section, questions: vec![question], stops }
}

impl Waiting {
    pub fn questions(&self) -> usize {
        self.groups.iter().map(|g| g.questions.len()).sum()
    }

    /// Each operation and unit with an open question.
    pub(crate) fn waits_for_owner(&self) -> BTreeSet<String> {
        let name = |g: &Group| match &g.about {
            // A step of a unit has the name of the unit before its dot.
            About::Block { operation, .. } => operation.split('.').next().unwrap_or_default().to_string(),
            About::Unit { unit, .. } => unit.clone(),
        };
        self.groups.iter().map(name).collect()
    }

    /// The groups of the first page. The order stays, and a block with more than seven findings gets a page of its own.
    fn first_page(&self) -> &[Group] {
        let mut sum = 0;
        let fits = |g: &&Group| {
            sum += g.questions.len();
            sum <= MOST
        };
        &self.groups[..self.groups.iter().take_while(fits).count().max(1).min(self.groups.len())]
    }

    fn as_questionnaire(&self) -> Value {
        let page = self.first_page();
        let questions: Vec<&Value> = page.iter().flat_map(|g| &g.questions).collect();
        let later = self.questions() - questions.len();
        let mut intro = "The question that stops the most work comes first. pdd copied the words of the sessions, and nobody checked \
                         them. When no answer fits, ask in the chat."
            .to_string();
        match later {
            0 => {}
            1 => intro += " One more comes on the next page, after you answered these.",
            n => intro += &format!(" {n} more come on the next page, after you answered these."),
        }
        // The browser keeps answers under this id, so other questions need another one.
        let ids: Vec<&str> = questions.iter().filter_map(|q| q["id"].as_str()).collect();
        json!({
            "id": ids.join(" "), "written_by": "pdd", "title": "What pdd needs from you",
            "subtitle": format!("{} {}", ids.len(), if ids.len() == 1 { "question" } else { "questions" }),
            "source": "pdd questions", "intro": intro, "waiting": self.merges,
            "section": page.iter().map(|g| &g.section).collect::<Vec<_>>(), "question": questions,
        })
    }

    /// Write the page to a new directory outside the repository. `None` when there is no question.
    pub fn write_page(&self, repo: &Path, directory: &Path) -> Result<Option<Page>, String> {
        if self.groups.is_empty() {
            return Ok(None);
        }
        let failed = |e: std::io::Error| format!("{}: {e}", directory.display());
        is_outside(repo, directory)?;
        fs::create_dir(directory).map_err(failed)?;
        let data = self.as_questionnaire();
        let toml = directory.join("questions.toml");
        fs::write(&toml, toml::to_string(&data).map_err(|e| e.to_string())?).map_err(failed)?;
        render(&toml)?;
        let questions = data["question"].as_array().map_or(0, Vec::len);
        Ok(Some(Page { html: toml.with_extension("html"), toml, questions, later: self.questions() - questions }))
    }
}

/// A page in the repository would look like a change by a session. `path` need not exist, but its directory must.
pub(crate) fn is_outside(repo: &Path, path: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let repo = fs::canonicalize(repo).map_err(failed)?;
    if fs::canonicalize(parent).map_err(failed)?.starts_with(&repo) {
        return Err(format!(
            "{} is in the repository, where pdd would take it for a change by a session: name another \
                            directory",
            path.display()
        ));
    }
    Ok(())
}

/// Make the page with the script that this program holds.
pub(crate) fn render(toml: &Path) -> Result<(), String> {
    let no_python = |e| format!("the page needs the program python3, version 3.11 or later: {e}");
    let mut child = Command::new("python3")
        // Isolated, so no file of the current directory runs instead of a module.
        .args(["-I", "-"])
        .arg(toml)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(no_python)?;
    // An error here means that python3 ended early, and then its own words say why.
    let _ = child.stdin.take().map(|mut i| i.write_all(RENDER.as_bytes()));
    let out = child.wait_with_output().map_err(no_python)?;
    if out.status.success() && file_sha256(&toml.with_extension("html")).is_some() {
        return Ok(());
    }
    Err(format!("the page was not made: {}", String::from_utf8_lossy(&out.stderr).trim()))
}

/// One answer of the page.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    question: String,
    /// The number of the answer, from 1. An open question has 0.
    pick: usize,
    #[serde(default)]
    words: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenLine {
    pdd_answers: Vec<Given>,
}

/// What the text of the page decides.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FromPage {
    pub answers: Vec<Answer>,
    pub decisions: Vec<UnitDecision>,
    /// Why some of it decides nothing.
    pub problems: Vec<String>,
}

/// Read the text that the owner copied from the page.
pub fn read_answers(waiting: &Waiting, text: &str) -> Result<FromPage, String> {
    let mut lines = text.lines().map(str::trim).filter(|l| l.starts_with("{\"pdd_answers\""));
    let line = lines.next().ok_or("the text has no line for pdd: copy the whole answer from the page")?;
    if lines.next().is_some() {
        return Err("the text has two lines for pdd: give the answers of one page at a time".into());
    }
    let given: GivenLine = serde_json::from_str(line).map_err(|e| format!("the line for pdd is damaged: {e}"))?;
    let mut left: BTreeMap<String, Given> = BTreeMap::new();
    for g in given.pdd_answers {
        if let Some(twice) = left.insert(g.question.clone(), g) {
            return Err(format!("the line for pdd answers {} twice", twice.question));
        }
    }
    let mut out = FromPage::default();
    for group in &waiting.groups {
        let ids: Vec<&str> = group.questions.iter().filter_map(|q| q["id"].as_str()).collect();
        let mine: Vec<Given> = ids.iter().filter_map(|id| left.remove(*id)).collect();
        if mine.is_empty() {
            continue;
        }
        let whole = if mine.len() < ids.len() {
            Err(format!(
                "{} of {} findings have no decision, and pdd needs all of them at once",
                ids.len() - mine.len(),
                ids.len()
            ))
        } else {
            group.about.decided(&mine, &mut out)
        };
        if let Err(why) = whole {
            out.problems.push(format!("{}: {why}", group.section["title"].as_str().unwrap_or_default()));
        }
    }
    let old = left
        .into_keys()
        .map(|id| format!("{id}: this question is not open any more. It was answered, or the work went on"));
    out.problems.extend(old);
    Ok(out)
}

impl About {
    fn decided(&self, given: &[Given], out: &mut FromPage) -> Result<(), String> {
        let word = |g: &Given, name: &str| {
            let word = g.words.get(name).map(|w| w.trim()).filter(|w| !w.is_empty());
            word.map(str::to_string).ok_or_else(|| "an answer needs words, and they are missing".to_string())
        };
        match self {
            About::Unit { unit, text, wishes } => {
                let g = &given[0];
                let decision = *g.pick.checked_sub(1).and_then(|i| wishes.get(i)).ok_or("there is no such answer")?;
                let why = if decision.needs_why() { word(g, "why")? } else { String::new() };
                out.decisions.push(UnitDecision { unit: unit.clone(), text: *text, decision, why });
            }
            About::Block { operation, block, findings, is_question } => {
                let mut answer =
                    Answer { operation: operation.clone(), block: *block, text: String::new(), findings: vec![] };
                if findings.is_empty() {
                    answer.text = match (is_question, given[0].pick) {
                        (true, 0) | (false, 2) => word(&given[0], "text")?,
                        (false, 1) => TRY_AGAIN.into(),
                        _ => return Err("there is no such answer".into()),
                    };
                }
                for (f, g) in findings.iter().zip(given) {
                    let number = f.number;
                    answer.findings.push(match g.pick {
                        1 => Decision::Accepted { number },
                        2 => Decision::Rejected { number, clause: word(g, "clause")? },
                        3 => {
                            let after = g.words.get("after").map_or("", String::as_str);
                            let after =
                                after.split([',', ' ', '\n']).filter(|n| !n.is_empty()).map(str::to_string).collect();
                            Decision::Deferred { number, reason: word(g, "reason")?, due: word(g, "due")?, after }
                        }
                        _ => return Err("there is no such answer".into()),
                    });
                }
                out.answers.push(answer);
            }
        }
        Ok(())
    }
}
