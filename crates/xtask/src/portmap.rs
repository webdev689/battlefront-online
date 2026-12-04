//! The Port Map (`bible/Port Map/`) names each code file of the reference once, with where its port goes, so that no
//! file is left out of the port and none is mapped twice. It runs where `reference/` is checked out, as CI checks it
//! out; elsewhere it says it was skipped.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// The code files the map names: the reference's own, by extension, outside its vendored libraries.
const CODE: &[&str] = &["js", "mjs", "ts", "rs", "html", "css", "py", "ps1", "nsh", "kt", "kts"];
/// Each vendored library is one row, named by its folder under this one, with a trailing slash.
const VENDOR: &str = "public/vendor/";
const AUTHORITIES: &[&str] = &["rules", "data", "client", "split", "host", "desktop", "tool", "replaced", "vendor"];
const STATUSES: &[&str] = &["to port", "porting", "ported", "not ported"];
/// A row's cells: the reference file, what it does, its authority, where it goes, its status.
const CELLS: usize = 5;

/// Every problem with the map, or `None` when the reference is not checked out.
pub fn problems(root: &Path) -> Option<Vec<String>> {
    let reference = root.join("reference");
    if !reference.join(".git").exists() {
        return None;
    }
    let mut problems = Vec::new();
    let tracked = match tracked_files(&reference) {
        Ok(tracked) => tracked,
        Err(error) => return Some(vec![format!("reference: {error}")]),
    };
    let mut mapped = BTreeSet::new();
    for (place, row) in rows(root, &mut problems) {
        if row.len() != CELLS {
            problems.push(format!("{place}: a row has {CELLS} cells, this one {}", row.len()));
            continue;
        }
        let path = row[0].trim_matches('`').to_owned();
        if !AUTHORITIES.contains(&row[2].as_str()) {
            problems.push(format!("{place}: {path}: authority '{}' is not one of {}", row[2], AUTHORITIES.join(", ")));
        }
        if !STATUSES.contains(&row[4].as_str()) {
            problems.push(format!("{place}: {path}: status '{}' is not one of {}", row[4], STATUSES.join(", ")));
        }
        let vendored =
            path.starts_with(VENDOR) && path.ends_with('/') && tracked.iter().any(|file| file.starts_with(&path));
        if !vendored && !tracked.contains(&path) {
            problems.push(format!("{place}: {path} is not a file of the reference"));
        }
        if !mapped.insert(path.clone()) {
            problems.push(format!("{place}: {path} is mapped twice"));
        }
    }
    for file in tracked.iter().filter(|file| is_code(file)) {
        if !mapped.contains(file) {
            problems.push(format!("{file} is in the reference but not in the Port Map"));
        }
    }
    Some(problems)
}

fn tracked_files(reference: &Path) -> Result<BTreeSet<String>, String> {
    let output =
        Command::new("git").args(["ls-files"]).current_dir(reference).output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).lines().map(str::to_owned).collect())
}

fn is_code(file: &str) -> bool {
    !file.starts_with(VENDOR) && file.rsplit_once('.').is_some_and(|(_, extension)| CODE.contains(&extension))
}

/// Each table row naming a file (its first cell in backticks), with where it stands: the note and its line.
fn rows(root: &Path, problems: &mut Vec<String>) -> Vec<(String, Vec<String>)> {
    let folder = root.join("bible").join("Port Map");
    let mut notes: Vec<_> = match std::fs::read_dir(&folder) {
        Ok(entries) => entries.filter_map(Result::ok).map(|entry| entry.path()).collect(),
        Err(error) => {
            problems.push(format!("bible/Port Map: {error}"));
            return Vec::new();
        }
    };
    notes.retain(|note| note.extension().is_some_and(|extension| extension == "md"));
    notes.sort();
    let mut rows = Vec::new();
    for note in notes {
        let name = note.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let Ok(text) = std::fs::read_to_string(&note) else {
            problems.push(format!("bible/Port Map/{name}: could not be read"));
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if let Some(inner) = line.strip_prefix("| `").and_then(|rest| rest.strip_suffix(" |")) {
                let cells = format!("`{inner}").split(" | ").map(|cell| cell.trim().to_owned()).collect();
                rows.push((format!("bible/Port Map/{name}:{}", number + 1), cells));
            }
        }
    }
    rows
}
