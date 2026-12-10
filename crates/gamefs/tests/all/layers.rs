use crate::{Memory, open, text};
use gamefs::{Game, language_id};

const LIST: &str = "GameData/Data/MegaFiles.xml";

/// GameData mounting Config.meg, which holds A.XML and B.XML.
fn install() -> Memory {
    Memory::default()
        .listing(LIST, &["Data\\Config.meg"])
        .archive("GameData/Data/Config.meg", &[("DATA\\XML\\A.XML", b"config"), ("DATA\\XML\\B.XML", b"b")])
}

#[test]
fn a_file_is_read_from_the_archive_its_folder_lists() {
    let game = open(install());
    assert_eq!(text(&game, "Data/XML/A.xml"), "config");
    // The list is itself a loose file of the game.
    assert_eq!(game.len(), 3);
    assert!(game.skipped().is_empty());
}

#[test]
fn patches_then_sounds_then_loose_files_then_the_expansion_lie_over_the_listed_archives() {
    let mut install = install().archive("GameData/Data/Patch.meg", &[("DATA\\XML\\A.XML", b"patch")]);
    let game = open(install.clone());
    assert_eq!(text(&game, "DATA\\XML\\A.XML"), "patch");
    install = install.archive("GameData/Data/64Patch.meg", &[("DATA\\XML\\A.XML", b"64")]);
    assert_eq!(text(&open(install.clone()), "DATA\\XML\\A.XML"), "64");
    install = install.archive("GameData/Data/Audio/SFX/sfx3d_non_localized.meg", &[("DATA\\XML\\A.XML", b"sound")]);
    assert_eq!(text(&open(install.clone()), "DATA\\XML\\A.XML"), "sound");
    install = install.with("GameData/Data/XML/A.XML", "loose");
    assert_eq!(text(&open(install.clone()), "DATA\\XML\\A.XML"), "loose");
    install = install.listing("corruption/Data/MegaFiles.xml", &[]).with("corruption/Data/XML/A.XML", "expansion");
    assert_eq!(text(&open(install), "DATA\\XML\\A.XML"), "expansion");
}

#[test]
fn without_the_expansion_only_gamedata_is_read() {
    let install = install().listing("EAWX/Data/MegaFiles.xml", &[]).with("EAWX/Data/XML/A.XML", "expansion");
    assert_eq!(text(&open(install.clone()), "Data/XML/A.XML"), "expansion");
    let game = Game::open(Box::new(install), Vec::new(), 0, false);
    assert_eq!(text(&game, "Data/XML/A.XML"), "config");
}

#[test]
fn a_folder_without_a_megafiles_list_is_not_read() {
    let install = install().with("corruption/Data/XML/A.XML", "expansion");
    assert_eq!(text(&open(install), "Data/XML/A.XML"), "config");
}

#[test]
fn an_archive_listed_twice_is_mounted_at_its_first_place() {
    let install = install()
        .listing(LIST, &["Data\\Config.meg", "Data\\Other.meg", "Data\\Config.meg", "Data\\Patch.meg"])
        .archive("GameData/Data/Other.meg", &[("DATA\\XML\\A.XML", b"other")])
        .archive("GameData/Data/Patch.meg", &[("DATA\\XML\\B.XML", b"patch")]);
    let game = open(install);
    assert_eq!(text(&game, "Data/XML/A.XML"), "other");
    assert_eq!(text(&game, "Data/XML/B.XML"), "patch");
}

#[test]
fn paths_are_matched_whatever_their_case() {
    let install = Memory::default()
        .listing("gamedata/DATA/megafiles.XML", &["data\\CONFIG.MEG"])
        .archive("gamedata/DATA/Config.meg", &[("Data\\Xml\\A.xml", b"config")])
        .with("gamedata/DATA/xml/b.Xml", "loose");
    let game = open(install);
    assert_eq!(text(&game, "data/xml/a.XML"), "config");
    assert_eq!(text(&game, "DATA//XML\\B.XML"), "loose");
}

#[test]
fn an_empty_loose_file_takes_a_file_away_until_a_later_layer_names_it() {
    let install = install().with("GameData/Data/XML/A.XML", "");
    let game = open(install.clone());
    assert!(game.entry("Data/XML/A.XML").is_none());
    assert!(game.read("Data/XML/A.XML").is_err());
    let install = install
        .listing("corruption/Data/MegaFiles.xml", &["Data\\More.meg"])
        .archive("corruption/Data/More.meg", &[("DATA\\XML\\A.XML", b"back")]);
    assert_eq!(text(&open(install), "Data/XML/A.XML"), "back");
}

