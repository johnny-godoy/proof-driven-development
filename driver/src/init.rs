//! `pdd init`: prepare a project (proposal 0012, part 2).
//!
//! It writes `pdd.toml`, the lines for `.gitignore`, and one gate that runs the project's tests, with one negative control. It also
//! writes the files for CI, for proofs and for the evidence of visible changes, as the owner wants them (proposal 0022).
//! It changes no file that exists: it prints what it would have written there.
//!
//! The gate is tried before it is written, in a clone of the commit HEAD, because the driver runs gates in such a clone.
//! The tests must pass there, and they must fail with the file that the owner names. A gate that fails one of these is not
//! written. This is I/O outside the verified core (SAMPLED ON CODE).

use crate::config::{load, Problem};
use crate::gates::{checkout, clone_at, control_dir, run_gate, BASE};
use crate::git::{git, git_bytes, git_line};
use crate::receipts::{hex, sha256};
use crate::start::{check, KindPlan};
use crate::template::{self, ci_of, is_a_beginning, valid_visible, Ci, Parts, GITLAB_CI};
use crate::update::{hashes, record_of, write_record, Has, Record, RECORD};
use crate::worker::stop_marked;
use jiff::tz::TimeZone;
use pdd_core::gate_plan::spec::GateResult;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Component, Path};
use std::time::{Duration, Instant};

const GATE: &str = "tests";
const CONTROL: &str = "broken-file";
pub(crate) const SCRIPT: &str = ".pdd/run_tests.sh";
pub(crate) const SCRIPT_TEXT: &str = include_str!("run_tests.sh");
/// What the driver writes in a project and nobody commits.
const PAGE_TOOLS: &str = ".pdd/tools/page_check/node_modules/";
const IGNORED: [&str; 5] = [".pdd/work/", "plan/*", "!plan/operations/", "!plan/units/", "!plan/steps.toml"];

/// What the owner says about the project.
#[derive(Debug, Clone)]
pub struct Wanted {
    /// The shell command that runs the tests, in a fresh clone.
    pub test: String,
    /// The content of a file that breaks the tests, and its path in the project.
    pub broken: Vec<u8>,
    pub broken_path: String,
    /// Text that the tests print when they fail because of that file. Without it, nothing is written.
    pub says: Option<String>,
    /// The owner's time zone. Without it, the one of this computer.
    pub time_zone: Option<String>,
    /// What the project gets beside the gate for its tests.
    pub parts: Parts,
}

/// A file that exists with another content, and what `pdd init` would have written.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct NotWritten {
    pub file: String,
    pub content: String,
}

/// What `pdd init` did.
#[derive(Debug, serde::Serialize)]
pub struct Prepared {
    pub written: Vec<String>,
    /// Files that already had exactly this content.
    pub already_there: Vec<String>,
    pub not_written: Vec<NotWritten>,
    /// Whether the gate is in the project. It is not when one of its files exists with another content, because a mix of
    /// old and new files is a gate that nobody tried.
    pub has_gate: bool,
    /// Files that were not written because another file of pdd, on which they depend, exists with another content.
    pub held_back: Vec<String>,
    pub time_zone: String,
    pub warnings: Vec<String>,
    /// The result of the check of the configuration afterwards. `pdd check` also checks the operation files of the last commit,
    /// and this does not.
    pub check: Result<Vec<KindPlan>, Vec<Problem>>,
}

/// Why `pdd init` stopped, with the end of the output of the tests when they ran.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub reason: String,
    pub output: Option<String>,
}

impl From<String> for Refused {
    fn from(reason: String) -> Refused {
        Refused { reason, output: None }
    }
}

pub(crate) struct NewFile {
    pub(crate) path: String,
    pub(crate) content: Vec<u8>,
}

pub(crate) fn new_file(path: impl Into<String>, content: impl Into<Vec<u8>>) -> NewFile {
    NewFile { path: path.into(), content: content.into() }
}

/// The path of the broken file must stay in the project and out of the directories of git and pdd.
fn valid_path(path: &str) -> bool {
    let mut parts = Path::new(path).components();
    let normal = parts.clone().all(|c| matches!(c, Component::Normal(_)));
    let first = parts.next().map(|c| c.as_os_str().to_ascii_lowercase());
    normal && !path.ends_with('/') && !path.contains(['\n', '\r']) && first.is_some_and(|f| f != ".git" && f != ".pdd")
}

