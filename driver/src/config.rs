//! Reading `pdd.toml` and the gate files, and checking each one against its schema in `.pdd/schemas/`.
//!
//! This is I/O outside the verified core (proposal 0009, SAMPLED ON CODE). It decides nothing: the plan and the
//! retry budgets come from the core, in `start.rs`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The schemas, as committed. The driver checks each file against the schema of the same commit.
const PDD_SCHEMA: &str = include_str!("../../.pdd/schemas/pdd.schema.json");
const GATE_SCHEMA: &str = include_str!("../../.pdd/schemas/gate.schema.json");
const OPERATION_SCHEMA: &str = include_str!("../../.pdd/schemas/operation.schema.json");
const UNIT_SCHEMA: &str = include_str!("../../.pdd/schemas/unit.schema.json");

/// `pdd.toml`, after its schema check. Only the tables that the driver reads so far.
#[derive(Debug, Default, Deserialize)]
pub struct Project {
    #[serde(default)]
    pub budgets: Budgets,
    #[serde(default)]
    pub worker: Worker,
    #[serde(default)]
    pub humans: Humans,
    #[serde(default)]
    pub review: Review,
    #[serde(default)]
    pub pool: Pool,
    #[serde(default)]
    pub plan: PlanRules,
    #[serde(default)]
    pub plugin: PluginSource,
    #[serde(default)]
    pub protected: Protected,
    pub commits: Option<Commits>,
    #[serde(default, rename = "loop")]
    pub unit_loop: UnitLoop,
}

/// The table `[protected]`: the files that the project protects itself (proposal 0021, section 6).
#[derive(Debug, Default, Clone, Deserialize)]
pub struct Protected {
    /// A name that ends in `/` is a directory.
    pub paths: Vec<String>,
}

/// The table `[commits]` (proposal 0021, section 8).
#[derive(Debug, Clone, Deserialize)]
pub struct Commits {
    /// The most lines that a commit adds and removes together, unless its message gives a reason. The schema refuses 0.
    pub most_lines: u32,
}

/// Whether a list of paths, as in `[protected]` or in `harmless` of a gate file, names this file.
pub(crate) fn lists(paths: &[String], file: &str) -> bool {
    paths.iter().any(|p| if p.ends_with('/') { file.starts_with(p.as_str()) } else { file == p })
}

/// The table `[loop]`: the loop of a unit (proposal 0014).
#[derive(Debug, Clone, Deserialize)]
pub struct UnitLoop {
    /// How many attack rounds may run before the driver asks the owner. The schema refuses 0.
    #[serde(default = "five_rounds")]
    pub attack_rounds: u32,
}

fn five_rounds() -> u32 {
    5
}

impl Default for UnitLoop {
    fn default() -> Self {
        UnitLoop { attack_rounds: five_rounds() }
    }
}

/// The table `[plan]`: what pdd may do with the plan by itself (proposal 0023).
#[derive(Debug, Default, Clone, Deserialize)]
pub struct PlanRules {
    pub planner: Option<bool>,
    pub max_new_tasks: Option<u64>,
}

impl PlanRules {
    pub(crate) fn has_planner(&self) -> bool {
        self.planner.unwrap_or(true)
    }

    /// Decision 0015: "Four, and then it asks me."
    pub(crate) fn most_new_tasks(&self) -> u64 {
        self.max_new_tasks.unwrap_or(4)
    }
}

/// The table `[plugin]`: where the agent files come from (proposal 0012, part 1).
#[derive(Debug, Default, Clone, Deserialize)]
pub struct PluginSource {
    /// A directory of this repository that holds the plugin. Without it, the driver takes the installed plugin.
    pub directory: Option<String>,
}

/// The table `[pool]` (proposal 0011, section 3).
#[derive(Debug, Clone, Deserialize)]
pub struct Pool {
    /// At most this many worker and reviewer sessions run at once. The schema refuses 0 (decision 0010).
    #[serde(default = "one_session")]
    pub sessions: u32,
}

fn one_session() -> u32 {
    1
}

impl Default for Pool {
    fn default() -> Self {
        Pool { sessions: one_session() }
    }
}

/// The tables `[humans.<name>]`. The driver reads the owner's time zone, for the day that "today" is.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct Humans {
    pub owner: Option<Human>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Human {
    /// A name of the IANA time zone database, for example "America/Santiago".
    pub time_zone: String,
}

/// The table `[review]`.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct Review {
    /// The longest time, in days, that a finding may be deferred.
    pub max_deferral_days: Option<u32>,
    /// From how many open problems with the same files the page warns, and their fixes go first. Without it, no number does.
    pub max_open_deferrals_per_area: Option<u32>,
    /// Whether a reviewer session reads each change. Without the field, it does.
    pub reviewer: Option<bool>,
}

