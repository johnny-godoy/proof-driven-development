//! `pdd init` prepares a project, and changes nothing that exists (proposal 0012, part 2).
//!
//! The tests of the example project pass when no line of `data/*.txt` is `bad`.

use pdd_driver::config::{load, Place};
use pdd_driver::init::{init, Prepared, Refused, Wanted};
use pdd_driver::operation::{RunEnd, Settings};
use pdd_driver::receipts::read_log;
use pdd_driver::run::run_operation;
use pdd_driver::template::{Ci, Parts};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const TEST: &str = "if grep -n bad data/*.txt; then echo 'a bad line'; exit 101; fi; echo 'all good'";
const FILES: [&str; 10] = [
    ".gitignore",
    ".pdd/controls/tests/broken-file/content",
    ".pdd/controls/tests/broken-file/expect",
    ".pdd/controls/tests/broken-file/path",
    ".pdd/files.toml",
    ".pdd/gates/tests.toml",
    ".pdd/repairs.toml",
    ".pdd/rules.md",
    ".pdd/run_tests.sh",
    "pdd.toml",
];

fn git(dir: &Path, args: &[&str]) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
    let out = Command::new("git").args(who).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "x"]);
}

/// A project that has never seen pdd.
fn project(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdd-init-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write(&dir, "data/a.txt", "good\n");
    git(&dir, &["init", "-q"]);
    commit(&dir);
    dir
}

fn wanted() -> Wanted {
    Wanted {
        test: TEST.into(),
        broken: b"bad\n".to_vec(),
        broken_path: "data/broken.txt".into(),
        says: Some("a bad line".into()),
        time_zone: Some("America/Santiago".into()),
        parts: Parts { ci: Some(Ci::None), ..Parts::default() },
    }
}

fn prepare(dir: &Path, wanted: &Wanted) -> Result<Prepared, Refused> {
    init(dir, wanted, Duration::from_secs(20))
}

/// Every file of the project outside `.git`, with its content, or the target of a link.
fn content(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for path in fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
            let name = path.strip_prefix(dir).unwrap().display().to_string();
            if path.is_symlink() {
                all.insert(name, fs::read_link(&path).unwrap().display().to_string().into_bytes());
            } else if !path.is_dir() {
                all.insert(name, fs::read(&path).unwrap());
            } else if name != ".git" {
                dirs.push(path);
            }
        }
    }
    all
}

/// Expect that nothing is written, and return the reason.
fn refused(dir: &Path, wanted: &Wanted) -> String {
    let before = content(dir);
    let why = prepare(dir, wanted).unwrap_err();
    assert_eq!(content(dir), before, "{why:?}");
    why.reason
}

