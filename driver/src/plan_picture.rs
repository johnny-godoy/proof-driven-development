//! `pdd plan`: a picture of the plan. The whole plan is a page, and the part around one step is text that GitHub and GitLab draw.
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It only reads. The tasks and the units come from the commit `HEAD`, and
//! what they do now comes from the records of the driver. A step that has no task or unit yet comes from `plan/steps.toml`, where a
//! person or an agent wrote it, also its state.

use crate::config::{check_toml, Config};
use crate::operation::OpRecord;
use crate::postponed::share;
use crate::questions::{is_outside, waiting};
use crate::repair::parent_of;
use crate::run::load_records;
use crate::unit_branch::directories;
use crate::unit_state::{file_text, parse_unit, unit_ids, unit_states, unit_text};
use crate::waits::{is_in, is_merged, read_plan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const STEPS_SCHEMA: &str = include_str!("../../.pdd/schemas/steps.schema.json");
pub(crate) const STEPS: &str = "plan/steps.toml";
const PAGE: &str = include_str!("plan_page.html");
/// The picture of a pull request has at most this many boxes on each side.
const MOST: usize = 5;

/// What a box of the picture is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Done,
    /// A session or a person works on it.
    Now,
    /// It waits for an answer or a merge by the owner.
    You,
    /// Everything before it is done.
    Next,
    /// Something before it is not done.
    Waits,
}

impl State {
    /// The sign and the word, so that nobody needs the color.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            State::Done => ("✓", "done"),
            State::Now => ("▶", "in work"),
            State::You => ("●", "waits for you"),
            State::Next => ("○", "can start"),
            State::Waits => ("…", "waits"),
        }
    }
}

/// One box: a step, a task or a unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub about: String,
    /// "step", "task", "unit", "postponed problem" or "task that pdd added".
    pub kind: &'static str,
    pub state: State,
    pub after: Vec<String>,
    /// How many boxes are on the longest way to this one.
    pub row: usize,
    #[serde(skip)]
    outputs: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Steps {
    title: String,
    step: Vec<Step>,
}

