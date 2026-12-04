//! Small Files (`bible/Rules.md`): a source file holds 600 lines at most and a test file 800, so that no file grows
//! until it has to be split by force.

use std::path::Path;

const SOURCE_MOST: usize = 600;
const TEST_MOST: usize = 800;
/// Folders the check does not walk: builds, git's own, and the reference, which is kept as its authors wrote it.
const SKIPPED: &[&str] = &["target", ".git", "reference", "node_modules"];

/// Every Rust file over its limit, in path order.
pub fn problems(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    walk(root, root, &mut problems);
    problems
}

fn walk(root: &Path, folder: &Path, problems: &mut Vec<String>) {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            problems.push(format!("{}: {error}", shown(root, folder)));
            return;
        }
    };
    let mut paths: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if path.is_dir() {
            if !SKIPPED.contains(&name) {
                walk(root, &path, problems);
            }
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let most = if is_test(&path) { TEST_MOST } else { SOURCE_MOST };
        match std::fs::read_to_string(&path) {
            Ok(text) if text.lines().count() > most => {
                problems.push(format!("{}: {} lines, {most} at most", shown(root, &path), text.lines().count()));
            }
            Ok(_) => {}
            Err(error) => problems.push(format!("{}: {error}", shown(root, &path))),
        }
    }
}

/// A test file: one under a `tests` folder, or a module named `tests` or ending in `_tests`.
fn is_test(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == "tests")
        || path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem == "tests" || stem.ends_with("_tests"))
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).display().to_string()
}