#[test]
fn keys_are_listed_in_byte_order() {
    let install = install()
        .archive("GameData/Data/Patch.meg", &[("DATA\\XML\\C.XML", b"c"), ("DATA\\Art\\Z.TGA", b"z")])
        .with("GameData/Data/XML/B.XML", "");
    let game = open(install);
    let keys: Vec<&str> = game.keys().collect();
    assert_eq!(keys, ["DATA\\ART\\Z.TGA", "DATA\\MEGAFILES.XML", "DATA\\XML\\A.XML", "DATA\\XML\\C.XML"]);
}

#[test]
fn of_loose_names_differing_only_in_case_the_one_listed_later_wins() {
    let install = install().with("GameData/Data/XML/a.xml", "small").with("GameData/Data/XML/A.XML", "");
    assert_eq!(text(&open(install), "Data/XML/A.XML"), "small");
}

#[test]
fn mods_lie_over_the_game_in_order_and_the_game_s_own_copy_stays_readable() {
    let first = Memory::default()
        .listing("Data/MegaFiles.xml", &["Data\\Mod.meg"])
        .archive("Data/Mod.meg", &[("DATA\\XML\\A.XML", b"first"), ("DATA\\XML\\B.XML", b"first b")]);
    let second = Memory::default().with("Data/XML/A.XML", "second").with("Data/XML/B.XML", "");
    let game = Game::open(Box::new(install()), vec![Box::new(first), Box::new(second)], 0, true);
    assert_eq!(text(&game, "Data/XML/A.XML"), "second");
    assert_eq!(game.entry("Data/XML/A.XML").unwrap().source, 2);
    assert!(game.entry("Data/XML/B.XML").is_none());
    assert_eq!(game.read_base("Data/XML/A.XML").unwrap(), b"config");
    assert_eq!(game.read_base("Data/XML/B.XML").unwrap(), b"b");
    assert_eq!(game.base_entry("Data/XML/B.XML").unwrap().source, 0);
}

#[test]
fn speech_is_read_in_the_language_chosen() {
    let install = install()
        .archive("GameData/Data/Audio/SFX/sfx2d_english.meg", &[("DATA\\AUDIO\\SPEECH\\HI.WAV", b"hello")])
        .archive("GameData/Data/Audio/SFX/sfx2d_german.meg", &[("DATA\\AUDIO\\SPEECH\\HI.WAV", b"hallo")]);
    let german = language_id("german").unwrap();
    let mut game = Game::open(Box::new(install), Vec::new(), german, true);
    assert_eq!(text(&game, "Data/Audio/Speech/Hi.wav"), "hallo");
    game.set_language(0);
    assert_eq!((game.language(), text(&game, "Data/Audio/Speech/Hi.wav").as_str()), (0, "hello"));
    game.set_language(german);
    assert_eq!(text(&game, "Data/Audio/Speech/Hi.wav"), "hallo");
}

#[test]
fn a_speech_archive_the_folder_lists_stays_where_the_list_put_it() {
    let install = install()
        .listing(LIST, &["Data\\Audio\\SFX\\sfx2d_english.meg", "Data\\Config.meg"])
        .archive("GameData/Data/Audio/SFX/sfx2d_english.meg", &[("DATA\\XML\\A.XML", b"speech")]);
    assert_eq!(text(&open(install), "Data/XML/A.XML"), "config");
}

/// Each game folder's list mounting nothing, GameData's sound archive with no speech and its speech in English and
/// French, and the expansion's speech in French (the reference's `tools/test-localized-media.mjs`).
fn speaking() -> Memory {
    Memory::default()
        .with("GameData/Data/megafiles.xml", "<Mega_Files/>")
        .with("corruption/Data/megafiles.xml", "<Mega_Files/>")
        .archive("GameData/Data/Audio/SFX/sfx2d_non_localized.meg", &[("CLICK.WAV", b"common")])
        .archive(
            "GameData/Data/Audio/SFX/sfx2d_english.meg",
            &[("SAME.WAV", b"english"), ("ONLY_ENG.WAV", b"English only")],
        )
        .archive("GameData/Data/Audio/SFX/sfx2d_french.meg", &[("SAME.WAV", b"french"), ("DELETE.WAV", b"gone")])
        .archive("corruption/Data/Audio/SFX/sfx2d_french.meg", &[("SAME.WAV", b"expansion")])
}