#[derive(Debug, Deserialize)]
pub struct Step {
    id: String,
    title: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    after: Vec<String>,
    state: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Picture {
    pub title: String,
    pub nodes: Vec<Node>,
}

fn words_of(id: &str) -> String {
    let text = id.replace('-', " ");
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

fn shortened(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{} …", &text[..at]),
        None => text,
    }
}

/// Read the text of `plan/steps.toml`.
pub fn read_steps(text: &str) -> Result<Steps, String> {
    let json = check_toml(Path::new(STEPS), text, STEPS_SCHEMA).map_err(|p| format!("{STEPS}: {}", p[0].reason))?;
    serde_json::from_value(json).map_err(|e| format!("{STEPS}: {e}"))
}

/// Read the plan of the commit `HEAD` and what each part of it does now.
pub fn picture(repo: &Path, config: &Config) -> Result<Picture, String> {
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let plan = read_plan(repo)?;
    let base = &plan.commit;
    let records = load_records(repo)?;
    let asks = waiting(repo, config)?.waits_for_owner();
    let mut nodes = Vec::new();
    let node = |id: &str, title: String, about: &str, kind, state, after: &[String], outputs: &[String]| Node {
        id: id.into(),
        title,
        about: shortened(about, 400),
        kind,
        state,
        after: after.to_vec(),
        row: 0,
        outputs: outputs.to_vec(),
    };
    for op in &plan.operations {
        let state = match records.get(&op.id) {
            Some(r) if is_merged(repo, r, base) || r.state == "Cancelled" => State::Done,
            Some(r) if r.state == "Done" && (r.last_commit == r.base || parent_of(&records, &op.id).is_some()) => {
                State::Done
            }
            Some(r) if r.state == "Done" || r.state == "Blocked" => State::You,
            Some(r) if r.base.is_some() => State::Now,
            _ => State::Next,
        };
        let kind = match (&op.due, &op.repairs) {
            (Some(_), _) => "postponed problem",
            (None, Some(_)) => "task that pdd added",
            _ => "task",
        };
        let about = op.due.as_ref().map_or(op.task.clone(), |due| format!("Until {due}. {}", op.task));
        nodes.push(node(
            &op.id,
            words_of(&op.id),
            &about,
            kind,
            state,
            &[&op.after[..], &op.after_units].concat(),
            &op.outputs,
        ));
    }
    let states = unit_states(repo)?;
    for id in unit_ids(repo, base)? {
        let Some(text) = unit_text(repo, base, &id)? else { continue };
        let unit = parse_unit(&id, &text)?;
        let state = match states.get(&id) {
            Some(s) if s.at.stage == "Done" => {
                if is_in(repo, &s.commit, base) {
                    State::Done
                } else {
                    State::You
                }
            }
            _ if asks.contains(&id) => State::You,
            Some(_) => State::Now,
            None => State::Next,
        };
        nodes.push(node(&id, words_of(&id), &unit.purpose, "unit", state, &unit.after, &directories(&unit)));
    }
    let mut title = "The plan".to_string();
    if let Some(text) = file_text(repo, base, STEPS)? {
        let steps = read_steps(&text)?;
        title = steps.title;
        for s in &steps.step {
            let state = match s.state.as_deref() {
                Some("done") => State::Done,
                Some("now") => State::Now,
                Some("you") => State::You,
                _ => State::Next,
            };
            nodes.push(node(&s.id, s.title.clone(), &s.about, "step", state, &s.after, &[]));
        }
    }
    Ok(Picture { title, nodes: in_rows(nodes)? })
}

/// Give each box its row, and say which open ones must wait. A name that is not there or a circle is a mistake in the files.
fn in_rows(mut nodes: Vec<Node>) -> Result<Vec<Node>, String> {
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if at.insert(n.id.clone(), i).is_some() {
            return Err(format!("the plan has two parts with the id '{}'", n.id));
        }
    }
    for n in &nodes {
        if let Some(gone) = n.after.iter().find(|a| !at.contains_key(*a)) {
            return Err(format!("'{}' comes after '{gone}', which is not in the plan", n.id));
        }
    }
    let mut placed: BTreeMap<String, usize> = BTreeMap::new();
    while placed.len() < nodes.len() {
        let ready: Vec<usize> = (0..nodes.len())
            .filter(|i| !placed.contains_key(&nodes[*i].id) && nodes[*i].after.iter().all(|a| placed.contains_key(a)))
            .collect();
        if ready.is_empty() {
            let left: Vec<&str> = nodes.iter().filter(|n| !placed.contains_key(&n.id)).map(|n| n.id.as_str()).collect();
            return Err(format!("these parts of the plan wait for each other: {}", left.join(", ")));
        }
        for i in ready {
            let row = nodes[i].after.iter().map(|a| placed[a] + 1).max().unwrap_or(0);
            let is_free = nodes[i].after.iter().all(|a| nodes[at[a]].state == State::Done);
            if nodes[i].state == State::Next && !is_free {
                nodes[i].state = State::Waits;
            }
            nodes[i].row = row;
            placed.insert(nodes[i].id.clone(), row);
        }
    }
    nodes.sort_by(|a, b| (a.row, a.state).cmp(&(b.row, b.state)));
    Ok(nodes)
}

impl Picture {
    /// Add the problems that the owner postponed in this work. They are not in the plan before the merge.
    pub(crate) fn with_postponed(mut self, record: &OpRecord) -> Picture {
        for p in &record.postponed {
            if self.get(&p.id).is_some() {
                continue;
            }
            let after = [vec![record.operation.clone()], p.after.clone()].concat();
            self.nodes.push(Node {
                id: p.id.clone(),
                title: words_of(&p.id),
                about: String::new(),
                kind: "postponed problem",
                state: State::Waits,
                after,
                row: 0,
                outputs: vec![],
            });
        }
        self
    }

