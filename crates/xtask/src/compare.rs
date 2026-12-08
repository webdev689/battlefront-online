//! The comparisons with the reference (`tools/compare`): libm built as WebAssembly for the reference's side, then
//! the compare tool run on it. Node and the reference must be there; `check` goes on without them where they are not.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo;

/// The seed `check` runs with, so a check gives the same cases on every machine.
pub const CHECK_SEED: &str = "1";

/// Why the comparisons cannot run here, if they cannot.
pub fn missing(root: &Path) -> Option<&'static str> {
    if !root.join("reference/public/js/game/pathcore.js").is_file() {
        return Some("reference/ is not checked out");
    }
    let node = Command::new("node").arg("--version").output();
    if !node.is_ok_and(|output| output.status.success()) {
        return Some("node is not installed");
    }
    None
}

/// Runs every comparison, `quick` with a few cases each; whether all ran and none differed.
pub fn run(root: &Path, quick: bool, seed: &str) -> bool {
    let target = target_folder(root);
    let built = Command::new(cargo())
        .args(["build", "--locked", "--quiet", "--target", "wasm32-unknown-unknown", "--package", "libm-wasm"])
        .current_dir(root)
        .status();
    if !built.is_ok_and(|status| status.success()) {
        println!("libm could not be built as WebAssembly");
        return false;
    }
    let libm = target.join("wasm32-unknown-unknown/debug/libm_wasm.wasm");
    let work = target.join("compare");
    if let Err(error) = std::fs::create_dir_all(&work) {
        println!("{}: {error}", work.display());
        return false;
    }
    let scale = if quick { "quick" } else { "full" };
    let status = Command::new(cargo())
        .args(["run", "--locked", "--quiet", "--package", "compare", "--", scale, seed])
        .arg(&libm)
        .arg(&work)
        .current_dir(root)
        .status();
    status.is_ok_and(|status| status.success())
}

fn target_folder(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |folder| root.join(folder))
}
