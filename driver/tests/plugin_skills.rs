//! The skills of the plugin say how to use this program (proposal 0012, part 3). These tests compare what they say with what
//! the program does, so a change of one that forgets the other fails here. They do not test what Claude makes of a skill.

use pdd_driver::answer::{read_answer, settles, OwnerRules};
use pdd_driver::config::read_operation;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn skill(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin/skills").join(name).join("SKILL.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn all() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin/skills");
    let mut names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names.into_iter().map(|n| (n.clone(), skill(&n))).collect()
}

/// The text of the first code block with this language, without its indentation.
fn block(text: &str, language: &str) -> String {
    let start = text.find(&format!("```{language}\n")).expect("the skill has such a block") + language.len() + 4;
    let end = start + text[start..].find("```").expect("the block ends");
    text[start..end].lines().map(|l| l.trim_start().to_string() + "\n").collect()
}

/// An empty directory for one test.
fn empty(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdd-skills-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn usage() -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn the_plugin_has_the_six_skills_and_each_command_in_them_exists() {
    let skills = all();
    assert_eq!(
        skills.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(),
        ["answer", "handoff", "interview", "run", "setup", "task"]
    );
    let (usage, mut found) = (usage(), 0);
    for (name, text) in &skills {
        assert!(text.starts_with(&format!("---\nname: {name}\ndescription: ")), "{name}");
        for command in text.split("`pdd ").skip(1) {
            let verb = command.split([' ', '`', '\n']).next().unwrap();
            assert!(usage.contains(&format!("pdd {verb}")), "{name}: 'pdd {verb}' is not in: {usage}");
            found += 1;
        }
        for link in text.split("`/pdd:").skip(1) {
            let target = link.split([' ', '`']).next().unwrap();
            assert!(skills.iter().any(|s| s.0 == target), "{name}: there is no /pdd:{target}");
        }
    }
    assert!(found > 10, "the search finds the commands");
}

#[test]
fn the_setup_skill_names_the_version_and_the_options_of_this_program() {
    let text = skill("setup");
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("--version").output().unwrap();
    let version = String::from_utf8(out.stdout).unwrap();
    let number = version.trim().strip_prefix("pdd ").unwrap();
    assert_eq!(number, env!("CARGO_PKG_VERSION"));
    let series = number.rsplit_once('.').unwrap().0;
    assert!(text.contains(&format!("This plugin works with pdd {series}.")));
    assert!(text.contains(&format!("--tag v{number} pdd-driver")));
    // The program understands every option of the example. It then stops, because this is no repository.
    let example = &text[text.find("<example>").unwrap()..];
    let dir = empty("setup");
    let control = dir.join("control");
    fs::write(&control, "x").unwrap();
    let command = block(example, "bash").replace("/tmp/pdd_control.rs", control.to_str().unwrap());
    let script = format!("pdd() {{ {} \"$@\"; }}\n{command}", env!("CARGO_BIN_EXE_pdd"));
    let out = Command::new("sh").args(["-c", &script]).current_dir(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(json["reason"].as_str().unwrap().contains("not a git repository"), "{json}");
}

#[test]
fn the_example_task_is_a_valid_operation_file() {
    let text = skill("task");
    let op = read_operation(Path::new("plan/operations/reject-empty-names.toml"), &block(&text, "toml")).unwrap();
    assert!(op.inputs.iter().all(|i| !op.outputs.contains(i)));
    for field in ["id", "kind", "position", "task", "inputs", "outputs", "after"] {
        assert!(text.contains(&format!("\n- `{field}`: ")), "{field}");
    }
}

#[test]
fn the_example_of_a_step_without_a_task_is_valid() {
    let text = skill("task");
    let part = &text[text.find("<steps_without_a_task>").unwrap()..];
    pdd_driver::plan_picture::read_steps(&block(part, "toml")).unwrap();
}

#[test]
fn the_example_answer_settles_a_block_with_its_findings() {
    let file = empty("answer").join("answer.toml");
    fs::write(&file, block(&skill("answer"), "toml")).unwrap();
    let answer = read_answer(&file).unwrap();
    // 2026-12-26 is day 20813.
    let owner = OwnerRules { today: Ok(20813), max_deferral_days: Some(30) };
    assert_eq!(settles(6, vec![1, 2, 3], &answer, &owner), Ok(true));
    assert_eq!(settles(6, vec![1, 2, 3, 4], &answer, &owner), Ok(false), "a finding without a decision");
}

#[test]
fn the_run_skill_explains_every_end_that_the_program_prints() {
    let source = include_str!("../src/main.rs");
    let printed: BTreeSet<&str> =
        source.split("\"end\": \"").skip(1).map(|s| s.split('"').next().unwrap()).filter(|e| *e != "plan").collect();
    let text = skill("run");
    let explained: BTreeSet<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("| `"))
        .map(|l| l.split('`').next().unwrap())
        .filter(|e| *e != "end")
        .collect();
    assert_eq!(explained, printed);
}

/// A committed project with the example task `reject-empty-names`, and `later`, which comes after it. The command `true`
/// ends well and leaves no result, which blocks.
fn project(test: &str) -> PathBuf {
    let dir = empty(test);
    let task = block(&skill("task"), "toml");
    let later = task.replace("\"reject-empty-names\"", "\"later\"") + "after = [\"reject-empty-names\"]\n";
    write(
        &dir,
        "pdd.toml",
        "[budgets.retries]\ncode = 0\n[worker]\ncommand = [\"true\"]\n[review]\nreviewer = false\n",
    );
    write(&dir, ".claude/agents/implementer.md", "Work.\n");
    write(&dir, ".gitignore", "plan/*\n!plan/operations/\n.pdd/work/\n");
    write(&dir, "plan/operations/reject-empty-names.toml", &task);
    write(&dir, "plan/operations/later.toml", &later);
    commit(&dir);
    dir
}

/// Commit everything, in a new repository when there is none.
fn commit(dir: &Path) {
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "x"]] {
        let who = ["-c", "user.name=t", "-c", "user.email=t@invalid"];
        assert!(Command::new("git").args(who).args(args).current_dir(dir).status().unwrap().success());
    }
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// What the program prints.
fn pdd(dir: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(args).current_dir(dir).output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {out:?}"))
}