    fn get(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The part of the plan around these boxes, as Markdown with a Mermaid picture, and the same in words. What comes right before
    /// and right after, and what is open and has a file in common.
    pub fn near(&self, here: &[String]) -> Result<String, String> {
        for id in here {
            self.get(id).ok_or(format!("the plan has no step, task or unit '{id}'"))?;
        }
        let mine: Vec<&Node> = self.nodes.iter().filter(|n| here.contains(&n.id)).collect();
        let is_mine = |n: &&Node| here.contains(&n.id);
        let before: Vec<&Node> =
            self.nodes.iter().filter(|n| !is_mine(n) && mine.iter().any(|m| m.after.contains(&n.id))).collect();
        let after: Vec<&Node> =
            self.nodes.iter().filter(|n| !is_mine(n) && n.after.iter().any(|a| here.contains(a))).collect();
        let is_shown = |n: &&Node| before.iter().chain(&after).any(|o| o.id == n.id);
        let is_open = |n: &&Node| n.state != State::Done;
        let beside: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| !is_mine(n) && !is_shown(n) && is_open(n) && mine.iter().any(|m| share(&m.outputs, &n.outputs)))
            .collect();
        let mut out = String::from("```mermaid\nflowchart LR\n");
        let mut names: BTreeMap<&str, String> = BTreeMap::new();
        let mut words = Vec::new();
        for (what, list, class) in [
            ("This pull request", &mine, "here"),
            ("Before it", &before, ""),
            ("After it", &after, ""),
            ("With the same files", &beside, ""),
        ] {
            // What is still open comes first, because the reader may have to do something about it.
            let mut list = list.clone();
            list.sort_by_key(|n| n.state == State::Done);
            let shown = if class.is_empty() { &list[..list.len().min(MOST)] } else { &list[..] };
            for n in shown {
                let name = format!("n{}", names.len());
                let (sign, _) = n.state.words();
                let label =
                    if class.is_empty() { format!("{sign} {}", in_mermaid(&n.title)) } else { in_mermaid(&n.title) };
                let class = if class.is_empty() { format!("{:?}", n.state).to_lowercase() } else { class.into() };
                out += &format!("  {name}[\"{label}\"]:::{class}\n");
                names.insert(&n.id, name);
            }
            let said = shown.iter().map(|n| {
                if class.is_empty() {
                    format!("{} ({})", crate::pull_request::plain(&n.title), n.state.words().1)
                } else {
                    crate::pull_request::plain(&n.title)
                }
            });
            let mut said: Vec<String> = said.collect();
            if list.len() > shown.len() {
                said.push(format!("{} more", list.len() - shown.len()));
            }
            if !said.is_empty() {
                words.push(format!("**{what}:** {}.", said.join(", ")));
            }
        }
        let mut lines = BTreeSet::new();
        for n in self.nodes.iter().filter(|n| names.contains_key(n.id.as_str())) {
            for a in
                n.after.iter().filter(|a| names.contains_key(a.as_str()) && (here.contains(a) || here.contains(&n.id)))
            {
                lines.insert(format!("  {} --> {}\n", names[a.as_str()], names[n.id.as_str()]));
            }
        }
        for n in beside.iter().take(MOST) {
            let mine = mine.iter().find(|m| share(&m.outputs, &n.outputs)).map_or("n0", |m| &names[m.id.as_str()]);
            lines.insert(format!("  {mine} -. same files .- {}\n", names[n.id.as_str()]));
        }
        out.extend(lines);
        // Dark text on a light box, so the picture can be read in both themes of GitHub.
        for (class, style) in [
            ("here", "fill:#1c6f9e,stroke:#10223a,stroke-width:4px,color:#ffffff"),
            ("done", "fill:#dff0df,stroke:#2c6b2f,color:#10223a"),
            ("now", "fill:#d9eefb,stroke:#1c6f9e,color:#10223a"),
            ("you", "fill:#ffe6d1,stroke:#a84300,stroke-width:3px,color:#10223a"),
            ("next", "fill:#ffffff,stroke:#10223a,color:#10223a"),
            ("waits", "fill:#eef1f4,stroke:#66798c,stroke-dasharray:5 4,color:#10223a"),
        ] {
            if out.contains(&format!(":::{class}\n")) {
                out += &format!("  classDef {class} {style}\n");
            }
        }
        Ok(format!("{out}```\n\n{}\n", words.join(" ")))
    }

    /// Whether the picture around this box shows more than the box.
    pub(crate) fn has_neighbours(&self, id: &str) -> bool {
        self.get(id).is_some_and(|m| {
            !m.after.is_empty()
                || self.nodes.iter().any(|n| {
                    n.after.iter().any(|a| a == id)
                        || (n.id != id && n.state != State::Done && share(&m.outputs, &n.outputs))
                })
        })
    }

