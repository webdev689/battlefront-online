//! Where a model's and an animation's files lie, and reading them (`loadALO` and `loadALA` in the reference).

use crate::ala::{Animation, parse_ala};
use crate::alo::{Keep, Model, parse_alo};

const FOLDER: &str = "Data/Art/Models/";

/// A model's file as named, then, when that is not it, the `.ALO` of its name's stem: the part of its file name
/// before the first dot, in capitals.
pub fn model_paths(name: &str) -> Vec<String> {
    // The reference cuts the folders with `^.*[\\/]`, whose `.` stops at a line break: only folders before the first
    // break are cut.
    let line = name.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(name.len());
    let file = name[..line].rfind(['/', '\\']).map_or(name, |slash| &name[slash + 1..]);
    let stem = file.split('.').next().unwrap_or(file).to_uppercase();
    let alo = format!("{stem}.ALO");
    let mut paths = vec![format!("{FOLDER}{name}")];
    if name.to_uppercase() != alo {
        paths.push(format!("{FOLDER}{alo}"));
    }
    paths
}

/// A model from the first of its files there is; `None` when there is none or it cannot be read.
pub fn load_model(read: &dyn Fn(&str) -> Option<Vec<u8>>, name: &str, keep: Keep) -> Option<Model> {
    let bytes = model_paths(name).iter().find_map(|path| read(path))?;
    parse_alo(&bytes, keep).ok()
}

/// An animation by its file name, in any case; `None` when there is no such file or it cannot be read.
pub fn load_animation(read: &dyn Fn(&str) -> Option<Vec<u8>>, name: &str) -> Option<Animation> {
    let bytes = read(&format!("{FOLDER}{}", name.to_uppercase()))?;
    parse_ala(&bytes).ok()
}
