//! Runs the `--script` files one after another, then writes `report.txt` and quits (Java: `ScriptRunner`).
//!
//! Each script goes through the `run` command, its output echoed to the console. Then `report.txt` is written to the
//! output folder and, unless `--keep-open`, the game quits with exit code 0 if everything passed and 1 if anything
//! failed.

use crate::reply::Status;
use crate::test_harness::HarnessHandle;
use std::io::Write;
use std::path::PathBuf;

/// Starts the runner on its own thread.
pub fn start(handle: HarnessHandle, scripts: Vec<PathBuf>, out_dir: PathBuf, fail_fast: bool, keep_open: bool) {
    let spawned = std::thread::Builder::new()
        .name("Harness script runner".into())
        .spawn(move || run(&handle, &scripts, &out_dir, fail_fast, keep_open));
    if let Err(e) = spawned {
        println!("[harness] could not start the script runner: {e}");
    }
}

fn run(handle: &HarnessHandle, scripts: &[PathBuf], out_dir: &std::path::Path, fail_fast: bool, keep_open: bool) {
    let mut report = vec![format!("Harness run {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))];
    let mut all_passed = true;
    for script in scripts {
        let path = crate::meta_commands::absolute(script).display().to_string();
        println!("[harness] running {path}");
        let quoted = path.replace('\\', "\\\\").replace('"', "\\\"");
        let reply = handle.submit(&format!("run \"{quoted}\""), Some(Box::new(|line: &str| println!("  {line}"))));
        let result = match reply.status {
            Status::Ok => "PASS",
            Status::Fail => "FAIL",
            Status::Error => "ERROR",
        };
        let detail = if reply.is_ok() { String::new() } else { format!(": {}", reply.message()) };
        println!("[harness] {result} {path}{detail}");
        report.push(format!("{result} {path}{detail}"));
        for line in &reply.lines {
            if line.starts_with("FAILED")
                || line.starts_with("ERROR")
                || line.starts_with("  FAILED")
                || line.starts_with("  ERROR")
            {
                report.push(format!("    {}", line.trim()));
            }
        }
        all_passed &= reply.is_ok();
        if !reply.is_ok() && fail_fast {
            break;
        }
    }
    let verdict = if all_passed { "ALL PASSED" } else { "SOME FAILED" };
    report.push(verdict.into());
    let file = out_dir.join("report.txt");
    let written = std::fs::create_dir_all(out_dir).and_then(|_| {
        let mut w = std::fs::File::create(&file)?;
        for line in &report {
            writeln!(w, "{line}")?;
        }
        Ok(())
    });
    if let Err(e) = written {
        println!("[harness] could not write {}: {e}", file.display());
    }
    println!("[harness] {verdict}; report: {}", file.display());
    if !keep_open {
        handle.submit(&format!("quit {}", if all_passed { 0 } else { 1 }), None);
    }
}
