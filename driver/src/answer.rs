//! The owner's answer to a blocked operation: reading the file, and handing it to the core (proposal 0010, part 5).
//!
//! The core decides whether the answer settles the block (`pdd_core::facts::decide::repair_valid`, PROVEN ON CODE).
//! This module is the I/O around it (SAMPLED ON CODE): the file, the dates and the owner's time zone.

use crate::config::{check_toml, Problem, Project};
use crate::operation::Finding;
use jiff::{civil::Date, tz::TimeZone, Timestamp};
use pdd_core::facts::decide::{
    disposition_complete, repair_valid, ExecAnswer, ExecDisposition, ExecFindingDisposition, ExecOpenBlock,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const ANSWER_SCHEMA: &str = include_str!("../../.pdd/schemas/answer.schema.json");

/// The answer file, after its schema check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub operation: String,
    pub block: u32,
    pub text: String,
    #[serde(default)]
    pub findings: Vec<Decision>,
}

/// What the owner decides about one finding of the block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "lowercase")]
pub enum Decision {
    Accepted {
        number: u32,
    },
    Rejected {
        number: u32,
        clause: String,
    },
    Deferred {
        number: u32,
        reason: String,
        due: String,
        /// The tasks that must be finished before the problem can be solved.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        after: Vec<String>,
    },
}

/// Read an answer file and check its form: the schema, and that each due date is a date. The form counts for the whole
/// file, also for a decision that the core later ignores.
pub fn read_answer(path: &Path) -> Result<Answer, Vec<Problem>> {
    let problem = |reason: String| vec![Problem { file: path.display().to_string(), reason }];
    let text = fs::read_to_string(path).map_err(|e| problem(format!("cannot read: {e}")))?;
    let answer: Answer = serde_json::from_value(check_toml(path, &text, ANSWER_SCHEMA)?)
        .map_err(|e| problem(format!("schema passed but the driver cannot read it: {e}")))?;
    for d in &answer.findings {
        if let Decision::Deferred { number, due, .. } = d {
            day_number(due).map_err(|e| problem(format!("finding {number}: {e}")))?;
        }
    }
    Ok(answer)
}

/// The number of days from 1970-01-01 to a date, as the core counts them.
pub(crate) fn day_number(date: &str) -> Result<u32, String> {
    let date: Date = date.parse().map_err(|e| format!("'{date}' is not a date: {e}"))?;
    days_since_epoch(date)
}

fn days_since_epoch(date: Date) -> Result<u32, String> {
    let span = date.since(Date::constant(1970, 1, 1)).map_err(|e| e.to_string())?;
    u32::try_from(span.get_days()).map_err(|_| format!("{date} is before 1970"))
}

/// Today, in the owner's time zone, as the core counts days.
pub fn today(time_zone: &str) -> Result<u32, String> {
    day_at(Timestamp::now(), time_zone)
}

fn day_at(time: Timestamp, time_zone: &str) -> Result<u32, String> {
    let zone = TimeZone::get(time_zone).map_err(|e| format!("the time zone '{time_zone}' of the owner: {e}"))?;
    days_since_epoch(time.to_zoned(zone).date())
}

/// What `pdd.toml` says about answers, with today's date. Only a deferral needs either field, so a missing one is an
/// error only then.
pub struct OwnerRules {
    pub today: Result<u32, String>,
    pub max_deferral_days: Option<u32>,
}

impl OwnerRules {
    pub fn read(project: &Project) -> OwnerRules {
        let today = match &project.humans.owner {
            Some(owner) => today(&owner.time_zone),
            None => Err("pdd.toml gives no time zone for the owner: add [humans.owner] with time_zone".into()),
        };
        OwnerRules { today, max_deferral_days: project.review.max_deferral_days }
    }

    /// The first and the last day until which a finding can be deferred, or `None` when `pdd.toml` allows no deferral.
    pub(crate) fn first_and_last_due(&self) -> Option<(String, String)> {
        let (today, last) = self.first_and_last_due_day().ok()?;
        let day = |n: u32| {
            Date::constant(1970, 1, 1).checked_add(jiff::Span::new().try_days(n).ok()?).ok().map(|d| d.to_string())
        };
        Some((day(today)?, day(last)?))
    }

    /// The same as the core counts them, or why there is none.
    pub(crate) fn first_and_last_due_day(&self) -> Result<(u32, u32), String> {
        let (today, max) = self.deferral()?;
        Ok((today, today.checked_add(max).ok_or("max_deferral_days is too large")?))
    }

    /// Today and the longest deferral, for an answer that defers a finding.
    fn deferral(&self) -> Result<(u32, u32), String> {
        let max = self
            .max_deferral_days
            .ok_or("pdd.toml gives no limit for a deferral: add [review] with max_deferral_days")?;
        Ok((self.today.clone()?, max))
    }
}

