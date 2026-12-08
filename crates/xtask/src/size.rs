//! Small Files (`bible/Rules.md`): a source file holds 600 lines at most and a test file 800, so that no file grows
//! until it has to be split by force.

use crate::files::RustFile;

const SOURCE_MOST: usize = 600;
const TEST_MOST: usize = 800;

/// Every Rust file over its limit, in path order.
pub fn problems(files: &[RustFile]) -> Vec<String> {
    let mut problems = Vec::new();
    for file in files {
        let most = if file.test { TEST_MOST } else { SOURCE_MOST };
        let lines = file.text.lines().count();
        if lines > most {
            problems.push(format!("{}: {lines} lines, {most} at most", file.path));
        }
    }
    problems
}
