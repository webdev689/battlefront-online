use super::master_file;
use crate::{Error, Text};
use std::collections::BTreeMap;

#[test]
fn reads_each_string_by_its_id_in_any_case() {
    let text =
        Text::parse(&master_file(&[("TEXT_UNIT_TIE", "TIE Fighter"), ("text_ok", "\u{feff}OK \u{1f600}")])).unwrap();
    assert_eq!(text.len(), 2);
    assert_eq!(text.get(" text_unit_tie "), "TIE Fighter");
    assert_eq!(text.get("TEXT_OK"), "OK \u{1f600}");
    assert_eq!(text.raw("TEXT_OK"), Some("OK \u{1f600}"));
    assert_eq!(text.raw("text_ok"), None);
}

#[test]
fn a_later_string_of_an_id_replaces_the_earlier() {
    let text = Text::parse(&master_file(&[("TEXT_A", "first"), ("Text_A", "second")])).unwrap();
    assert_eq!((text.len(), text.get("TEXT_A").as_ref()), (1, "second"));
}

#[test]
fn an_id_with_no_string_reads_as_itself() {
    let text = Text::default();
    assert_eq!(text.get("TEXT_UNIT_X_WING"), "UNIT X WING");
    assert_eq!(text.get("Plain_name"), "Plain name");
    assert_eq!(text.get("text_lower"), "text lower");
    assert_eq!(text.get(""), "");
}

#[test]
fn a_file_cut_short_is_refused() {
    let whole = master_file(&[("TEXT_A", "string")]);
    assert_eq!(Text::parse(&whole[..whole.len() - 1]), Err(Error::Strings));
    assert_eq!(Text::parse(&whole[..10]), Err(Error::Records));
    assert_eq!(Text::parse(&[1, 0]), Err(Error::Records));
    assert_eq!(Text::parse(&[0, 0, 0, 0]), Ok(Text::default()));
    let mut huge = master_file(&[("TEXT_A", "string")]);
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Text::parse(&huge), Err(Error::Strings));
}

#[test]
fn the_language_asked_for_is_read_else_english_else_the_first_there_is() {
    let file = |language: &str| format!("Data/Text/MasterTextFile_{language}.dat");
    let files: BTreeMap<String, Vec<u8>> = [
        (file("ENGLISH"), master_file(&[("TEXT_HI", "Hello")])),
        (file("GERMAN"), master_file(&[("TEXT_HI", "Hallo")])),
        (file("POLISH"), master_file(&[("TEXT_HI", "Cze\u{15b}\u{107}")])),
    ]
    .into_iter()
    .collect();
    let read = |path: &str| files.get(path).cloned();
    let hello = |asked: usize| {
        let (language, text) = Text::load(&read, asked).unwrap();
        (language, text.get("TEXT_HI").into_owned())
    };
    assert_eq!(hello(1), (1, "Hallo".to_owned()));
    assert_eq!(hello(2), (0, "Hello".to_owned()));
    assert_eq!(hello(99), (0, "Hello".to_owned()));
    let polish_only = |path: &str| (path == file("POLISH")).then(|| files[path].clone());
    assert_eq!(Text::load(&polish_only, 3).unwrap().0, 9);
    let (language, text) = Text::load(&|_: &str| None, 4).unwrap();
    assert_eq!((language, text.is_empty()), (4, true));
    assert_eq!(Text::load(&|_: &str| Some(Vec::new()), 0), Err(Error::Records));
}
