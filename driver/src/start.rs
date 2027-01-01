//! The start-up check: before any agent starts, ask the verified core for the plan and the retry budget of every
//! kind, and stop when it gives none (decision 0007).

use crate::config::{Config, GateFile, Problem};
use pdd_core::gate_plan::plan::{plan, retry_budget, ExecGate, ExecRetryBudget};
use std::collections::BTreeSet;

/// What the core decided for one kind of operation.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct KindPlan {
    pub kind: String,
    /// The gate names, in the order the core gives.
    pub gates: Vec<String>,
    pub retries: u32,
}

fn bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The core's view of a gate file: the fields that the gate plan reads.
pub fn exec_gate(g: &GateFile) -> ExecGate {
    ExecGate {
        name: bytes(&g.name),
        kinds: g.kinds.iter().map(|k| bytes(k)).collect(),
        cost_rank: g.cost_rank,
        negative_controls: g.negative_controls.iter().map(|c| bytes(c)).collect(),
    }
}

/// The kinds to check: every kind that a gate names or that the retry table names, sorted.
pub fn kinds(config: &Config) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = config.project.budgets.retries.keys().cloned().collect();
    for g in &config.gates {
        all.extend(g.kinds.iter().cloned());
    }
    all
}

/// Ask the core for the plan and the budget of every kind. Any `None` is a reason to stop.
pub fn check(config: &Config) -> Result<Vec<KindPlan>, Vec<Problem>> {
    let gates: Vec<ExecGate> = config.gates.iter().map(exec_gate).collect();
    let budgets: Vec<ExecRetryBudget> =
        config.project.budgets.retries.iter().map(|(k, n)| ExecRetryBudget { kind: bytes(k), retries: *n }).collect();

    let mut plans = Vec::new();
    let mut problems = Vec::new();
    for kind in kinds(config) {
        let planned = plan(&gates, &bytes(&kind));
        let budget = retry_budget(&budgets, &bytes(&kind));
        match (planned, budget) {
            (Some(p), Some(retries)) => {
                plans.push(KindPlan { kind, gates: p.iter().map(|g| text(&g.name)).collect(), retries })
            }
            (p, b) => {
                if p.is_none() {
                    problems.push(Problem {
                        file: ".pdd/gates".into(),
                        reason: format!("the core gives no plan for the kind '{kind}': two gates share a name"),
                    });
                }
                if b.is_none() {
                    problems.push(Problem {
                        file: "pdd.toml".into(),
                        reason: format!(
                            "the core rejects the retry table for the kind '{kind}': it names a kind twice"
                        ),
                    });
                }
            }
        }
    }
    if problems.is_empty() {
        Ok(plans)
    } else {
        Err(problems)
    }
}

/// The endings of files that a gate runs as a script.
const SCRIPTS: [&str; 9] = ["sh", "bash", "py", "pl", "rb", "js", "mjs", "ts", "lean"];

/// Each gate command that names a script of the repository without `{base}`. Such a command runs the candidate's copy,
/// which the checked agent can change (proposal 0010, part 2). The check reads each word of the command, also inside
/// the text of `sh -c`. It finds scripts that exist in `repo`; a script that does not exist makes the gate crash on
/// its control, and the core then rejects the gate as broken. It cannot see a path that the command builds itself.
pub fn scripts_outside_base(repo: &std::path::Path, gates: &[GateFile]) -> Vec<Problem> {
    let mut problems = Vec::new();
    for g in gates {
        for arg in &g.command {
            for word in arg.split(|c: char| c.is_whitespace() || "'\"`;|&()<>=".contains(c)) {
                let path = repo.join(word);
                let is_script = path.extension().and_then(|e| e.to_str()).is_some_and(|e| SCRIPTS.contains(&e))
                    || std::fs::read(&path).is_ok_and(|b| b.starts_with(b"#!"));
                if !word.is_empty() && !std::path::Path::new(word).is_absolute() && path.is_file() && is_script {
                    problems.push(Problem {
                        file: g.path.display().to_string(),
                        reason: format!(
                            "the command names the script '{word}' without {{base}}: it would run the candidate's copy"
                        ),
                    });
                }
            }
        }
    }
    problems
}