/// Each name must be in the skill, in code quotes, and a field of what the program printed.
fn names(name: &str, json: &Value, fields: &[&str]) {
    let text = skill(name);
    for field in fields {
        assert!(text.contains(&format!("`{field}`")), "{name} does not name {field}");
        assert!(json.get(field).is_some(), "{name} names {field}, which is not in {json}");
    }
}

#[test]
fn the_run_and_answer_skills_name_the_fields_that_the_program_prints() {
    let dir = project("record");
    let json = pdd(&dir, &["run"]);
    names("run", &json, &["end", "operations", "wait_for_each_other"]);
    assert_eq!((&json["operations"][0]["end"], &json["operations"][1]["end"]), (&"blocked".into(), &"waiting".into()));
    names("run", &json["operations"][1], &["waits"]);

    let record = fs::read_to_string(dir.join("plan/ops/reject-empty-names.json")).unwrap();
    let record: Value = serde_json::from_str(&record).unwrap();
    names("answer", &record, &["state", "phase", "findings", "worktree"]);
    assert_eq!((&record["state"], &record["phase"]), (&"Blocked".into(), &json["operations"][0]["phase"]));
    assert!(record["pending"]["why"].is_string() && dir.join(record["worktree"].as_str().unwrap()).is_dir());
    let text = skill("answer");
    for name in ["`plan/ops/<task id>.json`", "`Blocked`", "`pending.why`"] {
        assert!(text.contains(name), "{name}");
    }

    let phase = record["phase"].as_u64().unwrap();
    let file = dir.join("plan/answer.toml");
    for (answer, fields) in [
        ("x = 1".to_string(), &["answer", "problems"][..]),
        (format!("operation = \"reject-empty-names\"\nblock = {phase}\ntext = \"\"\n"), &["answer", "mistakes"]),
        ("operation = \"reject-empty-names\"\nblock = 0\ntext = \"x\"\n".into(), &["answer", "block"]),
        ("operation = \"no-such-task\"\nblock = 1\ntext = \"x\"\n".into(), &["answer", "reason"]),
        (format!("operation = \"reject-empty-names\"\nblock = {phase}\ntext = \"Go on.\"\n"), &["answer", "warnings"]),
    ] {
        fs::write(&file, answer).unwrap();
        let json = pdd(&dir, &["answer", file.to_str().unwrap()]);
        names("answer", &json, fields);
        assert!(text.contains(&format!("`{}`", json["answer"].as_str().unwrap())), "{json}");
    }
    names("answer", &pdd(&dir, &["cancel", "reject-empty-names"]), &["would_cancel", "next"]);

    write(&dir, "pdd.toml", "x = 1\n");
    names("run", &pdd(&dir, &["run"]), &["start", "problems"]);
}