#[test]
fn a_new_project_gets_a_gate_that_judges_the_work_of_a_session() {
    let dir = project("new");
    let done = prepare(&dir, &wanted()).unwrap();
    let mut written = done.written.clone();
    written.sort();
    assert_eq!(written, FILES);
    assert!(done.has_gate && done.not_written.is_empty() && done.warnings.is_empty(), "{done:?}");
    let kinds = done.check.as_ref().unwrap();
    // The gates of the steps of a unit come with the project template, and `pdd init` allows their retries.
    let names: Vec<&str> = kinds.iter().map(|k| k.kind.as_str()).collect();
    assert_eq!(names, ["code", "unit-attack", "unit-code", "unit-kill", "unit-spec", "unit-statements"]);
    assert!(kinds.iter().all(|k| k.retries == 2));
    assert_eq!(kinds[0].gates, ["tests"]);
    assert_eq!(done.report().0["init"], "done");
    let config = load(&dir).unwrap();
    assert_eq!(config.project.humans.owner.unwrap().time_zone, "America/Santiago");
    assert_eq!(config.project.pool.sessions, 1);
    assert_eq!(config.project.worker.command[0], "claude");

    // The same command again changes nothing.
    let before = content(&dir);
    let again = prepare(&dir, &wanted()).unwrap();
    assert!(again.written.is_empty() && again.not_written.is_empty() && again.has_gate, "{again:?}");
    assert_eq!(content(&dir), before);

    commit(&dir);
    let again = prepare(&dir, &wanted()).unwrap();
    assert!(again.written.is_empty() && again.has_gate && again.warnings.is_empty(), "{again:?}");

    // A session that writes a good line is Done, and one that writes a bad line is not.
    for position in ["implementer", "reviewer"] {
        write(&dir, &format!(".claude/agents/{position}.md"), "Work.\n");
    }
    for (op, line) in [("good", "fine"), ("wrong", "bad")] {
        write(&dir, &format!("plan/operations/{op}.toml"), &format!(
            "id = \"{op}\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"{line}\"\ninputs = []\noutputs = [\"data/{op}.txt\"]\n"
        ));
    }
    commit(&dir);
    assert!(!content(&dir).keys().any(|f| f.starts_with("plan/") && !f.starts_with("plan/operations/")));
    let script = r#"
        field() { sed -n "s/^ *\"$1\": \"\(.*\)\",*$/\1/p" .pdd/brief.json; }
        [ "$(field position)" = reviewer ] || field task > "data/$(field operation).txt"
        mkdir -p "$(dirname "$(field result_file)")"
        echo '{"status":"done","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}' \
            > "$(field result_file)""#;
    let s = Settings {
        worker_command: vec!["sh".into(), "-c".into(), script.into()],
        worker_timeout: Duration::from_secs(20),
        place: Place::Here,
        gate_timeout: Duration::from_secs(20),
        model: "stub".into(),
    };
    let config = load(&dir).unwrap();
    let end = run_operation(&dir, &config, "good", &s).unwrap();
    assert!(matches!(end, RunEnd::Done { no_reviewer: None, .. }), "{end:?}");
    let end = run_operation(&dir, &config, "wrong", &s).unwrap();
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    let log = read_log(&dir.join("plan/events.jsonl")).unwrap();
    let results = log.entries.iter().map(|e| serde_json::from_slice::<Value>(&e.content).unwrap());
    let results: Vec<_> =
        results.filter(|e| e["gate"] == "tests").map(|e| e["result"].as_str().unwrap().to_string()).collect();
    assert_eq!(results, ["pass", "fail", "fail", "fail"], "two retries, then a block");
    let status = Command::new("git").args(["status", "--porcelain"]).current_dir(&dir).output().unwrap();
    assert_eq!(String::from_utf8(status.stdout).unwrap(), "", "git ignores the files of the driver");
}

#[test]
fn a_gate_that_does_not_reject_its_control_for_the_named_reason_is_not_written() {
    let dir = project("control");
    let with = |change: fn(&mut Wanted)| {
        let mut w = wanted();
        change(&mut w);
        refused(&dir, &w)
    };
    assert!(with(|w| w.broken = b"good\n".to_vec()).contains("still pass with your file at data/broken.txt"));
    assert!(with(|w| w.says = Some("something else".into())).contains("they do not print the text"));
    assert!(with(|w| w.test = "exit 1".into()).contains("does not pass in a fresh clone"));
    assert!(with(|w| w.test = "no-such-program-of-pdd".into()).contains("does not pass in a fresh clone"));
    assert!(with(|w| w.says = Some("a.bad line".into())).contains("they do not print the text"), "text, no pattern");
    // The program is missing only when the broken file is there: that is no rejection, whatever the shell prints.
    let missing = "test ! -f data/broken.txt || { echo 'a bad line'; no-such-program-of-pdd; }";
    let mut w = wanted();
    w.test = missing.into();
    assert!(refused(&dir, &w).contains("cannot start the test command"));
    w = wanted();
    w.test = format!("echo 'a bad line'; {TEST}");
    assert!(refused(&dir, &w).contains("print the text all the same"));

    let mut w = wanted();
    w.says = None;
    let why = prepare(&dir, &w).unwrap_err();
    assert!(why.reason.contains("add --says") && why.output.unwrap().contains("broken.txt:1:bad"));
}

