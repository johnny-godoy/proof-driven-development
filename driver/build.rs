//! Put the files of template/ into the program, so `pdd init` can write them into any repository (proposal 0022).
//!
//! A link in template/ stands for the file that this repository uses itself, and the program holds the content of that file.

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

/// What tools leave there and nobody commits.
const LEFT: [&str; 3] = ["__pycache__", "node_modules", "target"];

fn collect(dir: &Path, name: &str, files: &mut Vec<(String, String)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let entry = entry.unwrap();
        let own = entry.file_name().into_string().expect("a name in template/ is text");
        // Files of Copier, which goes away with part 2 of proposal 0022.
        if LEFT.contains(&own.as_str()) || own.ends_with(".jinja") {
            continue;
        }
        let path = fs::canonicalize(entry.path()).unwrap_or_else(|e| panic!("{}: {e}", entry.path().display()));
        let name = format!("{name}{own}");
        if path.is_dir() {
            collect(&path, &format!("{name}/"), files);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
            files.push((name, path.into_os_string().into_string().unwrap()));
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut files = Vec::new();
    collect(&Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../template"), "", &mut files);
    files.sort();
    let mut code = "pub static FILES: &[(&str, &[u8])] = &[\n".to_string();
    for (name, path) in files {
        writeln!(code, "    ({name:?}, include_bytes!({path:?})),").unwrap();
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("template.rs"), code + "];\n").unwrap();
}
