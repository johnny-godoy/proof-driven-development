//! The two files that an interview ends with (proposal 0014, section 6): the numbered requirements of a unit, and the words
//! of the project. The driver checks their form before a unit starts, so a mistake in them costs no session. It also makes
//! the page of one round of the interview.

use crate::config::{check_toml, read_unit, Problem, Unit};
use crate::questions::{is_outside, render};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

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
    if problems.is_empty() {
        Ok(read)
    } else {
        Err(problems)
    }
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
    if problems.is_empty() {
        Ok(read)
    } else {
        Err(problems)
    }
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
            Ok(None) => {
                problems.push(problem(path, format!("the unit '{}' needs this file, and it is not there", unit.id)))
            }
            Err(e) => problems.push(problem(path, e)),
        }
    };
    for source in sources {
        check(source, &|path, text| read_requirements(path, text).map(drop));
    }
    check(GLOSSARY, &|path, text| read_glossary(path, text).map(drop));
    if !unit.inputs.iter().any(|i| i == GLOSSARY) {
        let file = format!("plan/units/{}.toml", unit.id);
        problems.push(problem(
            Path::new(&file),
            format!("add \"{GLOSSARY}\" to `inputs`, so that each session sees the words"),
        ));
    }
    problems
}

/// The page of one round, and the number of its questions.
pub struct Round {
    pub page: PathBuf,
    pub round: i64,
    pub questions: usize,
}

/// Make the page of one round beside its file, which is outside the repository. The script that makes it refuses a round
/// that breaks a rule of the interview, for example with more than seven questions.
pub fn make_round(repo: &Path, file: &Path) -> Result<Round, String> {
    let failed = |e: String| format!("{}: {e}", file.display());
    is_outside(repo, file)?;
    let text = fs::read_to_string(file).map_err(|e| failed(e.to_string()))?;
    let round: toml::Value = toml::from_str(&text).map_err(|e| failed(e.to_string()))?;
    let number = round.get("round").and_then(toml::Value::as_integer);
    let number =
        number.filter(|n| *n > 0).ok_or_else(|| failed("a round of an interview needs `round`, its number".into()))?;
    let questions = round.get("question").and_then(toml::Value::as_array).map_or(0, Vec::len);
    if questions == 0 {
        return Err(failed("a round needs a question".into()));
    }
    render(file)?;
    Ok(Round { page: file.with_extension("html"), round: number, questions })
}

/// Check the files that the interview about `unit` wrote, as they are in the working tree.
pub fn check_files(repo: &Path, unit: &str) -> Result<Requirements, Vec<Problem>> {
    let text_of = |name: &str| match fs::read_to_string(repo.join(name)) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    };
    let source = format!("requirements/{unit}.toml");
    let name = format!("plan/units/{unit}.toml");
    let file = Path::new(&name);
    let text = text_of(&name)
        .map_err(|e| vec![problem(file, e)])?
        .ok_or_else(|| vec![problem(file, "it is not there".into())])?;
    let read = read_unit(file, &text)?;
    if !read.requirements.contains(&source) {
        return Err(vec![problem(file, format!("add \"{source}\" to `requirements`"))]);
    }
    let problems = problems_of(&read, text_of);
    if !problems.is_empty() {
        return Err(problems);
    }
    let text = text_of(&source).ok().flatten().unwrap_or_default();
    read_requirements(Path::new(&source), &text)
}