#[test]
fn the_trial_sees_only_what_is_in_the_commit() {
    let dir = project("clone");
    write(&dir, ".gitignore", "installed\n");
    commit(&dir);
    write(&dir, "installed", "");
    let mut w = wanted();
    w.test = format!("test -f installed || {{ echo 'not installed'; exit 1; }}; {TEST}");
    let why = prepare(&dir, &w).unwrap_err();
    assert!(why.reason.contains("fresh clone") && why.output.unwrap().contains("not installed"));
}

#[test]
fn a_file_that_exists_stays_and_its_new_content_is_printed() {
    // `.gitignore` and `pdd.toml` exist, so the gate is still written.
    let dir = project("exists");
    write(&dir, ".gitignore", "target\nplan/*");
    write(&dir, "pdd.toml", "[pool]\nsessions = 3\n");
    write(&dir, "plan/of-the-project.md", "x");
    git(&dir, &["add", "-f", "plan/of-the-project.md"]);
    let before = content(&dir);
    let done = prepare(&dir, &wanted()).unwrap();
    let after = content(&dir);
    assert!(before.iter().all(|(file, text)| after[file] == *text));
    assert!(done.has_gate && done.written.len() == 8, "{done:?}");
    let not_written: BTreeMap<_, _> = done.not_written.iter().map(|n| (n.file.as_str(), n.content.as_str())).collect();
    assert_eq!(
        not_written[".gitignore"],
        "# Files of pdd that nobody commits\n.pdd/work/\n!plan/operations/\n!plan/units/\n!plan/steps.toml\n"
    );
    assert!(not_written["pdd.toml"].contains("code = 2"));
    assert!(done.warnings[0].contains("files in plan/"));
    assert!(done.report().1);

    // One file of the gate exists with another content: the others would make a gate that nobody tried.
    for file in [".pdd/run_tests.sh", ".pdd/gates/tests.toml", ".pdd/controls/tests/broken-file/expect"] {
        let dir = project("mixed");
        write(&dir, file, "name = \"mine\"\n");
        commit(&dir);
        let done = prepare(&dir, &wanted()).unwrap();
        assert_eq!((done.has_gate, done.not_written.len()), (false, 5), "{file}: {done:?}");
        assert_eq!(done.written, ["pdd.toml", ".gitignore", ".pdd/repairs.toml", ".pdd/rules.md", ".pdd/files.toml"]);
        assert_eq!(content(&dir)[file], b"name = \"mine\"\n");
        assert_eq!(done.report().0["init"], "not complete");
    }
}

#[test]
fn the_tests_of_a_change_give_no_result_when_a_program_is_missing() {
    let dir = project("script");
    prepare(&dir, &wanted()).unwrap();
    let code = |test: &str| {
        let script = dir.join(".pdd/run_tests.sh");
        Command::new("sh").arg(script).arg(test).current_dir(dir.join("data")).output().unwrap().status.code()
    };
    assert_eq!((code("true"), code("exit 101"), code("no-such-program-of-pdd")), (Some(0), Some(1), Some(2)));
    // Some languages end a program that failed with 255.
    assert_eq!((code("exit 255"), code("kill -9 $$")), (Some(1), Some(2)));
}

#[test]
fn a_file_that_breaks_nothing_is_refused_also_when_the_copy_differs_in_another_way() {
    let dir = project("harmless");
    let mut w = wanted();
    (w.broken, w.says) = (b"fine\n".to_vec(), Some("FAILED".into()));
    // The copy of a control has no `.git`.
    w.test = "git rev-parse HEAD || { echo FAILED; exit 1; }".into();
    assert!(refused(&dir, &w).contains("without your file"));
    // The text comes long before the end of the output.
    (w.broken, w.test) = (b"bad\n".to_vec(), "echo FAILED 0; seq 3000; ! grep bad data/*.txt".into());
    assert!(refused(&dir, &w).contains("print the text all the same"));
}