/// The name of the time zone that the owner gave, or of this computer.
fn time_zone(given: Option<&str>) -> Result<String, String> {
    match given {
        Some(name) => TimeZone::get(name).map(|_| name.to_string()).map_err(|e| format!("the time zone '{name}': {e}")),
        None => TimeZone::try_system().ok().and_then(|z| z.iana_name().map(str::to_string)).ok_or_else(|| {
            "this computer does not name its time zone: add --time-zone, for example America/Santiago".into()
        }),
    }
}

/// The rule that lets a session run the tests, when the command is one that a rule can name.
fn test_tool(test: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || " _./-=".contains(c);
    test.chars().all(plain).then(|| format!(",Bash({test}:*)"))
}

fn toml_text(text: &str) -> String {
    toml::Value::from(text).to_string()
}

fn project_file(test: &str, zone: &str, parts: &Parts) -> String {
    let tool = test_tool(test);
    let note = if tool.is_some() {
        ""
    } else {
        "# Add a rule for your test command, so a session can run it before the gate does.\n"
    };
    let own_check = if parts.proofs { ",Bash(python3 .pdd/tools/unit_gate.py:*)" } else { "" };
    let own_evidence = if parts.visible.is_empty() { "" } else { ",Bash(bash evidence/*)" };
    let tools = format!("Read,Grep,Glob,Edit,Write{}{own_check}{own_evidence}", tool.unwrap_or_default());
    format!(
        "# The configuration of pdd for this project.\n\n\
         # How often a session may try again when a gate fails, for each kind of operation. The steps of a unit have\n\
         # gates in a project with proofs.\n\
         [budgets.retries]\ncode = 2\nunit-spec = 2\nunit-statements = 2\nunit-attack = 2\nunit-kill = 2\nunit-code = 2\n\n\
         # A due date in an answer counts in these days.\n\
         [humans.owner]\ntime_zone = {}\n\n\
         # A larger commit is hard to read. `pdd ci` refuses it, unless its message ends with `Large-Commit: <reason>`.\n\
         [commits]\nmost_lines = 400\n\n\
         # A finding of a review can wait for at most this many days. Above this number of open ones with the same files, their fixes\n\
         # go before other new work.\n\
         [review]\nmax_deferral_days = 30\nmax_open_deferrals_per_area = 10\n\n\
         # When a task gets stuck, a planner session may add at most this many tasks before it, once. Then pdd asks you.\n\
         # `planner = false` turns it off. `.pdd/repairs.toml` says what it may do.\n\
         [plan]\nplanner = true\nmax_new_tasks = 4\n\n\
         # Worker, reviewer and planner sessions at the same time. Each one uses the limits of your subscription.\n\
         [pool]\nsessions = 1\n\n\
         [worker]\n\
         # Where the sessions run: \"here\", with the command below, or \"cloud\", where each task gets a cloud session of its own.\n\
         # Then `/pdd:run` starts them, and pdd pushes one branch for each to `origin`.\n\
         place = \"here\"\n\
         # `dontAsk` denies every tool that the list does not name. The option that takes a list must not come last: the driver\n\
         # adds the prompt as the last argument, and the list would take it.\n\
         # This is not a sandbox: your tests run any code with your rights. Run only tasks that you wrote.\n\
         {note}command = [\n    \"claude\", \"-p\",\n    \"--output-format\", \"json\",\n    \"--allowedTools\", {},\n    \
         \"--permission-mode\", \"dontAsk\",\n]\ntimeout_seconds = 3600\n",
        toml_text(zone),
        toml_text(&tools),
    )
}

