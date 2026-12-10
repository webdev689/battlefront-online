//! The repository's own checks, run as `cargo xtask <command>`. `check` is the one command a change passes before it
//! is done, and what CI runs: the repo checks, then format, lints, tests, the WebAssembly build and a quick run of the
//! comparisons with the reference, every step run to its end, and last a line with the verdict and the commit it
//! covered.
#![allow(clippy::print_stdout, reason = "a command-line tool reports to the terminal")]

mod comments;
mod compare;
mod files;
mod portmap;
mod size;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask <command>

commands:
  check            everything CI runs: the repo checks, format, lints, tests, the WebAssembly build and a quick
                   run of the comparisons with the reference; its last line the verdict
  repo             only the repo checks, in about a second
  compare [seed]   the comparisons with the reference in full, their cases made from the seed (1 if none)";

/// Every crate a room or a page runs as WebAssembly, built for it in the check so that none comes to lean on what
/// only a native build has.
const WASM_CRATES: &[&str] = &[
    "js", "meg", "gamefs", "xml", "text", "models", "maps", "lua", "game", "tactical", "space", "paths", "scripts",
    "galaxy",
];

fn main() -> ExitCode {
    let passed = match std::env::args().nth(1).as_deref() {
        Some("check") => check(),
        Some("repo") => repo_checks_pass(&repo_root()),
        Some("compare") => compare_in_full(&repo_root(), std::env::args().nth(2).as_deref().unwrap_or("1")),
        _ => {
            println!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn check() -> bool {
    let root = repo_root();
    println!("== checking {}", root.display());
    // Read before the steps, which take minutes: a commit made meanwhile was never checked.
    let checked = checked_commit(&root);
    let mut failed = Vec::new();
    if !repo_checks_pass(&root) {
        failed.push("repo");
    }
    for (name, args) in steps() {
        println!("== {name}: cargo {}", args.join(" "));
        let status = Command::new(cargo()).args(&args).current_dir(&root).status();
        if !status.is_ok_and(|status| status.success()) {
            failed.push(name);
        }
    }
    match compare::missing(&root) {
        Some(why) => println!("== comparisons: not run, as {why}"),
        None => {
            println!("== comparisons: a quick run");
            if !compare::run(&root, true, compare::CHECK_SEED) {
                failed.push("comparisons");
            }
        }
    }
    if failed.is_empty() {
        println!("passed: {checked}");
        true
    } else {
        println!("FAILED ({}): {checked}", failed.join(", "));
        false
    }
}

fn steps() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut wasm = vec!["build", "--locked", "--target", "wasm32-unknown-unknown"];
    for name in WASM_CRATES {
        wasm.extend(["--package", *name]);
    }
    vec![
        ("format", vec!["fmt", "--all", "--check"]),
        ("lints", vec!["clippy", "--locked", "--workspace", "--all-targets", "--", "--deny", "warnings"]),
        ("tests", vec!["test", "--locked", "--workspace"]),
        ("wasm", wasm),
    ]
}

fn compare_in_full(root: &Path, seed: &str) -> bool {
    if seed.parse::<u32>().is_err() {
        println!("the seed is to be a whole number below 2^32: {seed}");
        return false;
    }
    if let Some(why) = compare::missing(root) {
        println!("the comparisons cannot run, as {why}");
        return false;
    }
    compare::run(root, false, seed)
}

fn repo_checks_pass(root: &Path) -> bool {
    let mut problems = Vec::new();
    let files = files::rust_files(root, &mut problems);
    problems.extend(size::problems(&files));
    problems.extend(comments::problems(&files));
    match portmap::problems(root) {
        Some(found) => problems.extend(found),
        None => println!("repo checks: the Port Map was not checked, as reference/ is not checked out"),
    }
    if problems.is_empty() {
        println!("repo checks: no problems");
        return true;
    }
    println!("repo checks: {} problem(s)", problems.len());
    for problem in &problems {
        println!("  {problem}");
    }
    false
}

/// The cargo that ran this, so every step builds with the pinned toolchain.
fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

/// The tree `cargo xtask` was run in: the manifest folder cargo gives the run, not the one built in, which a build
/// folder shared between worktrees can leave pointing at another tree.
fn repo_root() -> PathBuf {
    let manifest =
        std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    manifest.ancestors().nth(2).map_or_else(|| manifest.clone(), Path::to_path_buf)
}

/// The commit a check ran on, and whether the tree held changes not in it, so a claim of "tested" names what it
/// covered.
fn checked_commit(root: &Path) -> String {
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    match (git(&["rev-parse", "--short=12", "HEAD"]), git(&["status", "--porcelain"])) {
        (Some(head), Some(changes)) if changes.is_empty() => format!("checked {head}, nothing uncommitted"),
        (Some(head), Some(_)) => format!("checked {head} with uncommitted changes"),
        _ => "checked: no commit could be read".to_owned(),
    }
}