#[test]
fn a_link_in_the_commit_leads_no_write_out_of_the_project() {
    let dir = project("committed-link");
    let outside = dir.with_extension("outside");
    let _ = fs::remove_dir_all(&outside);
    write(&outside, "file", "precious");
    std::os::unix::fs::symlink(outside.join("file"), dir.join("pdd.toml")).unwrap();
    std::os::unix::fs::symlink(outside.join("file"), dir.join("data/link.txt")).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("way")).unwrap();
    commit(&dir);
    let mut w = wanted();
    for path in ["data/link.txt", "way/new.txt", "data", "data/a.txt/x"] {
        w.broken_path = path.into();
        assert!(refused(&dir, &w).contains("not a directory or behind a link"), "{path}");
    }
    w.broken_path = "./data/broken.txt".into();
    assert!(prepare(&dir, &w).unwrap().has_gate);

    // A link that comes into the project later is not followed either.
    let control = dir.join(".pdd/controls/tests/broken-file");
    for path in ["data/link.txt", "way/new.txt"] {
        fs::write(control.join("path"), path).unwrap();
        let out =
            Command::new("sh").arg(dir.join(".pdd/run_tests.sh")).arg(TEST).current_dir(&control).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{path}: {out:?}");
    }
    assert_eq!(content(&outside), BTreeMap::from([("file".to_string(), b"precious".to_vec())]));
}

#[test]
fn tests_that_read_every_directory_do_not_find_the_broken_file_by_its_name() {
    let dir = project("search");
    let mut w = wanted();
    w.test = "! find . -name '*broken.txt' | grep . || { echo 'a bad line'; exit 1; }".into();
    assert!(prepare(&dir, &w).unwrap().has_gate);
    // When they look at the content, the message says what to do.
    let dir = project("search-content");
    w.test = "! grep -rx bad . || { echo 'a bad line'; exit 1; }".into();
    assert!(refused(&dir, &w).contains("exclude that directory or file"));
}

#[test]
fn a_timeout_is_named_and_leaves_nothing_behind() {
    let dir = project("timeout");
    let note = dir.with_extension("note");
    let mut w = wanted();
    w.test = format!("test ! -f data/broken.txt || {{ pwd > {}; sleep 60; }}", note.display());
    let why = init(&dir, &w, Duration::from_secs(2)).unwrap_err().reason;
    assert!(why.contains("did not end in 2 seconds"), "{why}");
    let copy = fs::read_to_string(note).unwrap();
    assert!(copy.trim().ends_with("/project") && !Path::new(copy.trim()).exists(), "{copy}");
}

#[test]
fn what_the_project_has_already_is_named_when_it_does_not_fit() {
    let dir = project("same-name");
    write(&dir, ".pdd/gates/mine.toml", "name = \"tests\"\n");
    assert!(refused(&dir, &wanted()).contains(".pdd/gates/mine.toml has the name"));

    let dir = project("line-ends");
    write(&dir, ".gitattributes", "* text eol=crlf\n");
    commit(&dir);
    assert!(refused(&dir, &wanted()).contains(".pdd/** -text"));

    let dir = project("plan-ignored");
    write(&dir, ".gitignore", "plan/\n");
    let done = prepare(&dir, &wanted()).unwrap();
    assert!(done.warnings[0].contains(".gitignore:1:plan/."), "{done:?}");
    for fits in ["plan/*\n", "plan/*\n!plan/operations/\n!plan/units/\n!plan/operations/*\n"] {
        write(&dir, ".gitignore", fits);
        assert!(prepare(&dir, &wanted()).unwrap().warnings.is_empty(), "{fits}");
    }

    // The gate is there, but `pdd.toml` does not fit: the next step is to read the problems.
    let dir = project("bad-config");
    write(&dir, "pdd.toml", "[pool]\nsessions = 0\n");
    let (json, ready) = prepare(&dir, &wanted()).unwrap().report();
    assert!(!ready && json["next"].as_str().unwrap().contains("listed in check"), "{json}");
}