/// The files of the gate. The gate file comes last, so a gate never exists without its control.
fn gate_files(wanted: &Wanted, says: &str) -> Vec<NewFile> {
    let control = format!(".pdd/controls/{GATE}/{CONTROL}");
    let gate = format!(
        "# Runs the tests of this project. `pdd init` tried it: it rejects its negative control.\n\
         name = \"{GATE}\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 10\n\
         command = [\"sh\", \"{BASE}/{SCRIPT}\", {}]\ninputs = []\nnegative_controls = [\"{CONTROL}\"]\n",
        toml_text(&wanted.test),
    );
    vec![
        new_file(SCRIPT, SCRIPT_TEXT),
        new_file(format!("{control}/content"), wanted.broken.clone()),
        new_file(format!("{control}/path"), format!("{}\n", wanted.broken_path)),
        new_file(format!("{control}/expect"), format!("{says}\n")),
        new_file(format!(".pdd/gates/{GATE}.toml"), gate),
    ]
}

/// Write one file of the project, and never over something that exists.
pub(crate) fn write_new(root: &Path, file: &NewFile) -> Result<(), String> {
    let path = root.join(&file.path);
    let fail = |e: std::io::Error| format!("{}: {e}", file.path);
    fs::create_dir_all(path.parent().unwrap_or(root)).map_err(fail)?;
    let mut new = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(fail)?;
    new.write_all(&file.content).map_err(|e| {
        // A part of a file would look like a file of the owner the next time.
        let _ = fs::remove_file(&path);
        fail(e)
    })
}

/// Whether something is at the path of this file already, and if so, whether it is this file. A link is something else, also
/// when it is one of the directories above, because a write through it can end outside the project. So is a file in place of
/// a directory.
pub(crate) fn existing(root: &Path, file: &NewFile) -> Option<bool> {
    let mut path = root.to_path_buf();
    for part in Path::new(&file.path) {
        path.push(part);
        let meta = fs::symlink_metadata(&path).ok()?;
        if meta.file_type().is_symlink() || (path != root.join(&file.path) && !meta.is_dir()) {
            return Some(false);
        }
    }
    Some(fs::read(&path).is_ok_and(|now| now == file.content))
}

