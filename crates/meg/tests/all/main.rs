#![cfg(test)]
use meg::{Error, key, read_file, read_index};
use std::io::Cursor;

/// An archive holding `names`, then a record for each of `files` (the place of its name, its bytes), with the files'
/// bytes laid after the records in order.
fn archive(names: &[&[u8]], files: &[(u32, &[u8])]) -> Vec<u8> {
    let names_bytes: usize = names.iter().map(|name| 2 + name.len()).sum();
    let mut offset = 8 + names_bytes + 20 * files.len();
    let mut out = Vec::new();
    out.extend(u32::try_from(names.len()).unwrap().to_le_bytes());
    out.extend(u32::try_from(files.len()).unwrap().to_le_bytes());
    for name in names {
        out.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        out.extend(*name);
    }
    for (place, (name, bytes)) in files.iter().enumerate() {
        out.extend(0_u32.to_le_bytes());
        out.extend(u32::try_from(place).unwrap().to_le_bytes());
        out.extend(u32::try_from(bytes.len()).unwrap().to_le_bytes());
        out.extend(u32::try_from(offset).unwrap().to_le_bytes());
        out.extend(name.to_le_bytes());
        offset += bytes.len();
    }
    for (_, bytes) in files {
        out.extend(*bytes);
    }
    out
}

#[test]
fn lists_each_file_in_order_and_reads_its_bytes() {
    let mut cursor =
        Cursor::new(archive(&[b"DATA\\XML\\A.XML", b"DATA\\ART\\B.ALO"], &[(0, b"first"), (1, b"second!")]));
    let index = read_index(&mut cursor).unwrap();
    let names: Vec<&str> = index.entries().iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["DATA\\XML\\A.XML", "DATA\\ART\\B.ALO"]);
    assert_eq!(read_file(&mut cursor, index.get("DATA\\XML\\A.XML").unwrap()).unwrap(), b"first");
    assert_eq!(read_file(&mut cursor, index.get("DATA\\ART\\B.ALO").unwrap()).unwrap(), b"second!");
}

#[test]
fn finds_a_file_by_any_spelling_of_its_path() {
    assert_eq!(key("Data//Xml\\\\units.xml"), "DATA\\XML\\UNITS.XML");
    let mut cursor = Cursor::new(archive(&[b"DATA\\XML\\UNITS.XML"], &[(0, b"x")]));
    let index = read_index(&mut cursor).unwrap();
    assert!(index.get("data/xml/units.xml").is_some());
    assert!(index.get("data/xml/other.xml").is_none());
}

#[test]
fn a_later_record_of_the_same_name_is_the_one_found() {
    let mut cursor = Cursor::new(archive(&[b"A.XML", b"a.xml"], &[(0, b"old"), (1, b"new")]));
    let index = read_index(&mut cursor).unwrap();
    assert_eq!(index.len(), 2);
    assert_eq!(read_file(&mut cursor, index.get("A.XML").unwrap()).unwrap(), b"new");
}

#[test]
fn names_are_read_as_latin1() {
    let mut cursor = Cursor::new(archive(&[b"\xe9t\xe9.xml"], &[(0, b"x")]));
    let index = read_index(&mut cursor).unwrap();
    assert_eq!(index.entries()[0].name, "été.xml");
    assert!(index.get("ÉTÉ.XML").is_some());
}

#[test]
fn an_archive_with_no_files_is_empty() {
    let index = read_index(&mut Cursor::new(archive(&[], &[]))).unwrap();
    assert!(index.is_empty());
}

#[test]
fn refuses_counts_the_archive_cannot_hold() {
    let mut bytes = Vec::new();
    bytes.extend(1000_u32.to_le_bytes());
    bytes.extend(0_u32.to_le_bytes());
    let result = read_index(&mut Cursor::new(bytes));
    assert!(matches!(result, Err(Error::Counts { names: 1000, files: 0, length: 8 })));
}

#[test]
fn refuses_a_record_naming_no_name() {
    let result = read_index(&mut Cursor::new(archive(&[b"A.XML"], &[(5, b"x")])));
    assert!(matches!(result, Err(Error::NoSuchName { record: 0, name: 5 })));
}

#[test]
fn refuses_a_file_running_past_the_end() {
    let mut bytes = archive(&[b"A.XML"], &[(0, b"abc")]);
    bytes.pop();
    let result = read_index(&mut Cursor::new(bytes));
    assert!(matches!(result, Err(Error::PastEnd { ref name, .. }) if name == "A.XML"));
}

#[test]
fn an_archive_cut_short_in_its_head_is_an_io_error() {
    let result = read_index(&mut Cursor::new(vec![1, 0, 0, 0]));
    assert!(matches!(result, Err(Error::Io(_))));
}