    /// Write the page with the whole plan to a new directory outside the repository.
    pub fn write_page(&self, repo: &Path, directory: &Path) -> Result<PathBuf, String> {
        is_outside(repo, directory)?;
        let failed = |e: std::io::Error| format!("{}: {e}", directory.display());
        fs::create_dir(directory).map_err(failed)?;
        // The text of a task must not end the script of the page.
        let data = serde_json::to_string(self).map_err(|e| e.to_string())?.replace('<', "\\u003c");
        let file = directory.join("plan.html");
        fs::write(&file, PAGE.replace("{{DATA}}", &data)).map_err(failed)?;
        Ok(file)
    }

    pub fn count(&self, state: State) -> usize {
        self.nodes.iter().filter(|n| n.state == state).count()
    }
}

/// A text in a box of Mermaid, which reads some signs as its own language.
fn in_mermaid(text: &str) -> String {
    let mut out = String::new();
    for c in shortened(text, 70).chars() {
        match c {
            c if c.is_alphanumeric() || " .,:-…".contains(c) => out.push(c),
            c => out += &format!("#{};", c as u32),
        }
    }
    out
}

/// The part of the text of a pull request that shows where the work is in the plan. Nothing for work that stands alone. A mistake in
/// the plan must not stop finished work, so the text names it instead.
pub(crate) fn in_pull_request(repo: &Path, config: &Config, id: &str, record: Option<&OpRecord>) -> String {
    let drawn = picture(repo, config).and_then(|all| {
        let all = match record {
            Some(record) => all.with_postponed(record),
            None => all,
        };
        if all.has_neighbours(id) {
            all.near(&[id.to_string()]).map(Some)
        } else {
            Ok(None)
        }
    });
    match drawn {
        Ok(None) => String::new(),
        Ok(Some(text)) => format!("\n## Where this is in the plan\n\n{text}"),
        Err(why) => format!(
            "\n## Where this is in the plan\n\npdd cannot draw the plan: {}\n",
            crate::pull_request::plain(&why)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, after: &[&str], state: State) -> Node {
        let after = after.iter().map(|a| a.to_string()).collect();
        Node {
            id: id.into(),
            title: words_of(id),
            about: String::new(),
            kind: "step",
            state,
            after,
            row: 0,
            outputs: vec![],
        }
    }

    #[test]
    fn a_box_waits_until_everything_before_it_is_done() {
        let rows = in_rows(vec![
            node("last", &["b", "a"], State::Next),
            node("a", &[], State::Done),
            node("b", &["a"], State::Next),
            node("c", &["a"], State::You),
        ])
        .unwrap();
        let said: Vec<(&str, usize, State)> = rows.iter().map(|n| (n.id.as_str(), n.row, n.state)).collect();
        assert_eq!(
            said,
            [("a", 0, State::Done), ("c", 1, State::You), ("b", 1, State::Next), ("last", 2, State::Waits)]
        );
    }

    #[test]
    fn a_circle_an_unknown_name_and_a_repeated_id_are_mistakes() {
        for (nodes, why) in [
            (vec![node("a", &["b"], State::Next), node("b", &["a"], State::Next)], "wait for each other: a, b"),
            (vec![node("a", &["gone"], State::Next)], "after 'gone', which is not in the plan"),
            (vec![node("a", &[], State::Next), node("a", &[], State::Next)], "two parts with the id 'a'"),
        ] {
            assert!(in_rows(nodes).unwrap_err().contains(why), "{why}");
        }
    }

    #[test]
    fn the_part_around_a_box_has_only_its_neighbours_and_no_sign_of_mermaid_from_a_title() {
        let mut nodes = vec![
            node("before", &[], State::Done),
            node("here", &["before"], State::Now),
            node("far", &["n0"], State::Waits),
        ];
        nodes.extend((0..7).map(|n| node(&format!("n{n}"), &["here"], State::Waits)));
        nodes[0].title = "A \"title\"] --> end; <b>".into();
        let text = Picture { title: String::new(), nodes }.near(&["here".into()]).unwrap();
        assert!(!text.contains("Far") && text.contains("2 more"), "{text}");
        assert!(text.contains("[\"✓ A #34;title#34;#93; --#62; end#59; #60;b#62;\"]"), "{text}");
        assert_eq!(text.matches(" --> ").count(), 6, "{text}");
    }
}