#[test]
fn a_file_in_place_of_a_directory_stays() {
    let dir = project("file");
    write(&dir, ".pdd", "mine\n");
    let done = prepare(&dir, &wanted()).unwrap();
    assert!(!done.has_gate && content(&dir)[".pdd"] == b"mine\n", "{done:?}");
}

#[test]
fn nothing_is_written_through_a_link() {
    let dir = project("link");
    let outside = dir.with_extension("outside");
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join(".pdd")).unwrap();
    // This one points to nothing, so a plain write would make the file outside.
    std::os::unix::fs::symlink(outside.join("new.toml"), dir.join("pdd.toml")).unwrap();
    let done = prepare(&dir, &wanted()).unwrap();
    assert!(!done.has_gate, "{done:?}");
    assert_eq!(done.written, [".gitignore"]);
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn wrong_options_are_refused_with_the_reason() {
    let dir = project("options");
    let mut w = wanted();
    for path in ["", "/etc/x", "../x", "a/../../x", ".git/hooks/x", ".pdd/x", "data/"] {
        w.broken_path = path.into();
        assert!(refused(&dir, &w).contains("--as"), "{path}");
    }
    w = wanted();
    w.time_zone = Some("Mars/Olympus".into());
    assert!(refused(&dir, &w).contains("Mars/Olympus"));
    for says in ["", " ", "two\nlines"] {
        w = wanted();
        w.says = Some(says.into());
        assert!(refused(&dir, &w).contains("one line of text"));
    }
    w = wanted();
    w.test = " ".into();
    assert!(refused(&dir, &w).contains("--test"));

    // The candidate could change this script, so the command must name the approved copy.
    write(&dir, "check.sh", TEST);
    commit(&dir);
    w = wanted();
    w.test = "sh check.sh".into();
    assert!(refused(&dir, &w).contains("without {base}"));
    w.test = "sh {base}/check.sh".into();
    assert!(prepare(&dir, &w).unwrap().has_gate);

    assert!(refused(&dir.join("data"), &wanted()).contains("top directory"));
    let empty = project("no-commit");
    fs::remove_dir_all(empty.join(".git")).unwrap();
    git(&empty, &["init", "-q"]);
    assert!(refused(&empty, &wanted()).contains("no commit yet"));
}

#[test]
fn a_project_that_ignores_the_files_of_the_gate_is_told() {
    let dir = project("ignored");
    write(&dir, ".gitignore", ".pdd/\n");
    commit(&dir);
    assert!(refused(&dir, &wanted()).contains(":1:.pdd/"));
}

/// Everything that pdd can bring.
fn everything() -> Wanted {
    Wanted {
        parts: Parts {
            proofs: true,
            visible: vec!["src/pages/".into(), "a \"file\".html".into()],
            ci: Some(Ci::GitHub),
        },
        ..wanted()
    }
}

#[test]
fn a_project_gets_the_files_of_the_parts_that_it_wants() {
    let dir = project("parts");
    let done = prepare(&dir, &everything()).unwrap();
    assert!(
        done.report().1 && done.not_written.is_empty() && done.held_back.is_empty() && done.warnings.is_empty(),
        "{done:?}"
    );
    for file in [
        "core/src/lib.rs",
        ".github/workflows/evidence.yml",
        ".pdd/ci_setup.sh",
        ".pdd/controls/shown/accept-reason/head/page.py",
    ] {
        assert!(done.written.iter().any(|f| f == file), "{file}: {:?}", done.written);
    }
    let kinds = done.check.as_ref().unwrap();
    assert_eq!(kinds[0].gates, ["shown", "approved", "tests", "claims"]);
    assert!(
        kinds.iter().all(|k| k.kind == "code" || !k.gates.is_empty()),
        "each step of a unit has its gate: {kinds:?}"
    );
    let now = content(&dir);
    let text = |file: &str| String::from_utf8(now[file].clone()).unwrap();
    let trusted: toml::Table = text("trusted.toml").parse().unwrap();
    assert_eq!(trusted["shown"]["paths"].as_array().unwrap()[1].as_str(), Some("a \"file\".html"));
    assert!(trusted["allow"].as_array().unwrap().is_empty());
    assert!(text(".gitignore").ends_with("target/\n.pdd/tools/page_check/node_modules/\n"));
    let tools = &load(&dir).unwrap().project.worker.command;
    assert!(tools.iter().any(|t| t.contains("unit_gate.py") && t.contains("bash evidence/")), "{tools:?}");

    commit(&dir);
    let again = prepare(&dir, &everything()).unwrap();
    assert!(again.written.is_empty() && again.not_written.is_empty() && again.report().1, "{again:?}");

    let dir = project("visible-only");
    let mut w = everything();
    w.parts.proofs = false;
    w.parts.ci = Some(Ci::None);
    let done = prepare(&dir, &w).unwrap();
    assert!(done.report().1 && done.written.iter().any(|f| f == ".pdd/tools/lib.py"), "{done:?}");
    for no in ["core/", ".github/", ".pdd/ci_setup.sh", ".pdd/gates/unit-", ".pdd/tools/claims.py"] {
        assert!(!done.written.iter().any(|f| f.starts_with(no)), "{no}: {:?}", done.written);
    }
}

