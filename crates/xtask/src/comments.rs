//! Comments Say Why (`bible/Rules.md`): a comment holds eight lines at most, counting every line of a run of `//`,
//! `///` and `//!` lines, blank ones among them.

use crate::files::RustFile;

const MOST: usize = 8;

/// Every comment over eight lines, by the line it starts on, in path order.
pub fn problems(files: &[RustFile]) -> Vec<String> {
    let mut problems = Vec::new();
    for file in files {
        let mut run = 0;
        for (number, line) in file.text.lines().chain([""]).enumerate() {
            if line.trim_start().starts_with("//") {
                run += 1;
                continue;
            }
            if run > MOST {
                problems.push(format!("{}:{}: a comment of {run} lines, {MOST} at most", file.path, number + 1 - run));
            }
            run = 0;
        }
    }
    problems
}
