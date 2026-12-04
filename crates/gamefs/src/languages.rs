//! The game's eleven languages, by the numbers the game gives them (the reference's `language.js`).

pub const LANGUAGES: [&str; 11] =
    ["ENGLISH", "GERMAN", "FRENCH", "SPANISH", "ITALIAN", "JAPANESE", "KOREAN", "CHINESE", "RUSSIAN", "POLISH", "THAI"];

/// A language from its number or its name, any case.
pub fn language_id(value: &str) -> Option<usize> {
    let id = if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        value.parse().ok()?
    } else {
        let name = value.to_uppercase();
        LANGUAGES.iter().position(|language| *language == name)?
    };
    (id < LANGUAGES.len()).then_some(id)
}

/// A language's name in small letters, as its speech archive spells it (`sfx2d_german.meg`).
pub fn language_name(id: usize) -> Option<String> {
    LANGUAGES.get(id).map(|name| name.to_lowercase())
}

/// The file holding a language's text.
pub fn text_file(id: usize) -> Option<String> {
    LANGUAGES.get(id).map(|name| format!("Data/Text/MasterTextFile_{name}.dat"))
}

/// The languages tried in turn for the game's text: the one asked for, then English, then every other in order, as
/// an install holds only the text of the languages it was installed in.
pub fn text_languages(asked: usize) -> Vec<usize> {
    let first = if asked < LANGUAGES.len() { asked } else { 0 };
    let mut order = vec![first];
    order.extend((0..LANGUAGES.len()).filter(|&id| id != first));
    order
}

/// Whether an archive's file name names a language: an install holds only those of its own languages.
pub fn names_a_language(archive: &str) -> bool {
    let name = archive.rsplit('/').next().unwrap_or(archive).to_uppercase();
    LANGUAGES.iter().any(|language| name.contains(language))
}