impl Review {
    pub(crate) fn has_reviewer(&self) -> bool {
        self.reviewer.unwrap_or(true)
    }
}

/// The table `[worker]`: how the driver starts a worker session. The driver uses the `claude` command, not the
/// Agent SDK, so sessions run on the owner's Claude Code subscription (proposal 0009).
#[derive(Debug, Clone, Deserialize)]
pub struct Worker {
    /// The program and its arguments. The driver adds one argument, the prompt that names the brief.
    #[serde(default = "default_worker_command")]
    pub command: Vec<String>,
    /// The longest time one session may run before the driver kills it.
    #[serde(default = "default_worker_timeout")]
    pub timeout_seconds: u64,
    #[serde(default)]
    pub place: Place,
}

/// Where the sessions run (proposal 0024).
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// On the computer of the driver, started with the command.
    #[default]
    Here,
    /// Each one in a cloud session of its own.
    Cloud,
}

fn default_worker_command() -> Vec<String> {
    ["claude", "-p", "--output-format", "json"].iter().map(|s| s.to_string()).collect()
}

fn default_worker_timeout() -> u64 {
    3600
}

impl Default for Worker {
    fn default() -> Self {
        Worker { command: default_worker_command(), timeout_seconds: default_worker_timeout(), place: Place::Here }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Budgets {
    /// TOML gives the keys of a table in its file order only through `toml::Table`; a `BTreeMap` sorts them. The
    /// core reads the table as a list, and a TOML table cannot name a key twice, so the order does not change a
    /// budget.
    #[serde(default)]
    pub retries: BTreeMap<String, u32>,
}

/// One gate file, after its schema check.
#[derive(Debug, Clone, Deserialize)]
pub struct GateFile {
    pub name: String,
    pub kinds: Vec<String>,
    pub when: String,
    pub cost_rank: u32,
    pub command: Vec<String>,
    pub inputs: Vec<String>,
    pub negative_controls: Vec<String>,
    /// Files whose change cannot change what the gate says. Only `pdd ci` reads it. A name that ends in `/` is a directory.
    #[serde(default)]
    pub harmless: Vec<String>,
    /// The file it came from, for messages.
    #[serde(skip)]
    pub path: PathBuf,
}

/// One operation file, `plan/operations/<id>.toml`, after its schema check: what one operation must do (proposal 0010,
/// part 1).
#[derive(Debug, Clone, Deserialize)]
pub struct Operation {
    pub id: String,
    pub kind: String,
    pub position: String,
    pub task: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// The operations that must be Done and merged before this one starts (proposal 0011, section 1).
    #[serde(default)]
    pub after: Vec<String>,
    /// For a postponed problem that is open: its last day, why it waits, and the operation that it was found in.
    pub due: Option<String>,
    pub reason: Option<String>,
    /// Without a date: the stuck operation that the planner made this one for.
    pub repairs: Option<String>,
    /// Of `after`: the tasks that a planner made this one wait for (proposal 0023). The operation file does not name them.
    #[serde(skip)]
    pub added_waits: Vec<String>,
    /// The units that a planner made this one wait for.
    #[serde(skip)]
    pub after_units: Vec<String>,
    /// For a step of a unit, which the driver makes itself. An operation file has none.
    #[serde(skip)]
    pub step: Option<Box<crate::unit_state::UnitStep>>,
}

/// One unit file, `plan/units/<id>.toml`, after its schema check: what one unit is (proposal 0014). The driver makes the
/// steps of the unit from it.
#[derive(Debug, Clone, Deserialize)]
pub struct Unit {
    pub id: String,
    pub purpose: String,
    /// The files that the spec is written from.
    pub requirements: Vec<String>,
    /// The directory of the spec, the proofs and the code.
    pub directory: String,
    pub functions: Vec<String>,
    /// Other files that every position of the unit may read.
    #[serde(default)]
    pub inputs: Vec<String>,
    /// The units that must be finished and merged before this one starts.
    #[serde(default)]
    pub after: Vec<String>,
}

/// Check the text of an operation file. Its id must be its file name, so a file cannot stand for another operation.
pub fn read_operation(path: &Path, text: &str) -> Result<Operation, Vec<Problem>> {
    let op = read_named(path, text, OPERATION_SCHEMA, |op: &Operation| &op.id)?;
    if let Some(due) = &op.due {
        crate::answer::day_number(due).map_err(|why| vec![problem(path, format!("due: {why}"))])?;
    }
    Ok(op)
}

/// Check the text of a unit file. Its id must be its file name, as for an operation file.
pub fn read_unit(path: &Path, text: &str) -> Result<Unit, Vec<Problem>> {
    read_named(path, text, UNIT_SCHEMA, |unit: &Unit| &unit.id)
}

fn read_named<T: serde::de::DeserializeOwned>(
    path: &Path,
    text: &str,
    schema: &str,
    id: impl Fn(&T) -> &String,
) -> Result<T, Vec<Problem>> {
    let json = check_toml(path, text, schema)?;
    let read: T = serde_json::from_value(json)
        .map_err(|e| vec![problem(path, format!("schema passed but the driver cannot read it: {e}"))])?;
    if path.file_stem().and_then(|s| s.to_str()) != Some(id(&read).as_str()) {
        return Err(vec![problem(path, format!("the id '{}' is not the file name", id(&read)))]);
    }
    Ok(read)
}

/// Check the text of a `pdd.toml`. `path` is for messages.
pub(crate) fn read_project(path: &Path, text: &str) -> Result<Project, Vec<Problem>> {
    let json = check_toml(path, text, PDD_SCHEMA)?;
    serde_json::from_value(json)
        .map_err(|e| vec![problem(path, format!("schema passed but the driver cannot read it: {e}"))])
}

/// Everything the driver read at start, in a fixed order: the gate files sorted by file name.
#[derive(Debug)]
pub struct Config {
    pub project: Project,
    pub gates: Vec<GateFile>,
}

/// A reason to stop before any agent starts. `file` names the file, `reason` says what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Problem {
    pub file: String,
    pub reason: String,
}

fn problem(file: &Path, reason: impl Into<String>) -> Problem {
    Problem { file: file.display().to_string(), reason: reason.into() }
}

/// Read one TOML file and check it against `schema`. Returns the file as JSON for deserializing.
fn read_checked(path: &Path, schema: &str) -> Result<serde_json::Value, Vec<Problem>> {
    let text = fs::read_to_string(path).map_err(|e| vec![problem(path, format!("cannot read: {e}"))])?;
    check_toml(path, &text, schema)
}

/// Check the text of one TOML file against `schema`. `path` is for messages.
pub(crate) fn check_toml(path: &Path, text: &str, schema: &str) -> Result<serde_json::Value, Vec<Problem>> {
    let value: toml::Value = toml::from_str(text).map_err(|e| vec![problem(path, format!("not valid TOML: {e}"))])?;
    let json =
        serde_json::to_value(value).map_err(|e| vec![problem(path, format!("not representable as JSON: {e}"))])?;
    let schema: serde_json::Value = serde_json::from_str(schema).expect("the committed schema is valid JSON");
    let validator = jsonschema::validator_for(&schema).expect("the committed schema is a valid JSON schema");
    let errors: Vec<Problem> =
        validator.iter_errors(&json).map(|e| problem(path, format!("schema: {e} at '{}'", e.instance_path))).collect();
    if errors.is_empty() {
        Ok(json)
    } else {
        Err(errors)
    }
}

/// Read `pdd.toml` and every `.pdd/gates/*.toml` under `repo`, check each against its schema, and check that no two
/// gate files share a name (decision 0007: names are unique across all gate files) and that each gate names the
/// repository's scripts through `{base}` (proposal 0010, part 2). Reports every problem, not only
/// the first, so the owner fixes them in one round.
pub fn load(repo: &Path) -> Result<Config, Vec<Problem>> {
    let mut problems = Vec::new();

    let pdd = repo.join("pdd.toml");
    let project = match read_checked(&pdd, PDD_SCHEMA) {
        Ok(json) => serde_json::from_value(json).unwrap_or_else(|e| {
            problems.push(problem(&pdd, format!("schema passed but the driver cannot read it: {e}")));
            Project::default()
        }),
        Err(mut p) => {
            problems.append(&mut p);
            Project::default()
        }
    };

    let dir = repo.join(".pdd").join("gates");
    let mut paths: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(_) => Vec::new(),
    };
    paths.sort();

    let mut gates = Vec::new();
    for path in &paths {
        match read_checked(path, GATE_SCHEMA) {
            Ok(json) => match serde_json::from_value::<GateFile>(json) {
                Ok(mut gate) => {
                    gate.path = path.clone();
                    gates.push(gate);
                }
                Err(e) => problems.push(problem(path, format!("schema passed but the driver cannot read it: {e}"))),
            },
            Err(mut p) => problems.append(&mut p),
        }
    }

    let mut first_file: BTreeMap<&str, &Path> = BTreeMap::new();
    for gate in &gates {
        if let Some(first) = first_file.get(gate.name.as_str()) {
            problems.push(problem(
                &gate.path,
                format!("two gate files share the name '{}': this one and {}", gate.name, first.display()),
            ));
        } else {
            first_file.insert(&gate.name, &gate.path);
        }
    }

    problems.extend(crate::start::scripts_outside_base(repo, &gates));

    if problems.is_empty() {
        Ok(Config { project, gates })
    } else {
        Err(problems)
    }
}