#[test]
fn pdd_takes_the_ci_that_belongs_to_the_address_of_the_repository() {
    let mut w = wanted();
    w.parts.ci = None;
    for (n, url, github) in [
        (0, "git@github.com:a/b.git", true),
        (1, "https://git.example.org/github/b", false),
        (2, "git@gitlab.com:a/b.git", false),
    ] {
        let dir = project(&format!("address-{n}"));
        git(&dir, &["remote", "add", "a", "https://github.com/a/fork"]);
        git(&dir, &["remote", "add", "origin", url]);
        let done = prepare(&dir, &w).unwrap();
        assert_eq!(done.written.iter().any(|f| f == ".github/workflows/pdd.yml"), github, "{done:?}");
        let gitlab = n == 2;
        assert_eq!(done.written.iter().any(|f| f == ".gitlab/pdd.yml"), gitlab, "{done:?}");
        assert_eq!(done.warnings.iter().any(|w| w.contains("pdd ci --base")), !github && !gitlab, "{done:?}");
    }
}

#[test]
fn files_of_the_owner_stay_beside_the_ones_of_pdd() {
    let dir = project("own-files");
    for (file, text) in [
        ("Cargo.toml", "[workspace]\n"),
        (".github/PULL_REQUEST_TEMPLATE.md", "mine\n"),
        ("trusted.toml", "mine = 1\n"),
    ] {
        write(&dir, file, text);
    }
    commit(&dir);
    let before = content(&dir);
    let done = prepare(&dir, &everything()).unwrap();
    let after = content(&dir);
    assert!(before.iter().all(|(file, text)| after[file] == *text));
    let mut left: Vec<_> = done.not_written.iter().map(|n| n.file.as_str()).collect();
    left.sort();
    assert_eq!(left, [".github/pull_request_template.md", "Cargo.toml", "trusted.toml"]);
    assert!(done.warnings.iter().any(|w| w.contains("add \"core\" to the members")) && done.report().1, "{done:?}");

    // What the owner makes of a beginning is theirs.
    commit(&dir);
    write(&dir, "core/src/lib.rs", "// a unit\n");
    write(&dir, ".pdd/ci_setup.sh", "npm ci\n");
    let again = prepare(&dir, &everything()).unwrap();
    assert!(again.written.is_empty() && again.not_written.len() == 3 && again.report().1, "{again:?}");
    assert_eq!(content(&dir)[".pdd/ci_setup.sh"], b"npm ci\n");

    // A tool with this name is something else, so its gates would be a mix that nobody tried.
    let dir = project("own-tool");
    write(&dir, ".pdd/tools/lib.py", "mine\n");
    commit(&dir);
    let done = prepare(&dir, &everything()).unwrap();
    assert!(!done.report().1 && done.not_written[0].file == ".pdd/tools/lib.py", "{done:?}");
    assert!(!dir.join(".pdd/gates/shown.toml").exists() && done.held_back.iter().any(|f| f == ".pdd/gates/shown.toml"));

    // So is a directory core/ of the project.
    let dir = project("own-core");
    write(&dir, "core/main.py", "mine\n");
    commit(&dir);
    let done = prepare(&dir, &everything()).unwrap();
    assert!(!done.report().1 && !dir.join("core/Cargo.toml").exists(), "{done:?}");
    assert!(done.warnings.iter().any(|w| w.contains("core/ holds something else")));
}