/// Remove what is at `path`. A link is removed, and not what it points to.
fn remove(path: &Path) -> Result<(), String> {
    let done = match fs::symlink_metadata(path) {
        Err(_) => return Ok(()),
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    };
    done.map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether a file can be put at `path` below `root`: no link on the way, only directories above it, and no directory there.
pub(crate) fn has_place(root: &Path, path: &str) -> bool {
    let target = root.join(path);
    let mut now = root.to_path_buf();
    for part in Path::new(path) {
        now.push(part);
        let Ok(meta) = fs::symlink_metadata(&now) else { return true };
        if meta.file_type().is_symlink() || meta.is_dir() != (now != target) {
            return false;
        }
    }
    true
}

/// The line in which the script says why there is no result.
fn reason_in(output: &str) -> Option<&str> {
    output.lines().rev().find_map(|l| l.strip_prefix("pdd: "))
}

/// Try the gate in a clone of the commit HEAD. The tests must pass there. In the copy of the project that a control uses,
/// they must pass without the broken file and fail with it, so the file is the only reason.
fn try_gate(
    repo: &Path,
    files: &[NewFile],
    others: &[NewFile],
    wanted: &Wanted,
    timeout: Duration,
) -> Result<(), Refused> {
    let clone = clone_at(repo, "HEAD")?;
    let dir = clone.path();
    let path = &wanted.broken_path;
    if !has_place(dir, path) {
        return Err(
            format!("--as '{path}' must be a new or a normal file, and not a directory or behind a link").into()
        );
    }
    // The gate must be the one that `pdd init` writes, also when the project has one with this name.
    remove(&dir.join(".pdd"))?;
    // The other files are there too, because the tests must also pass beside them.
    let new = others.iter().filter(|f| existing(dir, f).is_none());
    let files: Vec<&NewFile> = files.iter().chain(new).collect();
    for file in &files {
        write_new(dir, file)?;
    }
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    git_bytes(dir, &[&["--literal-pathspecs", "add", "--force", "--"], &paths[..]].concat())?;
    let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid", "-c", "commit.gpgSign=false"];
    // The commit is empty when the project has exactly this gate already.
    git_bytes(dir, &[&who[..], &["commit", "-q", "--no-verify", "--allow-empty", "-m", "try the gate"]].concat())?;
    let commit = git_line(dir, &["rev-parse", "HEAD"])?;
    let base = checkout(dir, &commit)?;
    if let Some(file) = files
        .iter()
        .find(|f| f.path.starts_with(".pdd/") && fs::read(base.path().join(&f.path)).ok().as_ref() != Some(&f.content))
    {
        let why =
            "git changes this file when it checks it out, for example its line ends: add the line '.pdd/** -text' to \
                   .gitattributes and commit it";
        return Err(format!("{}: {why}", file.path).into());
    }

    // `load` refuses a test command that names a script of the project without `{base}`.
    remove(&dir.join("pdd.toml"))?;
    write_new(dir, &new_file("pdd.toml", ""))?;
    let config = load(dir).map_err(|ps| {
        let why = ps.into_iter().map(|p| p.reason).collect::<Vec<_>>().join("; ");
        format!(
            "{why}. Give the command that runs all your tests, for example 'python3 -m pytest', or a target of make or npm. A \
             script that tests the directory where it starts can also have {{base}}/ before its name"
        )
    })?;
    git_bytes(dir, &["checkout", "-q", "--force", "HEAD"])?;
    let gate = config.gates.iter().find(|g| g.name == GATE).ok_or_else(|| "the gate was lost".to_string())?;

    // One run of the script, and why it gave no pass.
    let mark = mark(repo);
    let run = |place: &Path, base: &Path| -> (GateResult, String, String) {
        let start = Instant::now();
        let (result, output) = run_gate(gate, place, Some((&commit, base)), &[], timeout, &mark);
        let why = match reason_in(&output) {
            Some(why) => why.to_string(),
            None if start.elapsed() >= timeout => format!("the tests did not end in {} seconds", timeout.as_secs()),
            None => "the tests fail".into(),
        };
        (result, output, why)
    };
    let refuse = |reason: String, output: String| Err(Refused { reason, output: Some(output) });

    let (result, output, why) = run(dir, base.path());
    if !matches!(result, GateResult::Pass) {
        let plain = clone_at(repo, "HEAD")?;
        if matches!(run(plain.path(), base.path()).0, GateResult::Pass) {
            let why = "your tests pass, but not when the files of pdd are there: they also read .pdd/ or another new file, so \
                       exclude that directory or file";
            return refuse(why.into(), output);
        }
        return refuse(
            format!(
                "'{}' does not pass in a fresh clone of the commit HEAD: {why}. A clone has no submodules and no file that git \
                 ignores, such as installed packages",
                wanted.test
            ),
            output,
        );
    }
    // Code of the project ran, so take a new checkout each time, as the driver does.
    let base = checkout(dir, &commit)?;
    let control = control_dir(&base.path().join(".pdd/controls"), GATE, CONTROL);
    remove(&control.join("path"))?;
    if wanted.says.is_none() {
        // An empty text is in every output.
        remove(&control.join("expect"))?;
    }
    let (result, output, why) = run(&control, base.path());
    if !matches!(result, GateResult::Pass) {
        let copy = "without your file, in the copy of the project that the control uses (a copy with no .git)";
        return refuse(format!("{copy}: {why}"), output);
    }
    let base = checkout(dir, &commit)?;
    let control = control_dir(&base.path().join(".pdd/controls"), GATE, CONTROL);
    let (result, output, why) = run(&control, base.path());
    match (result, &wanted.says) {
        (GateResult::Pass, _) => refuse(format!("the tests still pass with your file at {path}, so it breaks nothing"), output),
        (GateResult::Unknown, _) => refuse(format!("with your file at {path}: {why}"), output),
        (GateResult::Fail, Some(_)) => Ok(()),
        (GateResult::Fail, None) => refuse(
            "the tests fail with your file. Now add --says with a short text of this output that shows the reason, such as the \
             name of the test that failed"
                .into(),
            output,
        ),
    }
}

/// The mark of the processes of `pdd init` in this project, so the next `pdd init` stops what an interrupted one left.
fn mark(repo: &Path) -> String {
    format!("pdd-init-{}", &hex(&sha256(repo.as_os_str().as_encoded_bytes()))[..16])
}

/// The rule by which git ignores `path`, as "file:line:pattern".
fn ignored_by(repo: &Path, path: &str) -> Option<String> {
    let out = git(repo).args(["check-ignore", "--verbose", "--", path]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let rule = text.split('\t').next().filter(|r| !r.is_empty())?;
    // With --verbose, git also prints the rule that says "do not ignore".
    (!rule.splitn(3, ':').nth(2).unwrap_or_default().starts_with('!')).then(|| rule.to_string())
}

/// Another gate file of the project that has the name of this gate already.
fn gate_with_this_name(repo: &Path) -> Option<String> {
    let own = format!("{GATE}.toml");
    fs::read_dir(repo.join(".pdd/gates")).ok()?.flatten().find_map(|e| {
        let file = e.file_name().to_string_lossy().into_owned();
        let table: toml::Table = fs::read_to_string(e.path()).ok()?.parse().ok()?;
        let same = file.ends_with(".toml") && file != own && table.get("name")?.as_str() == Some(GATE);
        same.then(|| format!(".pdd/gates/{file}"))
    })
}

/// The lines of `.gitignore` that are missing, and the whole file when there is none.
pub(crate) fn ignore_lines(repo: &Path, proofs: bool, visible: bool) -> Vec<&'static str> {
    let now = fs::read_to_string(repo.join(".gitignore")).unwrap_or_default();
    let has = |l: &str| now.lines().any(|have| have.trim_end() == l);
    let mut lines: Vec<_> = IGNORED.into_iter().filter(|l| !has(l)).collect();
    if proofs && !["target", "target/", "/target", "/target/"].into_iter().any(has) {
        lines.push("target/");
    }
    // What makes the pictures leaves this, when somebody runs it on their own computer.
    if visible && !["node_modules", "node_modules/", PAGE_TOOLS].into_iter().any(has) {
        lines.push(PAGE_TOOLS);
    }
    lines
}

/// Whether the project has a format of its own in place of the file at `path`: GitHub and GitLab read their file in any
/// spelling, and GitHub also in other places.
pub(crate) fn has_own_format(repo: &Path, path: &str) -> bool {
    let (dirs, starts): (&[&str], _) = match path {
        ".github/pull_request_template.md" => (&["", ".github", "docs"], "pull_request_template"),
        ".gitlab/merge_request_templates/Default.md" => (&[".gitlab/merge_request_templates"], "default.md"),
        _ => return false,
    };
    dirs.iter()
        .filter_map(|d| fs::read_dir(repo.join(d)).ok())
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with(starts))
}