fn exec(d: &Decision) -> Result<ExecFindingDisposition, String> {
    Ok(match d {
        Decision::Accepted { number } => {
            ExecFindingDisposition { finding: *number, disposition: ExecDisposition::Accepted }
        }
        Decision::Rejected { number, clause } => ExecFindingDisposition {
            finding: *number,
            disposition: ExecDisposition::Rejected { clause: clause.clone().into_bytes() },
        },
        Decision::Deferred { number, reason, due, .. } => ExecFindingDisposition {
            finding: *number,
            disposition: ExecDisposition::Deferred { reason: reason.clone().into_bytes(), due_day: day_number(due)? },
        },
    })
}

/// The core's answer to "does this answer settle the open block?". `findings` holds the numbers of the findings of the
/// review that led to the block.
pub fn settles(block: u32, findings: Vec<u32>, answer: &Answer, owner: &OwnerRules) -> Result<bool, String> {
    let defers =
        answer.findings.iter().any(|d| matches!(d, Decision::Deferred { .. }) && findings.contains(&d.number()));
    // Without a deferral the core never reads the two numbers.
    let (today, max_deferral_days) = if defers { owner.deferral()? } else { (0, 0) };
    let dispositions = answer.findings.iter().map(exec).collect::<Result<Vec<_>, _>>()?;
    let exec = ExecAnswer { phase: answer.block, text: answer.text.clone().into_bytes(), dispositions };
    Ok(repair_valid(&ExecOpenBlock { phase: block, findings }, &exec, today, max_deferral_days))
}

impl Decision {
    fn number(&self) -> u32 {
        match self {
            Decision::Accepted { number } | Decision::Rejected { number, .. } | Decision::Deferred { number, .. } => {
                *number
            }
        }
    }
}

/// Why the core says that an answer does not settle the block, in plain words. This only explains: the core decided.
pub fn mistakes(findings: &[Finding], answer: &Answer, owner: &OwnerRules) -> Vec<String> {
    let mut out = Vec::new();
    for f in findings {
        match answer.findings.iter().filter(|d| d.number() == f.number).count() {
            0 => out.push(format!("finding {} has no decision", f.number)),
            1 => {}
            n => out.push(format!("finding {} has {n} decisions", f.number)),
        }
    }
    for d in answer.findings.iter().filter(|d| findings.iter().any(|f| f.number == d.number())) {
        let complete = match (exec(d), owner.deferral()) {
            (Ok(e), Ok((today, max))) => disposition_complete(&e.disposition, today, max),
            (Ok(e), Err(_)) => disposition_complete(&e.disposition, 0, 0),
            (Err(_), _) => false,
        };
        if !complete {
            out.push(match d {
                Decision::Rejected { number, .. } => format!("the rejection of finding {number} names no clause"),
                Decision::Deferred { number, due, .. } => format!(
                    "the deferral of finding {number} needs a reason and a due date from today to {} days after today, not {due}",
                    owner.max_deferral_days.unwrap_or(0)
                ),
                Decision::Accepted { number } => format!("the decision on finding {number} is not complete"),
            });
        }
    }
    if out.is_empty() {
        out.push("the block has no findings, so the answer needs a text".into());
    }
    out
}

/// The numbers in the answer that no finding of the block has. The core ignores their decisions (decision 0009).
pub fn unknown_findings(findings: &[Finding], answer: &Answer) -> Vec<u32> {
    let known = |n: u32| findings.iter().any(|f| f.number == n);
    answer.findings.iter().map(Decision::number).filter(|n| !known(*n)).collect()
}

/// Each finding of the block with its decision, in plain words, for the next sessions.
pub fn decisions(findings: &[Finding], answer: &Answer) -> Vec<String> {
    let mut out = Vec::new();
    for f in findings {
        let decision = match answer.findings.iter().find(|d| d.number() == f.number) {
            Some(Decision::Accepted { .. }) => "accepted, fix it.".to_string(),
            Some(Decision::Rejected { clause, .. }) => format!("rejected, because of this clause: {clause}"),
            Some(Decision::Deferred { reason, due, .. }) => {
                format!("deferred until {due}, do not fix it now: {reason}")
            }
            None => continue,
        };
        out.push(format!("Finding: {} Decision: {decision}", f.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_count_from_1970() {
        assert_eq!(day_number("1970-01-01"), Ok(0));
        assert_eq!(day_number("2000-03-01"), Ok(11017));
        assert!(day_number("2026-02-30").is_err());
        assert!(day_number("1969-12-31").is_err());
    }

    #[test]
    fn today_is_the_day_of_the_owner_not_of_utc() {
        // 21:30 on 22 December in Santiago is 00:30 on 23 December in UTC.
        let time: Timestamp = "2026-12-23T00:30:00Z".parse().unwrap();
        assert_eq!(day_at(time, "America/Santiago"), day_number("2026-12-22"));
        assert_eq!(day_at(time, "UTC"), day_number("2026-12-23"));
        assert!(day_at(time, "America/Nowhere").is_err());
    }
}
