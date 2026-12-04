//! Bones found by their part of a body when no bone has the name asked for (`rigKey` and `rigIndex` in the
//! reference's `model.js`): `L_Hand`, `Bip01 L Hand` and `LeftHand` are each the left hand.

use indexmap::IndexMap;

/// The parts of a body, by the words models name them with.
const PARTS: &[(&str, &str)] = &[
    ("CLAV", "CLAV"),
    ("CLAVICLE", "CLAV"),
    ("SHOULDER", "CLAV"),
    ("BICEP", "BICEP"),
    ("UPPERARM", "BICEP"),
    ("ARM", "BICEP"),
    ("FARM", "FARM"),
    ("FOREARM", "FARM"),
    ("HAND", "HAND"),
    ("THIGH", "THIGH"),
    ("UPLEG", "THIGH"),
    ("CALF", "CALF"),
    ("LEG", "CALF"),
    ("SHIN", "CALF"),
    ("FOOT", "FOOT"),
    ("PELVIS", "PELVIS"),
    ("HIPS", "PELVIS"),
    ("NECK", "NECK"),
    ("HEAD", "HEAD"),
    ("CHEST", "CHEST"),
    ("TORSO", "TORSO"),
];

/// What `.` in the reference's patterns does not match.
fn ends_line(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_separator(character: char) -> bool {
    matches!(character, ' ' | '_' | '.')
}

/// Text `.+` matches: one character or more, none ending a line.
fn whole_line(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(ends_line)
}

/// The part of a body a bone's name says, with its side: `HAND_L`, `SPINE2`, `HEAD`.
pub fn rig_key(name: &str) -> Option<String> {
    let upper = name.to_uppercase();
    let mut part = upper.strip_prefix("MIXAMORIG:").unwrap_or(&upper);
    if let Some(rest) = part.strip_prefix("BIP01").or_else(|| part.strip_prefix("BIP1")) {
        match rest.chars().next() {
            None => part = rest,
            Some(' ' | '_') => part = &rest[1..],
            Some(_) => {}
        }
    }
    let part = part.strip_prefix("B_").unwrap_or(part);
    let (side, part) = split_side(part);
    let part: String = part.chars().filter(|&character| !is_separator(character)).collect();
    if side.is_none()
        && let Some(digits) = part.strip_prefix("SPINE")
        && digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Some(format!("SPINE{}", if digits.is_empty() { "0" } else { digits }));
    }
    let role = PARTS.iter().find(|(word, _)| *word == part)?.1;
    Some(match side {
        Some(side) => format!("{role}_{side}"),
        None => role.to_string(),
    })
}

/// A side named first in full (`LEFTHAND`), first by its letter (`L_HAND`) or last (`HAND_L`), and the rest.
fn split_side(part: &str) -> (Option<char>, &str) {
    for (word, side) in [("LEFT", 'L'), ("RIGHT", 'R')] {
        if let Some(rest) = part.strip_prefix(word)
            && whole_line(rest)
        {
            return (Some(side), rest);
        }
    }
    let mut characters = part.chars();
    if let (Some(side @ ('L' | 'R')), Some(separator)) = (characters.next(), characters.next())
        && is_separator(separator)
        && whole_line(&part[2..])
    {
        return (Some(side), &part[2..]);
    }
    let mut backwards = part.chars().rev();
    if let (Some(side @ ('L' | 'R')), Some(separator)) = (backwards.next(), backwards.next())
        && is_separator(separator)
        && whole_line(&part[..part.len() - 2])
    {
        return (Some(side), &part[..part.len() - 2]);
    }
    (None, part)
}

/// Each part of a body to the bone that is it: the first bone named for it, and for the spine, chest and torso the
/// spine's bones, those above the head when any are, in order.
pub fn rig_index(names: &[&str], parents: &[Option<usize>]) -> IndexMap<String, usize> {
    let mut index = IndexMap::new();
    let mut spines = Vec::new();
    for (bone, name) in names.iter().enumerate() {
        let Some(key) = rig_key(name) else { continue };
        match key.strip_prefix("SPINE") {
            Some(number) => spines.push((number.parse::<f64>().unwrap_or(f64::NAN), bone)),
            None => {
                index.entry(key).or_insert(bone);
            }
        }
    }
    if let Some(&head) = index.get("HEAD") {
        let mut above = Vec::new();
        let mut at = parents[head];
        while let Some(bone) = at.filter(|bone| !above.contains(bone)) {
            above.push(bone);
            at = parents[bone];
        }
        if spines.iter().any(|(_, bone)| above.contains(bone)) {
            spines.retain(|(_, bone)| above.contains(bone));
        }
    }
    js::sort_by(&mut spines, |a, b| a.0 - b.0);
    if let (Some(first), Some(last)) = (spines.first(), spines.last()) {
        index.entry("SPINE".to_string()).or_insert(first.1);
        if spines.len() > 1 {
            index.entry("CHEST".to_string()).or_insert(last.1);
            index.entry("TORSO".to_string()).or_insert(spines[1].1);
        }
    }
    index
}