/// Whether the CI file of the project includes the one of pdd already.
fn includes_pdd(repo: &Path) -> bool {
    let text = fs::read_to_string(repo.join(GITLAB_CI)).unwrap_or_default();
    text.lines().any(|l| !l.trim_start().starts_with('#') && l.contains(".gitlab/pdd.yml"))
}

/// Whether the directory core/ is free, or holds the crate that pdd put there.
pub(crate) fn core_is_ours(repo: &Path) -> bool {
    let has = |text: String| text.lines().any(|l| l.trim() == "name = \"pdd_core\"");
    fs::symlink_metadata(repo.join("core")).is_err() || fs::read_to_string(repo.join("core/Cargo.toml")).is_ok_and(has)
}

/// Whether the file is a part of the checks. The gates call the tools, and their controls show that they work. So a mix of old and
/// new ones is something that nobody tried.
pub(crate) fn is_tool(path: &str) -> bool {
    [".pdd/tools/", ".pdd/controls/", ".pdd/schemas/"].iter().any(|d| path.starts_with(d))
}

/// Prepare the project at `repo`. `timeout` is for one run of its tests.
pub fn init(repo: &Path, wanted: &Wanted, timeout: Duration) -> Result<Prepared, Refused> {
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let top = git_line(repo, &["rev-parse", "--show-toplevel"])?;
    if fs::canonicalize(&top).ok().as_deref() != Some(repo) {
        return Err(format!("run this in the top directory of the repository: {top}").into());
    }
    git_line(repo, &["rev-parse", "--verify", "HEAD^{commit}"])
        .map_err(|_| "the repository has no commit yet: commit your project first".to_string())?;
    let wanted = &Wanted {
        test: wanted.test.trim().into(),
        broken_path: wanted.broken_path.trim_start_matches("./").into(),
        ..wanted.clone()
    };
    if !valid_path(&wanted.broken_path) {
        return Err(format!(
            "--as '{}' must be the path of a file in the project, and not in .git or .pdd",
            wanted.broken_path
        )
        .into());
    }
    if let Some(file) = gate_with_this_name(repo) {
        return Err(format!("{file} has the name \"{GATE}\", which this gate needs: rename that gate").into());
    }
    if wanted.test.is_empty() {
        return Err("--test must be the command that runs your tests".to_string().into());
    }
    if wanted.says.as_ref().is_some_and(|s| s.trim().is_empty() || s.contains(['\n', '\r'])) {
        return Err("--says must be one line of text".to_string().into());
    }
    if let Some(path) = wanted.parts.visible.iter().find(|p| !valid_visible(p)) {
        return Err(format!(
            "--visible '{path}' must be a directory of the project with a / at its end, or a file, and no pattern"
        )
        .into());
    }
    let zone = time_zone(wanted.time_zone.as_deref())?;
    let ci = wanted.parts.ci.unwrap_or_else(|| ci_of(repo));

    let before = record_of(repo)?;
    if let Some(old) = before.as_ref().filter(|r| r.version != env!("CARGO_PKG_VERSION")) {
        return Err(
            format!("this project has the files of pdd {}: type pdd update first, and commit", old.version).into()
        );
    }

    // Without --says, any text will do, because the trial then ends with the question for it.
    let gate = gate_files(wanted, wanted.says.as_deref().unwrap_or(""));
    let others: Vec<NewFile> =
        template::files(&wanted.parts, ci).into_iter().map(|(path, content)| NewFile { path, content }).collect();
    if let Some((file, rule)) = gate.iter().chain(&others).find_map(|f| Some((&f.path, ignored_by(repo, &f.path)?))) {
        return Err(format!(
            "the files of pdd must be in a commit, but git ignores {file} because of this rule: {rule}"
        )
        .into());
    }
    // `pdd update` reads these hashes. It decides itself about the other files, such as pdd.toml.
    let recorded: Vec<&NewFile> = gate.iter().filter(|f| f.path == SCRIPT).chain(&others).collect();
    let recorded: Vec<(String, String)> =
        recorded.iter().map(|f| f.path.clone()).zip(hashes(repo, &recorded)?).collect();
    stop_marked(&mark(repo))?;
    try_gate(repo, &gate, &others, wanted, timeout)?;

    let (mut written, mut already_there, mut not_written) = (Vec::new(), Vec::new(), Vec::new());
    let has_gate = !gate.iter().any(|f| existing(repo, f) == Some(false));
    let mut files = vec![(true, new_file("pdd.toml", project_file(&wanted.test, &zone, &wanted.parts)))];
    let lines = ignore_lines(repo, wanted.parts.proofs, !wanted.parts.visible.is_empty());
    if !lines.is_empty() {
        files.push((
            true,
            new_file(".gitignore", format!("# Files of pdd that nobody commits\n{}\n", lines.join("\n"))),
        ));
    }
    files.extend(gate.into_iter().map(|f| (has_gate, f)));
    for (may_write, file) in files {
        match existing(repo, &file) {
            Some(true) => already_there.push(file.path),
            None if may_write => {
                write_new(repo, &file).map_err(|e| format!("{e}. These files were written before: {written:?}"))?;
                written.push(file.path);
            }
            _ => not_written
                .push(NotWritten { file: file.path, content: String::from_utf8_lossy(&file.content).into_owned() }),
        }
    }

    let mut held_back = Vec::new();
    let tools_fit = !others.iter().any(|f| is_tool(&f.path) && existing(repo, f) == Some(false));
    let core_fits = core_is_ours(repo);
    // Before the first file is written, because pdd writes a format too.
    let own_formats: Vec<String> = others.iter().map(|f| f.path.clone()).filter(|p| has_own_format(repo, p)).collect();
    for file in others {
        let fits = if file.path.starts_with("core/") {
            core_fits
        } else {
            tools_fit || !file.path.starts_with(".pdd/") || is_a_beginning(&file.path)
        };
        let there = match existing(repo, &file) {
            None if own_formats.contains(&file.path) => Some(false),
            Some(false) if file.path == GITLAB_CI && includes_pdd(repo) => Some(true),
            there => there,
        };
        match there {
            Some(true) => already_there.push(file.path),
            Some(false) if is_a_beginning(&file.path) && fits => already_there.push(file.path),
            None if fits => {
                write_new(repo, &file).map_err(|e| format!("{e}. These files were written before: {written:?}"))?;
                written.push(file.path);
            }
            Some(false) if fits || is_tool(&file.path) => not_written
                .push(NotWritten { file: file.path, content: String::from_utf8_lossy(&file.content).into_owned() }),
            _ => held_back.push(file.path),
        }
    }

    let mut record = before.unwrap_or(Record {
        version: env!("CARGO_PKG_VERSION").into(),
        parts: Has::default(),
        files: BTreeMap::new(),
    });
    let old = record.clone();
    record
        .files
        .extend(recorded.into_iter().filter(|(path, _)| written.contains(path) || already_there.contains(path)));
    record.parts = Has {
        ci: if ci == Ci::None { old.parts.ci } else { ci },
        proofs: old.parts.proofs || wanted.parts.proofs,
        visible: old.parts.visible || !wanted.parts.visible.is_empty(),
    };
    let mut warnings = Vec::new();
    if !has_place(repo, RECORD) {
        warnings.push(format!("{RECORD} is behind a link or a file, so pdd update will not work"));
    } else if record != old && !record.files.is_empty() {
        written.extend((!repo.join(RECORD).exists()).then(|| RECORD.to_string()));
        write_record(repo, &record)?;
    }
    if ci == Ci::None && wanted.parts.ci.is_none() {
        warnings.push("the address of this repository names no system that pdd has CI files for. Let your CI run: pdd ci --base REV".into());
    }
    if wanted.parts.proofs {
        if !core_fits {
            warnings.push(
                "the directory core/ holds something else, and pdd needs that place for its verified crate".into(),
            );
        }
        if !fs::read_to_string(repo.join("Cargo.toml")).unwrap_or_default().contains("\"core\"") {
            warnings.push("your Cargo.toml is unchanged: add \"core\" to the members of its [workspace]".into());
        }
    }
    let plan = git_bytes(repo, &["ls-files", "-z", "--", "plan"])?;
    if String::from_utf8_lossy(&plan).split('\0').any(|p| {
        !p.is_empty() && !["plan/operations/", "plan/units/", "plan/steps.toml"].iter().any(|own| p.starts_with(own))
    }) {
        warnings.push("your project has files in plan/, where the driver also writes its own".into());
    }
    // `plan/*` is a rule of pdd, and the line after it takes the operation files out again.
    if let Some(rule) = ignored_by(repo, "plan/operations/x.toml").filter(|r| !r.ends_with(":plan/*")) {
        let why = "git ignores plan/operations/, where your tasks go, because of this rule";
        warnings.push(format!("{why}: {rule}. Remove it: the line 'plan/*' does the same and lets the tasks through"));
    }
    let check = load(repo).and_then(|c| check(&c));
    Ok(Prepared { written, already_there, not_written, has_gate, held_back, time_zone: zone, warnings, check })
}

impl Prepared {
    /// The report as JSON, and whether the project is ready.
    pub fn report(&self) -> (serde_json::Value, bool) {
        let ready = self.has_gate && self.held_back.is_empty() && self.check.is_ok();
        let next = if self.check.is_err() {
            "the configuration has the problems listed in check: solve them, and type: pdd check"
        } else if !ready {
            "nothing that exists was changed: compare the files in not_written with yours"
        } else if self.not_written.is_empty() {
            "read these files and commit them; then write plan/operations/<id>.toml, commit it, and type: pdd run"
        } else {
            "add the content in not_written to your files, and commit everything; then write plan/operations/<id>.toml, commit \
             it, and type: pdd run"
        };
        let check = match &self.check {
            Ok(kinds) => json!({ "start": "ok", "kinds": kinds }),
            Err(problems) => json!({ "start": "stop", "problems": problems }),
        };
        let json = json!({
            "init": if ready { "done" } else { "not complete" },
            "written": self.written, "already_there": self.already_there, "not_written": self.not_written,
            "held_back": self.held_back,
            "time_zone": self.time_zone, "warnings": self.warnings, "check": check, "next": next,
        });
        (json, ready)
    }
}
