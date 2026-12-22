//! `pdd check [REPO]`: read and check the configuration, and print the plan and the retry budget of every kind as
//! JSON. Exit code 0 when the driver may start, 1 when it must stop, 2 on a usage error.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, repo) = match args.as_slice() {
        [c] => (c.as_str(), PathBuf::from(".")),
        [c, r] => (c.as_str(), PathBuf::from(r)),
        _ => ("", PathBuf::new()),
    };
    if command != "check" {
        eprintln!("usage: pdd check [REPO]");
        return ExitCode::from(2);
    }
    let result = pdd_driver::config::load(&repo).and_then(|c| pdd_driver::start::check(&c));
    match result {
        Ok(plans) => {
            println!("{}", serde_json::json!({ "start": "ok", "kinds": plans }));
            ExitCode::SUCCESS
        }
        Err(problems) => {
            println!("{}", serde_json::json!({ "start": "stop", "problems": problems }));
            ExitCode::from(1)
        }
    }
}
