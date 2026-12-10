use crate::Memory;
use gamefs::{
    LANGUAGES, find, language_id, language_name, listed, names_a_language, size_of, text_file, text_languages,
};

#[test]
fn megafiles_lists_each_named_archive_in_order() {
    let xml =
        b"<Mega_Files>\n <File> Data\\Config.meg </File><File></File>\n<File>Data\\Models.meg</File></Mega_Files>";
    assert_eq!(listed(xml), ["Data/Config.meg", "Data/Models.meg"]);
}

#[test]
fn megafiles_skips_an_element_holding_another() {
    let xml = b"<File>broken<File>Data\\A.meg</File><File>\tData\\B.meg\r\n</File>";
    assert_eq!(listed(xml), ["Data/A.meg", "Data/B.meg"]);
    assert!(listed(b"<File>Data\\Unclosed.meg").is_empty());
}

#[test]
fn megafiles_reads_its_bytes_as_utf8_and_trims_javascript_s_white_space() {
    assert_eq!(listed("\u{feff}<File>Data\\été.meg</File>".as_bytes()), ["Data/été.meg"]);
    assert_eq!(listed(b"<File>Data\\\xe9t\xe9.meg</File>"), ["Data/\u{fffd}t\u{fffd}.meg"]);
    assert_eq!(listed("<File>\u{a0}A.meg\u{feff}</File><File>\u{85}B.meg</File>".as_bytes()), ["A.meg", "\u{85}B.meg"]);
}

#[test]
fn megafiles_names_white_space_alone_by_its_last_character() {
    assert_eq!(listed(b"<File> \t</File><File> </File>"), ["\t", " "]);
}

#[test]
fn a_language_is_found_by_number_or_by_name() {
    assert_eq!(language_id("german"), Some(1));
    assert_eq!(language_id("Thai"), Some(10));
    assert_eq!(language_id("3"), Some(3));
    assert_eq!(language_id("11"), None);
    assert_eq!(language_id("klingon"), None);
    assert_eq!(language_id(""), None);
    assert_eq!(language_name(4).as_deref(), Some("italian"));
    assert_eq!(text_file(1).as_deref(), Some("Data/Text/MasterTextFile_GERMAN.dat"));
    assert_eq!(text_file(LANGUAGES.len()), None);
}

#[test]
fn text_is_tried_in_the_language_asked_then_english_then_the_rest() {
    assert_eq!(text_languages(2), [2, 0, 1, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(text_languages(0), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(text_languages(99)[0], 0);
}

#[test]
fn an_archive_named_for_a_language_is_known_by_its_file_name() {
    assert!(names_a_language("Data/Audio/SFX/sfx2d_german.meg"));
    assert!(names_a_language("Data/EnglishSpeech.meg"));
    assert!(!names_a_language("German/Data/Config.meg"));
}

#[test]
fn a_path_is_found_whatever_its_case_taking_the_first_name_in_byte_order() {
    let source = Memory::default().with("Game/Data/b.xml", "1").with("game/data/B.XML", "22");
    assert_eq!(find(&source, "GAME/DATA/b.Xml").as_deref(), Some("Game/Data/b.xml"));
    assert_eq!(find(&source, "game//data/").as_deref(), Some("Game/Data"));
    assert_eq!(find(&source, "Game/Missing"), None);
    assert_eq!(size_of(&source, "game/data/B.XML"), Some(2));
    assert_eq!(size_of(&source, "game/data"), None);
}
