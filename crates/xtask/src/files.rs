//! The Rust files the repo checks read: every one but those of builds, git's own and the reference, which is kept as
//! its authors wrote it.

use std::path::Path;

const SKIPPED: &[&str] = &["target", ".git", "reference", "node_modules"];

/// A Rust file: its path from the repository's root, whether it holds tests, and its text.
pub struct RustFile {
    pub path: String,
    pub test: bool,
    pub text: String,
}

/// Every Rust file in path order; a folder or file that cannot be read is a problem.
pub fn rust_files(root: &Path, problems: &mut Vec<String>) -> Vec<RustFile> {
    let mut files = Vec::new();
    walk(root, root, &mut files, problems);
    files
}

fn walk(root: &Path, folder: &Path, files: &mut Vec<RustFile>, problems: &mut Vec<String>) {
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
                walk(root, &path, files, problems);
            }
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => files.push(RustFile { path: shown(root, &path), test: is_test(&path), text }),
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
