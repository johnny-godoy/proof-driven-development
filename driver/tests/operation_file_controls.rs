//! Every control of the files that a person writes, in `.pdd/controls/`: operation, unit, requirements and glossary, and this repository's own configuration (proposal 0010, parts 1 and 3).

use pdd_driver::config::{load, read_operation, read_unit, Problem};
use pdd_driver::gates::{control_results, result_name, Record};
use pdd_driver::interview::{read_glossary, read_requirements};
use pdd_driver::update::read_record;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn root() -> PathBuf {
    fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap()
}

#[test]
fn every_operation_file_control_behaves_as_expected() {
    every_control_behaves_as_expected("operation", "op-7.toml", |path, text| read_operation(path, text).map(drop));
}

#[test]
fn every_unit_file_control_behaves_as_expected() {
    every_control_behaves_as_expected("unit", "file-holders.toml", |path, text| read_unit(path, text).map(drop));
}

#[test]
fn every_requirements_file_control_behaves_as_expected() {
    let read = |path: &Path, text: &str| read_requirements(path, text).map(drop);
    every_control_behaves_as_expected("requirements", "file-holders.toml", read);
}

#[test]
fn every_glossary_control_behaves_as_expected() {
    every_control_behaves_as_expected("glossary", "glossary.toml", |path, text| read_glossary(path, text).map(drop));
}

#[test]
fn every_control_of_the_list_of_files_behaves_as_expected() {
    every_control_behaves_as_expected("files", "files.toml", |path, text| read_record(path, text).map(drop));
}

fn every_control_behaves_as_expected(kind: &str, file: &str, read: impl Fn(&Path, &str) -> Result<(), Vec<Problem>>) {
    let mut seen = (0, 0);
    let mut failed = Vec::new();
    for case in fs::read_dir(root().join(".pdd/controls").join(kind)).unwrap().map(|e| e.unwrap().path()) {
        let expect = fs::read_to_string(case.join("expect")).unwrap();
        let mut lines = expect.lines();
        let (verdict, reason) = (lines.next().unwrap(), lines.next().unwrap_or(""));
        let path = case.join(file);
        let result = read(&path, &fs::read_to_string(&path).unwrap());
        let ok = match (verdict, &result) {
            ("accept", Ok(_)) => true,
            ("reject", Err(ps)) => ps.iter().any(|p| p.reason.contains(reason)),
            _ => false,
        };
        if verdict == "accept" {
            seen.0 += 1
        } else {
            seen.1 += 1
        }
        if !ok {
            failed.push(format!("{}: expected {verdict} '{reason}', got {result:?}", case.display()));
        }
    }
    assert!(seen.0 > 0 && seen.1 > 0, "a positive and a negative control");
    assert!(failed.is_empty(), "controls failed:\n{}", failed.join("\n"));
}

#[test]
fn every_operation_of_this_repository_has_a_kind_with_gates_and_an_agent_file() {
    let config = load(&root()).expect("pdd.toml and the gate files are valid");
    let plans = pdd_driver::start::check(&config).unwrap();
    for path in fs::read_dir(root().join("plan/operations")).unwrap().map(|e| e.unwrap().path()) {
        let op = read_operation(&path, &fs::read_to_string(&path).unwrap()).unwrap();
        assert!(plans.iter().any(|p| p.kind == op.kind && !p.gates.is_empty()), "{}: no gates", op.id);
        assert!(root().join(format!("plugin/agents/{}.md", op.position)).is_file(), "{}: no agent file", op.id);
        assert!(op.inputs.iter().all(|i| root().join(i).exists()), "{}: an input is missing", op.id);
    }
}

#[test]
fn the_worker_command_of_this_repository_does_not_end_with_a_list_option() {
    // `--allowedTools` takes every argument up to the next option, so it would take the prompt.
    let command = load(&root()).unwrap().project.worker.command;
    let last = command.iter().rposition(|a| a.starts_with("--")).unwrap();
    assert_eq!(command[last..], ["--permission-mode", "dontAsk"]);
}

/// The gate `stage0-fast` needs only Python and git, so it runs here. The other two gates need Verus or run these
/// tests again; the driver runs their controls before each candidate.
#[test]
fn every_control_of_stage0_fast_is_rejected_for_its_reason() {
    let config = load(&root()).unwrap();
    let gate = config.gates.iter().find(|g| g.name == "stage0-fast").unwrap();
    let controls = root().join(".pdd/controls");
    let base = Some(("no commit", root()));
    let base = base.as_ref().map(|(c, p)| (*c, p.as_path()));
    let run = control_results(gate, &controls, base, &mut Record::default(), Duration::from_secs(120), "test-mark");
    let names: Vec<_> = run.results.iter().map(result_name).collect();
    assert_eq!(names, vec!["fail"; gate.negative_controls.len()]);
}