#[test]
fn the_setup_skill_names_the_fields_and_the_ends_of_an_update() {
    let dir = project("update");
    let text = skill("setup");
    let not_done = pdd(&dir, &["update"]);
    names("setup", &not_done, &["update", "reason"]);
    write(&dir, ".git/broken", "x");
    let options = [
        "init",
        "--test",
        "test ! -f broken || { echo no; exit 1; }",
        "--broken",
        ".git/broken",
        "--as",
        "broken",
        "--says",
        "no",
    ];
    pdd(&dir, &options);
    commit(&dir);
    let done = pdd(&dir, &["update"]);
    let fields = [
        "update",
        "from",
        "to",
        "written",
        "joined",
        "conflicts",
        "removed",
        "left",
        "not_written",
        "held_back",
        "warnings",
        "next",
    ];
    names("setup", &done, &fields);
    assert_eq!((&not_done["update"], &done["update"]), (&"not done".into(), &"done".into()));
    let part = &text[text.find("<update>").unwrap()..];
    for end in ["not done", "done", "not complete"] {
        assert!(part.contains(&format!("- `{end}`: ")), "{end}");
    }
}

#[test]
fn the_setup_skill_names_the_fields_and_the_ends_of_init() {
    let dir = project("init");
    write(&dir, ".git/broken", "x");
    let options =
        ["init", "--test", "test ! -f broken || { echo no; exit 1; }", "--broken", ".git/broken", "--as", "broken"];
    let text = skill("setup");
    let not_done = pdd(&dir, &options);
    names("setup", &not_done, &["init", "reason", "output"]);
    let done = pdd(&dir, &[&options[..], &["--says", "no"]].concat());
    names("setup", &done, &["init", "written", "not_written", "warnings", "time_zone", "next"]);
    write(&dir, ".pdd/gates/tests.toml", "name = \"mine\"\n");
    let not_complete = pdd(&dir, &[&options[..], &["--says", "no"]].concat());
    for (json, end) in [(not_done, "not done"), (done, "done"), (not_complete, "not complete")] {
        assert_eq!(json["init"], end);
        assert!(text.contains(&format!("- `{end}`: ")), "{end}");
    }
    let note = "Add a rule for your test command";
    assert!(include_str!("../src/init.rs").contains(note));
    assert!(text.split_whitespace().collect::<Vec<_>>().join(" ").contains(note));
}

#[test]
fn each_skill_names_the_lock_that_a_run_takes() {
    let dir = project("lock");
    write(&dir, "plan/lock", "");
    assert!(pdd(&dir, &["run"])["reason"].as_str().unwrap().contains("plan/lock exists"));
    for (name, text) in all() {
        assert!(text.contains("`plan/lock`") && text.contains("`pgrep -x pdd`"), "{name}");
    }
}

/// `allowed-tools` lets a tool run without a question. `git diff --output=FILE` writes a file, and a finding can hold text
/// that a session wrote, so only commands that change nothing with any argument may be here.
#[test]
fn the_skills_allow_no_tool_that_can_change_something_and_only_the_user_starts_a_run() {
    let allowed = [
        ("answer", None),
        ("handoff", None),
        ("interview", None),
        ("run", Some("Bash(pdd check)")),
        ("setup", Some("Bash(pdd --version) Bash(pdd check)")),
        ("task", Some("Bash(pdd check)")),
    ];
    for ((name, text), (its, tools)) in all().iter().zip(allowed) {
        let header = text.split("---\n").nth(1).unwrap();
        assert_eq!(name, its);
        assert_eq!(header.lines().find_map(|l| l.strip_prefix("allowed-tools: ")), tools, "{name}");
        let fields = ["name", "description", "argument-hint", "allowed-tools", "disable-model-invocation"];
        assert!(header.lines().all(|l| fields.contains(&l.split(':').next().unwrap())), "{name}: {header}");
        assert_eq!(header.contains("\ndisable-model-invocation: true\n"), name == "run", "{name}");
    }
}

