//! Every control in `.pdd/controls/start/` through the start-up check (proposal 0009).
//!
//! A control is a directory that the driver reads as a repository: `pdd.toml`, `.pdd/gates/*.toml`, and `expect`.
//! Line 1 of `expect` is `accept` or `reject`. For `reject`, line 2 is text that a problem must contain, so the
//! control fails for the intended reason and not another. An accept control passes when the driver may start, so a
//! check that rejects everything also fails here.

use std::fs;
use std::path::{Path, PathBuf};

fn controls() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls/start");
    let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("the controls directory exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    cases.sort();
    cases
}

#[test]
fn every_start_control_behaves_as_expected() {
    let cases = controls();
    assert!(
        cases.iter().any(|c| c.file_name().unwrap().to_str().unwrap().starts_with("reject")),
        "no negative control"
    );
    assert!(
        cases.iter().any(|c| c.file_name().unwrap().to_str().unwrap().starts_with("accept")),
        "no positive control"
    );
    let mut failed = Vec::new();
    for case in &cases {
        let expect = fs::read_to_string(case.join("expect")).unwrap();
        let mut lines = expect.lines();
        let verdict = lines.next().unwrap().trim();
        let reason = lines.next().unwrap_or("").trim();
        let result = pdd_driver::config::load(case).and_then(|c| pdd_driver::start::check(&c));
        let ok = match (verdict, &result) {
            ("accept", Ok(_)) => true,
            ("reject", Err(problems)) => problems.iter().any(|p| p.reason.contains(reason)),
            _ => false,
        };
        if !ok {
            failed.push(format!("{}: expected {verdict} '{reason}', got {result:?}", case.display()));
        }
    }
    assert!(failed.is_empty(), "controls failed:\n{}", failed.join("\n"));
}

#[test]
fn the_plan_comes_from_the_core_in_cost_order() {
    let case = controls().into_iter().find(|c| c.ends_with("accept-valid")).unwrap();
    let plans = pdd_driver::start::check(&pdd_driver::config::load(&case).unwrap()).unwrap();
    let proof = plans.iter().find(|p| p.kind == "proof").unwrap();
    assert_eq!(proof.gates, vec!["axioms", "verify"]);
    assert_eq!(proof.retries, 5);
    let code = plans.iter().find(|p| p.kind == "code").unwrap();
    assert_eq!(code.gates, vec!["verify"]);
    assert_eq!(code.retries, 2);
}

#[test]
fn a_kind_that_the_retry_table_does_not_name_gets_zero_retries() {
    let case = controls().into_iter().find(|c| c.ends_with("accept-gate-kind-without-budget")).unwrap();
    let plans = pdd_driver::start::check(&pdd_driver::config::load(&case).unwrap()).unwrap();
    let docs = plans.iter().find(|p| p.kind == "docs").unwrap();
    assert_eq!((docs.gates.clone(), docs.retries), (vec!["lint".to_string()], 0));
}

#[test]
fn the_core_stops_the_driver_when_names_repeat_even_past_the_schema_check() {
    // The schema check rejects a repeated name first. This test hands the core a repeat directly, so the second
    // guard, the core's own `None`, is tested too.
    let case = controls().into_iter().find(|c| c.ends_with("accept-valid")).unwrap();
    let mut config = pdd_driver::config::load(&case).unwrap();
    let mut copy = config.gates[0].clone();
    copy.kinds = vec!["docs".into()];
    config.gates.push(copy);
    let problems = pdd_driver::start::check(&config).unwrap_err();
    assert!(problems.iter().all(|p| p.reason.contains("no plan")));
    assert!(problems.iter().any(|p| p.reason.contains("'proof'")));
}
