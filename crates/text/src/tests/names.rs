use crate::{decode_name_file, name_list};

fn utf16(text: &str, little_endian: bool) -> Vec<u8> {
    text.encode_utf16().flat_map(|unit| if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() }).collect()
}

#[test]
fn a_name_file_is_read_in_the_encoding_its_mark_names() {
    let mut little = vec![0xff, 0xfe];
    little.extend(utf16("Tyrant\r\nAvenger", true));
    assert_eq!(name_list(&little), ["Tyrant", "Avenger"]);
    let mut big = vec![0xfe, 0xff];
    big.extend(utf16("Accuser", false));
    assert_eq!(decode_name_file(&big), "Accuser");
    assert_eq!(decode_name_file(b"\xef\xbb\xbfJudicator\xc3\xa9"), "Judicator\u{e9}");
}

#[test]
fn utf16_without_a_mark_is_told_by_its_zero_bytes() {
    assert_eq!(decode_name_file(&utf16("Home One\nDefiance", true)), "Home One\nDefiance");
    assert_eq!(decode_name_file(&utf16("Liberty", false)), "Liberty");
    assert_eq!(decode_name_file(b"Ab"), "Ab");
}

#[test]
fn any_other_name_file_is_windows_1252_one_name_a_line() {
    assert_eq!(name_list(b"  Ackbar\x92s Pride \r\n\r\n\tRedemption\n\xa0\n"), ["Ackbar\u{2019}s Pride", "Redemption"]);
    assert!(name_list(b"").is_empty());
}