/// The driver starts a position only with its agent file, so a missing one stops a unit in the middle.
#[test]
fn the_plugin_has_the_instructions_of_every_position_of_a_unit() {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin/agents");
    for position in pdd_driver::unit_branch::Position::ALL {
        let name = position.name();
        let text = fs::read_to_string(agents.join(format!("{name}.md"))).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.starts_with(&format!("---\nname: {name}\ndescription: ")), "{name}");
        for needed in ["result_file", "result_schema", "need-info"] {
            assert!(
                name == "reviewer" && needed == "need-info" || text.contains(needed),
                "{name} does not say {needed}"
            );
        }
        let example = text.split("<example>\n").nth(1).unwrap().split("\n</example>").next().unwrap();
        let example: serde_json::Value =
            serde_json::from_str(&example.replace('\n', "")).unwrap_or_else(|e| panic!("{name}: {e}"));
        let schema = fs::read_to_string(agents.join("../../.pdd/schemas/result.schema.json")).unwrap();
        let schema: serde_json::Value = serde_json::from_str(&schema).unwrap();
        assert!(jsonschema::is_valid(&schema, &example), "{name}: its example is no valid result");
    }
}

#[test]
fn the_examples_of_the_interview_skill_make_a_page_and_pass_the_check() {
    let text = skill("interview");
    let (dir, outside) = (empty("interview"), empty("interview-round"));
    let round = outside.join("round.toml");
    fs::write(&round, block(&text, "toml")).unwrap();
    let round = round.to_str().unwrap();
    let json = pdd(&dir, &["interview", round]);
    assert_eq!((&json["round"], &json["questions"]), (&2.into(), &2.into()), "{json}");
    names("interview", &json, &["page"]);
    assert!(fs::read_to_string(json["page"].as_str().unwrap()).unwrap().contains("What I understood"));

    write(&dir, "requirements/bookings.toml", &block(&text, "requirements"));
    write(&dir, "plan/units/bookings.toml", &block(&text, "unit"));
    let json = pdd(&dir, &["interview", "--check", "bookings"]);
    names("interview", &json, &["problems"]);
    assert!(json["problems"][0].to_string().contains("glossary.toml"), "{json}");
    write(&dir, "glossary.toml", &block(&text, "glossary"));
    let json = pdd(&dir, &["interview", "--check", "bookings"]);
    assert_eq!((&json["interview"], &json["requirements"]), (&"ready".into(), &2.into()), "{json}");
}

#[test]
fn the_handoff_skill_names_the_parts_that_the_file_of_this_repository_has() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (ours, text) = (fs::read_to_string(root.join("VERIFICATION.md")).unwrap(), skill("handoff"));
    let mut last = 0;
    for part in ["<context>", "<rules>", "<checks>", "<recovery>", "<results>"] {
        assert!(ours.contains(&format!("\n{part}\n")), "{part}");
        let at = text.find(&format!("**`{part}`.**")).unwrap_or_else(|| panic!("the form does not name {part}"));
        assert!(at > last, "{part} is not in this order");
        last = at;
    }
}

#[test]
fn a_round_that_breaks_a_rule_of_the_interview_makes_no_page() {
    let (dir, outside) = (empty("round"), empty("round-outside"));
    let good = block(&skill("interview"), "toml");
    let one = &good[good.rfind("[[question]]").unwrap()..];
    let six: String = (0..6).map(|n| one.replace("\"late\"", &format!("\"late{n}\""))).collect();
    let inside = dir.join("round.toml");
    fs::write(&inside, &good).unwrap();
    let json = pdd(&dir, &["interview", inside.to_str().unwrap()]);
    assert!(json["reason"].as_str().unwrap().contains("is in the repository"), "{json}");
    for (name, round, why) in [
        ("no-number", good.replace("round = 2\n", ""), "needs `round`"),
        ("no-question", good[..good.find("[[question]]").unwrap()].to_string(), "needs a question"),
        ("eight", format!("{good}\n{six}"), "at most 7"),
        ("too-early", good.replace("after = [\"goal\"]", "after = [\"late\"]"), "keep it for the next round"),
        ("no-example", good.replace("example = \"It is", "note = \"It is"), "needs an example"),
        ("not-yes", good.replace("\"Yes. The end", "\"The end"), "starts with \"Yes\""),
    ] {
        let file = outside.join(format!("{name}.toml"));
        fs::write(&file, round).unwrap();
        let json = pdd(&dir, &["interview", file.to_str().unwrap()]);
        assert!(json["reason"].as_str().is_some_and(|r| r.contains(why)), "{name}: {json}");
        assert!(!file.with_extension("html").exists(), "{name}");
    }
}

