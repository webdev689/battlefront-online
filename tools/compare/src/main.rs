//! The comparisons with the reference: in each, the reference's own code answers random cases (`reference/`, run in
//! Node with libm's maths in place of the platform's), the port answers the same, and every answer is compared,
//! numbers to the bit. Run by `cargo xtask compare`, and a few cases of each by `cargo xtask check`.
#![allow(clippy::print_stdout, reason = "a command-line tool reports to the terminal")]

mod ai;
mod cases;
mod comparisons;
mod galaxy;
mod javascript;
mod land;
mod paths;
mod scripts;
mod space;
mod tactical;
mod xml;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use cases::Tally;
use comparisons::{COMPARISONS, Comparison};

const USAGE: &str = "usage:
  compare <quick|full> <seed> <libm.wasm> <work folder>   the reference's side run, then the port's on its cases
  compare cases <comparison> <cases.json>                  the port's side alone, on cases written before";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let passed = match arguments.as_slice() {
        [scale, seed, libm, work] if scale == "quick" || scale == "full" => {
            let quick = scale == "quick";
            let root = repo_root();
            let mut failed = Vec::new();
            for comparison in COMPARISONS {
                let count = if quick { comparison.quick } else { comparison.full };
                if !run(comparison, &root, &Given { seed, count, libm, work }) {
                    failed.push(comparison.name);
                }
            }
            if !failed.is_empty() {
                println!("comparisons that differ or did not run: {}", failed.join(", "));
            }
            failed.is_empty()
        }
        [cases, name, file] if cases == "cases" => {
            match COMPARISONS.iter().find(|comparison| comparison.name == name) {
                Some(comparison) => compare_cases(comparison, file),
                None => {
                    println!("no comparison named {name}");
                    false
                }
            }
        }
        _ => {
            println!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

struct Given<'a> {
    seed: &'a str,
    count: u32,
    libm: &'a str,
    work: &'a str,
}

/// The reference's side run in Node, its cases written to the work folder, then the port's side on them.
fn run(comparison: &Comparison, root: &Path, given: &Given) -> bool {
    let out = Path::new(given.work).join(format!("{}.json", comparison.name));
    let count = given.count.to_string();
    let mut node = Command::new("node");
    node.arg(root.join("tools/compare/reference").join(comparison.script))
        .args(["--libm", given.libm, "--work", given.work, "--seed", given.seed, "--count", &count])
        .arg("--reference")
        .arg(root.join("reference"))
        .arg("--out")
        .arg(&out);
    println!("== {}: {count} cases, seed {}", comparison.name, given.seed);
    let output = match node.output() {
        Ok(output) => output,
        Err(error) => {
            println!("node did not start: {error}");
            return false;
        }
    };
    if !output.status.success() {
        println!("the reference's side failed:\n{}", String::from_utf8_lossy(&output.stderr).trim_end());
        return false;
    }
    println!("reference: {}", String::from_utf8_lossy(&output.stdout).trim_end());
    compare_cases(comparison, &out.to_string_lossy())
}

fn compare_cases(comparison: &Comparison, file: &str) -> bool {
    let cases = match cases::read(file) {
        Ok(cases) => cases,
        Err(error) => {
            println!("{file}: {error}");
            return false;
        }
    };
    let mut tally = Tally::default();
    (comparison.compare)(&cases, &mut tally);
    tally.report(comparison.name)
}

fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.ancestors().nth(2).map_or_else(|| manifest.to_path_buf(), Path::to_path_buf)
}
