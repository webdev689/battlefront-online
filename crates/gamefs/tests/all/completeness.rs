use crate::Memory;
use gamefs::{missing_archives, most_complete};

fn copy(listed: &[&str], present: &[&str]) -> Memory {
    let mut copy = Memory::default().listing("GameData/Data/MegaFiles.xml", listed);
    for archive in present {
        copy = copy.with(&format!("GameData/{archive}"), "x");
    }
    copy
}

#[test]
fn counts_each_listed_archive_the_copy_lacks_but_not_another_language_s() {
    let install =
        copy(&["Data\\Config.meg", "Data\\Models.meg", "Data\\Audio\\SFX\\sfx2d_german.meg"], &["Data/config.MEG"])
            .with("corruption/swfoc.exe", "x");
    assert_eq!(missing_archives(&install), ["GameData/Data/Models.meg", "corruption/Data/MegaFiles.xml"]);
}

#[test]
fn a_copy_without_gamedata_misses_its_list() {
    assert_eq!(missing_archives(&Memory::default()), ["GameData/Data/MegaFiles.xml"]);
}

#[test]
fn the_most_complete_copy_is_chosen_the_first_on_a_tie() {
    let list = ["Data\\A.meg", "Data\\B.meg", "Data\\C.meg"];
    let copies = vec![
        ("one missing", copy(&list, &["Data/A.meg", "Data/B.meg"])),
        ("none missing", copy(&list, &["Data/A.meg", "Data/B.meg", "Data/C.meg"])),
        ("also none", copy(&list, &["Data/A.meg", "Data/B.meg", "Data/C.meg"])),
    ];
    let best = most_complete(copies, |(_, copy)| copy as &dyn gamefs::Source).unwrap();
    assert_eq!(best.0, "none missing");
    assert!(most_complete(Vec::<Memory>::new(), |copy| copy as &dyn gamefs::Source).is_none());
}