#[test]
fn a_unit_that_does_not_name_its_requirements_is_not_ready() {
    let dir = empty("not-named");
    let json = pdd(&dir, &["interview", "--check", "bookings"]);
    assert!(json["problems"][0].to_string().contains("it is not there"), "{json}");
    let unit = block(&skill("interview"), "unit").replace("requirements/bookings.toml", "docs/standard.md");
    write(&dir, "plan/units/bookings.toml", &unit);
    let json = pdd(&dir, &["interview", "--check", "bookings"]);
    assert!(json["problems"][0].to_string().contains("to `requirements`"), "{json}");
}

#[test]
fn a_ready_program_is_installed_only_with_the_hash_of_the_list() {
    let setup = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin/skills/setup");
    let version = env!("CARGO_PKG_VERSION");
    // The list has a line for each target of the script, or none before the first release.
    let script = fs::read_to_string(setup.join("install_pdd.sh")).unwrap();
    let mut targets: Vec<&str> = script
        .lines()
        .filter_map(|l| l.split_once(") target=")?.1.strip_suffix(" ;;"))
        .filter(|t| *t != "none")
        .collect();
    targets.sort();
    let list = fs::read_to_string(setup.join("programs.sha256")).unwrap();
    let lines: Vec<&str> = list.lines().filter(|l| !l.starts_with('#')).collect();
    let mut names: Vec<&str> = lines.iter().map(|l| l.split_once("  ").unwrap().1).collect();
    names.sort();
    let want: Vec<String> = targets.iter().map(|t| format!("pdd-v{version}-{t}.tar.gz")).collect();
    assert!(targets.len() == 4 && (names.is_empty() || names == want), "{names:?}");

    let dir = empty("install");
    let sh = |text: &str| {
        Command::new("sh")
            .args(["-c", text])
            .current_dir(&dir)
            .env("PDD_DOWNLOADS", format!("file://{}", dir.display()))
            .output()
            .unwrap()
    };
    write(&dir, "pdd", "#!/bin/sh\necho a stand-in\n");
    let made = sh(&format!(
        "chmod +x pdd && mkdir v9.9.9 && for t in {}; do tar -czf v9.9.9/pdd-v9.9.9-$t.tar.gz pdd; done && cd v9.9.9 && \
         if command -v sha256sum > /dev/null; then sha256sum *; else shasum -a 256 *; fi > ../list",
        targets.join(" ")
    ));
    assert!(made.status.success(), "{made:?}");
    let install = |version: &str, list: &str| {
        sh(&format!("sh '{}' {version} {list} bin", setup.join("install_pdd.sh").display()))
    };
    assert_eq!(install("9.9.8", "list").status.code(), Some(3), "a version that is not on the list");
    assert_eq!(install("9.9.9", "no-list").status.code(), Some(3), "a project without a list");
    sh("sed 's/^......../00000000/' list > wrong");
    assert_eq!(install("9.9.9", "wrong").status.code(), Some(1));
    assert!(!dir.join("bin").exists());
    let done = install("9.9.9", "list");
    assert!(done.status.success() && done.stdout == b"a stand-in\n", "{done:?}");
}

#[test]
fn the_workflow_of_the_template_installs_this_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let install = format!(
        "cargo install --locked --git https://github.com/johnny-godoy/proof-driven-development --tag v{} pdd-driver",
        env!("CARGO_PKG_VERSION")
    );
    for file in ["template/.github/workflows/pdd.yml", "plugin/skills/setup/SKILL.md"] {
        assert!(fs::read_to_string(root.join(file)).unwrap().contains(&install), "{file}");
    }
}