/// The reference's case (`tools/test-localized-media.mjs`) for `forLanguage` in `tools/megfs.mjs`.
#[test]
fn another_language_s_speech_takes_the_first_s_place_in_each_game_folder() {
    let mut game = open(speaking());
    let french = language_id("French").unwrap();
    assert_eq!(french, 2);
    game.set_language(french);
    assert_eq!(text(&game, "SAME.WAV"), "expansion");
    assert!(game.resolve("ONLY_ENG.WAV").is_none());
    assert!(game.resolve("CLICK.WAV").is_some());
}

/// The reference's case (`tools/test-localized-media.mjs`) for `openGame` and `forLanguage` in `tools/megfs.mjs`.
#[test]
fn a_mod_s_loose_files_lie_over_the_speech_of_any_language() {
    let install = speaking().archive(
        "GameData/Data/Audio/SFX/sfx2d_french.meg",
        &[("DATA\\SAME.WAV", b"base"), ("DATA\\DELETE.WAV", b"deleted")],
    );
    let mods = Memory::default().with("Data/SAME.WAV", "mod").with("Data/DELETE.WAV", "");
    let mut game = Game::open(Box::new(install), vec![Box::new(mods)], 2, true);
    assert_eq!(text(&game, "Data/SAME.WAV"), "mod");
    assert!(game.resolve("Data/DELETE.WAV").is_none());
    game.set_language(0);
    assert_eq!(text(&game, "Data/SAME.WAV"), "mod");
    assert!(game.resolve("Data/DELETE.WAV").is_none());
}

/// The reference's case (`tools/test-localized-media.mjs`) for `forLanguage` in `tools/megfs.mjs`.
#[test]
fn a_speech_archive_the_folder_lists_stays_mounted_in_another_language() {
    let list = "<Mega_Files><File>Data/Audio/SFX/sfx2d_english.meg</File></Mega_Files>";
    let mut game = open(speaking().with("GameData/Data/megafiles.xml", list));
    game.set_language(2);
    assert!(game.resolve("ONLY_ENG.WAV").is_some());
}

#[test]
fn a_tga_opens_as_the_dds_of_its_name_when_only_that_is_there() {
    let install = install().with("GameData/Data/Art/Textures/Rock.dds", "dds").with("GameData/Data/Art/Sky.tga", "tga");
    let game = open(install);
    assert_eq!(game.resolve("Data/Art/Textures/rock.tga").unwrap(), "DATA\\ART\\TEXTURES\\ROCK.DDS");
    assert_eq!(text(&game, "Data/Art/Textures/Rock.tga"), "dds");
    assert_eq!(text(&game, "Data/Art/Sky.tga"), "tga");
    assert!(game.resolve("Data/Art/Sea.tga").is_none());
}

#[test]
fn a_part_is_cut_at_the_file_s_end() {
    let install = install().archive("GameData/Data/Patch.meg", &[("X.BIN", b"0123456789"), ("Y.BIN", b"after")]);
    let game = open(install);
    assert_eq!(game.read_part("X.BIN", 2, 3).unwrap(), b"234");
    assert_eq!(game.read_part("X.BIN", 8, 100).unwrap(), b"89");
    assert_eq!(game.read_part("X.BIN", 50, 4).unwrap(), b"");
    let entry = *game.entry("X.BIN").unwrap();
    assert_eq!(game.file_path(&entry), "GameData/Data/Patch.meg");
}

#[test]
fn a_damaged_archive_is_skipped_and_the_rest_still_mounted() {
    let install = install()
        .listing(LIST, &["Data\\Config.meg", "Data\\Broken.meg"])
        .with("GameData/Data/Broken.meg", vec![9, 9, 9]);
    let game = open(install);
    assert_eq!(text(&game, "Data/XML/A.XML"), "config");
    let skipped: Vec<&str> = game.skipped().iter().map(|skipped| skipped.file.as_str()).collect();
    assert_eq!(skipped, ["GameData/Data/Broken.meg"]);
}

#[test]
fn a_folder_named_as_an_archive_is_not_mounted() {
    let install = install()
        .listing(LIST, &["Data\\Folder.meg", "Data\\Config.meg"])
        .with("GameData/Data/Folder.meg/inside.txt", "x");
    let game = open(install);
    assert!(game.skipped().is_empty());
    assert_eq!(text(&game, "Data/Folder.meg/inside.txt"), "x");
}
