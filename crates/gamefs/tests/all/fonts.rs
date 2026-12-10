use crate::{Memory, font, open, text};
use gamefs::{EmbeddedFont, Game, embedded_fonts};

/// A program holding `fonts` between runs of other bytes.
fn program(fonts: &[Vec<u8>]) -> (Vec<u8>, Vec<u64>) {
    let mut out = vec![0x4d, 0x5a, 0, 1, 0, 0, 3];
    let mut places = Vec::new();
    for font in fonts {
        places.push(out.len() as u64);
        out.extend(font);
        out.extend([0, 1, 0, 0, 0xff]);
    }
    (out, places)
}

#[test]
fn finds_the_game_s_typefaces_and_where_they_lie() {
    let (bold, plain) = (font("EmpireAtWar-Bold", 3), font("EmpireAtWar-Plain_2", 1));
    let (bytes, places) = program(&[bold.clone(), plain.clone()]);
    let found = embedded_fonts(&bytes);
    let expected = [
        EmbeddedFont { name: "EmpireAtWar-Bold".to_owned(), offset: places[0], size: bold.len() as u64 },
        EmbeddedFont { name: "EmpireAtWar-Plain_2".to_owned(), offset: places[1], size: plain.len() as u64 },
    ];
    assert_eq!(found, expected);
}

#[test]
fn leaves_out_typefaces_that_are_not_the_game_s() {
    let (bytes, _) = program(&[font("Arial", 3), font("EmpireAtWar-", 3), font("EmpireAtWar-Bad Name", 1)]);
    assert!(embedded_fonts(&bytes).is_empty());
}

#[test]
fn leaves_out_a_font_whose_tables_run_past_the_program() {
    let whole = font("EmpireAtWar-Bold", 3);
    assert!(embedded_fonts(&whole[..whole.len() - 1]).is_empty());
}

#[test]
fn the_typefaces_are_files_of_the_game_from_the_expansion_s_program_first() {
    let (base, _) = program(&[font("EmpireAtWar-Base", 3)]);
    let (expansion, _) = program(&[font("EmpireAtWar-Bold", 3)]);
    let install = Memory::default()
        .listing("GameData/Data/MegaFiles.xml", &[])
        .with("GameData/sweaw.exe", base)
        .with("corruption/swfoc.exe", expansion.clone());
    let game = open(install.clone());
    let bold = game.read("Data/Fonts/EmpireAtWar-Bold.ttf").unwrap();
    assert_eq!(bold, font("EmpireAtWar-Bold", 3));
    assert_eq!(game.read("Data/Fonts/Game/EmpireAtWar-Bold.ttf").unwrap(), bold);
    assert!(game.entry("Data/Fonts/EmpireAtWar-Base.ttf").is_none());
    let base_game = Game::open(Box::new(install), Vec::new(), 0, false);
    assert!(base_game.entry("Data/Fonts/EmpireAtWar-Base.ttf").is_some());
}

#[test]
fn a_typeface_lies_over_the_game_s_loose_files_and_under_a_mod_s() {
    let (bytes, _) = program(&[font("EmpireAtWar-Bold", 3)]);
    let install = Memory::default()
        .listing("GameData/Data/MegaFiles.xml", &[])
        .with("GameData/Data/Fonts/EmpireAtWar-Bold.ttf", "loose")
        .with("GameData/StarWarsG.exe", bytes);
    assert_eq!(open(install.clone()).read("Data/Fonts/EmpireAtWar-Bold.ttf").unwrap(), font("EmpireAtWar-Bold", 3));
    let fonts = Memory::default().with("Data/Fonts/EmpireAtWar-Bold.ttf", "mod");
    let game = Game::open(Box::new(install), vec![Box::new(fonts)], 0, true);
    assert_eq!(text(&game, "Data/Fonts/EmpireAtWar-Bold.ttf"), "mod");
}
