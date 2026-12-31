//! Ask the proved check about seven repairs of one small plan. `evidence/repair-of-a-plan.sh` makes a video of it.
//!
//! The plan before the repair is: "database" is done, and "search" is stuck. Each case is the plan after the repair. The
//! example fails when the check answers something else than the case expects, so a caption cannot claim what is not true.

use pdd_core::facts::decide::ExecAllowedOutput;
use pdd_core::plan_repair::decide::{repair_counts, ExecTask};
use serde_json::json;

/// A task: its name, the file that it may change, and what it waits for.
type Short = (&'static str, &'static str, &'static [&'static str]);

fn path(text: &str) -> ExecAllowedOutput {
    ExecAllowedOutput::File(text.split('/').map(|p| p.as_bytes().to_vec()).collect())
}

fn tasks(plan: &[Short]) -> Vec<ExecTask> {
    let task = |(name, file, waits): &Short| ExecTask {
        name: name.as_bytes().to_vec(),
        kind: b"code".to_vec(),
        waits: waits.iter().map(|w| w.as_bytes().to_vec()).collect(),
        inputs: vec![],
        outputs: vec![path(file)],
        text: vec![],
    };
    plan.iter().map(task).collect()
}

fn main() {
    let before: &[Short] = &[("database", "database.py", &[]), ("search", "search.py", &["database"])];
    let database: Short = ("database", "database.py", &[]);
    let titles: Short = ("titles", "search.py", &["database"]);
    let cases: &[(&str, &[Short], u32, bool)] = &[
        (
            "Split: two smaller tasks come first, and \"search\" checks the whole",
            &[database, titles, ("results", "page.py", &["titles"]), ("search", "search.py", &["database", "results"])],
            0,
            true,
        ),
        (
            "The same repair, but \"search\" was repaired before: you are asked",
            &[database, titles, ("results", "page.py", &["titles"]), ("search", "search.py", &["database", "results"])],
            1,
            false,
        ),
        (
            "\"search\" is gone, and only its parts are left",
            &[database, titles, ("results", "page.py", &["titles"])],
            0,
            false,
        ),
        (
            "\"search\" no longer waits for \"database\"",
            &[database, titles, ("search", "search.py", &["titles"])],
            0,
            false,
        ),
        (
            "The new task changes the file that says what is checked",
            &[database, ("easier", "pdd.toml", &[]), ("search", "search.py", &["database", "easier"])],
            0,
            false,
        ),
        (
            "The same file with another spelling of its path",
            &[database, ("easier", "./pdd.toml", &[]), ("search", "search.py", &["database", "easier"])],
            0,
            false,
        ),
        (
            "Two tasks wait for each other",
            &[database, ("titles", "search.py", &["search"]), ("search", "search.py", &["database", "titles"])],
            0,
            false,
        ),
    ];
    let (mut wrong, mut seen) = (false, vec![]);
    for (says, after, earlier_repairs, expected) in cases {
        let counts = repair_counts(
            &tasks(before),
            &tasks(after),
            &b"search".to_vec(),
            &vec![b"code".to_vec()],
            &vec![path("pdd.toml")],
            4,
            *earlier_repairs,
        );
        let plan: Vec<_> =
            after.iter().map(|(name, file, waits)| json!({"name": name, "file": file, "waits": waits})).collect();
        seen.push(json!({"says": says, "after": plan, "counts": counts}));
        wrong |= counts != *expected;
    }
    if wrong {
        eprintln!("the check gave another answer than a caption says");
        std::process::exit(1);
    }
    println!("{}", serde_json::Value::from(seen));
}