#[test]
fn the_ci_file_and_the_format_of_a_project_on_gitlab_stay() {
    let dir = project("gitlab");
    write(&dir, ".gitlab-ci.yml", "test:\n  script: make\n# not this: .gitlab/pdd.yml\n");
    write(&dir, ".gitlab/merge_request_templates/default.md", "mine\n");
    commit(&dir);
    let mut w = wanted();
    w.parts.ci = Some(Ci::GitLab);
    let done = prepare(&dir, &w).unwrap();
    let mut left: Vec<_> = done.not_written.iter().map(|n| n.file.as_str()).collect();
    left.sort();
    assert_eq!(left, [".gitlab-ci.yml", ".gitlab/merge_request_templates/Default.md"], "{done:?}");
    assert!(done.report().1 && dir.join(".gitlab/pdd.yml").exists());
    assert!(!dir.join(".github").exists());
    // With the line of pdd in it, the file needs nothing more.
    write(&dir, ".gitlab-ci.yml", "include: .gitlab/pdd.yml\ntest:\n  script: make\n");
    let again = prepare(&dir, &w).unwrap();
    assert!(again.not_written.iter().all(|n| n.file != ".gitlab-ci.yml"), "{again:?}");
}

#[test]
fn a_visible_path_that_is_no_place_in_the_project_is_refused() {
    let dir = project("visible");
    for path in ["", "/etc/", "../x/", ".pdd/", "src/*"] {
        let mut w = wanted();
        w.parts.visible = vec![path.into()];
        assert!(refused(&dir, &w).contains("--visible"), "{path}");
    }
}

fn command(dir: &Path, args: &[&str]) -> (Output, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("init").args(args).current_dir(dir).output().unwrap();
    let json = serde_json::from_slice(&out.stdout).unwrap_or_default();
    (out, json)
}

#[test]
fn the_command_takes_its_options_in_any_order() {
    let dir = project("command");
    let file = dir.join(".git/broken");
    fs::write(&file, "bad\n").unwrap();
    let file = file.to_str().unwrap();
    let all = ["--says", "a bad line", "--test", TEST, "--as", "data/broken.txt", "--broken", file];
    for wrong in [&all[..7], &all[2..6], &[], &["--what", "x"], &[&all[..], &["--test", "true"]].concat()] {
        let (out, _) = command(&dir, wrong);
        assert_eq!(out.status.code(), Some(2), "{wrong:?}");
    }
    let (out, json) = command(&dir, &["--broken", "no/such/file", "--test", TEST, "--as", "x"]);
    assert_eq!((out.status.code(), json["init"].as_str()), (Some(1), Some("not done")));
    let (out, json) = command(&dir, &all[2..]);
    assert_eq!(out.status.code(), Some(1));
    assert!(json["output"].as_str().unwrap().contains("a bad line"), "{json}");
    for wrong in [&["--ci", "jenkins"][..], &["--proofs", "--proofs"], &["--visible"]] {
        assert_eq!(command(&dir, &[&all[..], wrong].concat()).0.status.code(), Some(2), "{wrong:?}");
    }
    let (out, json) = command(&dir, &[&["--visible", "a/", "--ci", "none", "--visible", "b/"], &all[..]].concat());
    assert!(fs::read_to_string(dir.join("trusted.toml")).unwrap().contains("[\"a/\", \"b/\"]"));
    assert_eq!((out.status.code(), json["init"].as_str()), (Some(0), Some("done")), "{json}");
    assert!(json["time_zone"].as_str().is_some_and(|z| !z.is_empty()));
}
