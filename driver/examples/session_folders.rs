//! Print, as JSON, what each position of a unit finds in its folder, and what happens when it changes a file:
//!
//!     cargo run -p pdd-driver --example session_folders -- REPOSITORY UNIT_FILE FILE...
//!
//! It also builds the crate in each folder, with the Verus that VERUS names.
//!
//! It asks nothing of the rules directly: it makes each folder, changes one file after the other as a session could,
//! and lets the driver take the change. The commits that this makes are on no branch.

use pdd_driver::config::read_unit;
use pdd_driver::unit_branch::{session_folder, take_changes, NotTaken, Position};
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (repo, unit_file) = (Path::new(&args[0]), Path::new(&args[1]));
    let unit = read_unit(unit_file, &fs::read_to_string(unit_file).unwrap()).unwrap();
    let head = Command::new("git").arg("-C").arg(repo).args(["rev-parse", "HEAD"]).output().unwrap();
    let head = String::from_utf8(head.stdout).unwrap().trim().to_string();
    let verus = std::env::var("VERUS").expect("VERUS names the verifier");
    let build = &|position| {
        let folder = session_folder(repo, &unit, position, &head).unwrap();
        let mut verus = Command::new(&verus);
        let out =
            verus.current_dir(folder.path()).args(["--crate-type=lib", "--no-verify", "core/src/lib.rs"]).output();
        let out = out.unwrap();
        assert!(out.status.success(), "{position:?} cannot build: {}", String::from_utf8_lossy(&out.stderr));
    };
    std::thread::scope(|s| Position::ALL.map(|p| s.spawn(move || build(p))).map(|t| t.join().unwrap()));
    let mut positions = serde_json::Map::new();
    for position in Position::ALL {
        let folder = session_folder(repo, &unit, position, &head).unwrap();
        let mut files = serde_json::Map::new();
        for file in &args[2..] {
            let path = folder.path().join(file);
            let Ok(old) = fs::read(&path) else {
                files.insert(file.clone(), "hidden".into());
                continue;
            };
            fs::write(&path, [&old[..], b"\n// changed\n"].concat()).unwrap();
            let end = match take_changes(repo, &unit, position, &head, &head, folder.path(), "trial") {
                Ok(commit) if commit != head => "changes",
                Err(NotTaken::Forbidden(_)) => "reads",
                other => panic!("{position:?}, {file}: {other:?}"),
            };
            fs::write(&path, old).unwrap();
            files.insert(file.clone(), end.into());
        }
        positions.insert(position.name().into(), files.into());
    }
    println!("{}", serde_json::to_string_pretty(&positions).unwrap());
}
