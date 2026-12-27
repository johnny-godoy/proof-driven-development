//! The two files that an interview ends with (proposal 0014, section 6): the numbered requirements of a unit, and the words
//! of the project. The driver checks their form before a unit starts, so a mistake in them costs no session.

use crate::config::{check_toml, Problem, Unit};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

const REQUIREMENTS_SCHEMA: &str = include_str!("../../.pdd/schemas/requirements.schema.json");
const GLOSSARY_SCHEMA: &str = include_str!("../../.pdd/schemas/glossary.schema.json");

pub const GLOSSARY: &str = "glossary.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    pub example: String,
    pub from: String,
}

/// `requirements/<unit>.toml`, after its check.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Requirements {
    pub unit: String,
    pub goal: String,
    pub confirmed: String,
    #[serde(default)]
    pub out_of_scope: Vec<String>,
    pub requirement: Vec<Requirement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Term {
    pub word: String,
    pub meaning: String,
    #[serde(default)]
    pub avoid: Vec<String>,
}

/// `glossary.toml`, after its check.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Glossary {
    pub term: Vec<Term>,
}

fn problem(path: &Path, reason: String) -> Problem {
    Problem { file: path.display().to_string(), reason }
}

fn read<T: serde::de::DeserializeOwned>(path: &Path, text: &str, schema: &str) -> Result<T, Vec<Problem>> {
    serde_json::from_value(check_toml(path, text, schema)?)
        .map_err(|e| vec![problem(path, format!("schema passed but the driver cannot read it: {e}"))])
}

/// Check the text of a requirements file: its form, that `unit` is the file name, that the date exists, and that no number
/// is there twice.
pub fn read_requirements(path: &Path, text: &str) -> Result<Requirements, Vec<Problem>> {
    let read: Requirements = read(path, text, REQUIREMENTS_SCHEMA)?;
    let mut problems = Vec::new();
    if path.file_stem().and_then(|s| s.to_str()) != Some(read.unit.as_str()) {
        problems.push(problem(path, format!("the unit '{}' is not the file name", read.unit)));
    }
    if read.confirmed.parse::<jiff::civil::Date>().is_err() {
        problems.push(problem(path, format!("the date '{}' does not exist", read.confirmed)));
    }
    let mut seen = BTreeSet::new();
    for r in read.requirement.iter().filter(|r| !seen.insert(&r.id)) {
        problems.push(problem(path, format!("two requirements have the number {}", r.id)));
    }
    if problems.is_empty() { Ok(read) } else { Err(problems) }
}

/// Check the text of a glossary: its form, that no word is there twice, and that no word is one to avoid.
pub fn read_glossary(path: &Path, text: &str) -> Result<Glossary, Vec<Problem>> {
    let read: Glossary = read(path, text, GLOSSARY_SCHEMA)?;
    let mut problems = Vec::new();
    let mut words = BTreeSet::new();
    for term in &read.term {
        if !words.insert(term.word.to_lowercase()) {
            problems.push(problem(path, format!("the word '{}' is there twice", term.word)));
        }
    }
    for term in &read.term {
        for word in term.avoid.iter().filter(|w| words.contains(&w.to_lowercase())) {
            problems.push(problem(path, format!("'{word}' is a word, and '{}' says to avoid it", term.word)));
        }
    }
    if problems.is_empty() { Ok(read) } else { Err(problems) }
}

/// Whether a source of a unit comes from an interview. Any other source, such as a standard, has no numbers to check.
pub fn is_from_interview(source: &str) -> bool {
    source.starts_with("requirements/") && source.ends_with(".toml")
}

/// What is wrong with the files of the interview that a unit rests on. `text_of` gives the text of a file of the
/// repository, or `None` when it is not there.
pub fn problems_of(unit: &Unit, text_of: impl Fn(&str) -> Result<Option<String>, String>) -> Vec<Problem> {
    let sources: Vec<&String> = unit.requirements.iter().filter(|r| is_from_interview(r)).collect();
    if sources.is_empty() {
        return vec![];
    }
    let mut problems = Vec::new();
    let mut check = |name: &str, check: &dyn Fn(&Path, &str) -> Result<(), Vec<Problem>>| {
        let path = Path::new(name);
        match text_of(name) {
            Ok(Some(text)) => problems.extend(check(path, &text).err().into_iter().flatten()),
            Ok(None) => problems.push(problem(path, format!("the unit '{}' needs this file, and it is not there", unit.id))),
            Err(e) => problems.push(problem(path, e)),
        }
    };
    for source in sources {
        check(source, &|path, text| read_requirements(path, text).map(drop));
    }
    check(GLOSSARY, &|path, text| read_glossary(path, text).map(drop));
    if !unit.inputs.iter().any(|i| i == GLOSSARY) {
        let file = format!("plan/units/{}.toml", unit.id);
        problems.push(problem(Path::new(&file), format!("add \"{GLOSSARY}\" to `inputs`, so that each session sees the words")));
    }
    problems
}
