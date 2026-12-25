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
fn the_plugin_has_the_four_skills_and_each_command_in_them_exists() {
    let skills = all();
    assert_eq!(skills.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["answer", "run", "setup", "task"]);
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
    let explained: BTreeSet<&str> =
        text.lines().filter_map(|l| l.strip_prefix("| `")).map(|l| l.split('`').next().unwrap()).filter(|e| *e != "end").collect();
    assert_eq!(explained, printed);
}

#[test]
fn the_answer_skill_names_the_fields_of_the_record_of_a_blocked_task() {
    let dir = empty("record");
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    // The command `true` ends well and leaves no result, which blocks.
    write("pdd.toml", "[budgets.retries]\ncode = 0\n[worker]\ncommand = [\"true\"]\n[review]\nreviewer = false\n");
    write(".claude/agents/implementer.md", "Work.\n");
    write(".gitignore", "plan/*\n!plan/operations/\n.pdd/work/\n");
    write("plan/operations/reject-empty-names.toml", &block(&skill("task"), "toml"));
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "x"]] {
        let who = ["-c", "user.name=t", "-c", "user.email=t@invalid"];
        assert!(Command::new("git").args(who).args(args).current_dir(&dir).status().unwrap().success());
    }
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("run").current_dir(&dir).output().unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["operations"][0]["end"], "blocked", "{json}");
    let record = fs::read_to_string(dir.join("plan/ops/reject-empty-names.json")).unwrap();
    let record: Value = serde_json::from_str(&record).unwrap();
    assert_eq!(record["state"], "Blocked");
    assert_eq!(record["phase"], json["operations"][0]["phase"]);
    assert!(record["pending"]["why"].is_string() && record["findings"].is_array());
    assert!(dir.join(record["worktree"].as_str().unwrap()).is_dir());
    let text = skill("answer");
    for name in ["`plan/ops/<task id>.json`", "`state`", "`Blocked`", "`phase`", "`pending.why`", "`findings`", "`worktree`"] {
        assert!(text.contains(name), "{name}");
    }
}
