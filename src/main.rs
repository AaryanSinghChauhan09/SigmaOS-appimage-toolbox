//! appimage-toolbox — execution plan CLI.
//!
//! Commands: add <step> | list | validate | run | clear | stats
//! Store: --store PATH | $SIGMAOS_APPIMAGE_TOOLBOX_STORE | $XDG_STATE_HOME/sigmaos/appimage-toolbox.plan
//! `run` executes each step via `sh -c`, fail-fast.

use sigmaos_appimage_toolbox::{Plan, PlanError};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn store_path(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--store") {
        if let Some(p) = args.get(i + 1) {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("SIGMAOS_APPIMAGE_TOOLBOX_STORE") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("sigmaos").join("appimage-toolbox.plan")
}

fn load(args: &[String]) -> Result<Plan, String> {
    let p = store_path(args);
    if p.exists() {
        Plan::load_from(&p).map_err(|e| format!("{}: {}", p.display(), e))
    } else {
        Ok(Plan::new())
    }
}

fn save(plan: &Plan, args: &[String]) -> Result<(), String> {
    let p = store_path(args);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    plan.save_to(&p)
        .map_err(|e| format!("{}: {}", p.display(), e))
}

fn out(s: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{s}");
}

fn positional(args: &[String]) -> Vec<String> {
    let mut pos = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--store" {
            it.next();
            continue;
        }
        if !a.starts_with('-') {
            pos.push(a.clone());
        }
    }
    pos
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pos = positional(&args);
    if pos.is_empty() {
        eprintln!("usage: appimage-toolbox add <step> | list | validate | run | clear | stats [--store PATH]");
        return ExitCode::from(2);
    }
    let cmd = pos[0].as_str();
    match cmd {
        "add" => {
            if pos.len() < 2 {
                eprintln!("usage: appimage-toolbox add <step>");
                return ExitCode::from(2);
            }
            let mut plan = match load(&args) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match plan.add_step(pos[1..].join(" ")) {
                Ok(()) => {
                    if let Err(e) = save(&plan, &args) {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                    out("step added");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "list" => match load(&args) {
            Ok(plan) => {
                for (i, s) in plan.steps().enumerate() {
                    out(&format!("{}: {s}", i + 1));
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "validate" => match load(&args) {
            Ok(plan) => match plan.validate() {
                Ok(()) => {
                    out("plan valid");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "run" => match load(&args) {
            Ok(plan) => match plan.run(|step| {
                let status = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(step)
                    .status()
                    .map_err(|e| e.to_string())?;
                if status.success() {
                    Ok(())
                } else {
                    Err(format!("exit {status}"))
                }
            }) {
                Ok(done) => {
                    out(&format!("completed {} steps", done.len()));
                    ExitCode::SUCCESS
                }
                Err(PlanError::StepFailed(e)) => {
                    eprintln!("step failed: {e}");
                    ExitCode::FAILURE
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "clear" => {
            if let Err(e) = save(&Plan::new(), &args) {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
            out("plan cleared");
            ExitCode::SUCCESS
        }
        "stats" => match load(&args) {
            Ok(plan) => {
                out(&format!(
                    "steps={} store={}",
                    plan.len(),
                    store_path(&args).display()
                ));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    }
}
