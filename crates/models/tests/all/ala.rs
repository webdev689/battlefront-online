use crate::{chunk, floats, holder, mini, text};
use models::{ANIMATION_KINDS, Error, Frames, animation_kinds, animation_name, load_animation, parse_ala};

fn info(frames: u32, fps: f32, turns_block: u32, positions_block: u32) -> Vec<u8> {
    chunk(
        0x1001,
        &[
            mini(1, &frames.to_le_bytes()),
            mini(2, &fps.to_le_bytes()),
            mini(11, &turns_block.to_le_bytes()),
            mini(12, &positions_block.to_le_bytes()),
        ]
        .concat(),
    )
}

fn track(name: &str, index: u32, positions_at: i16, turns_at: i16, extra: &[Vec<u8>]) -> Vec<u8> {
    let info = [
        mini(4, &text(name)),
        mini(5, &index.to_le_bytes()),
        mini(6, &floats(&[1.0, 2.0, 3.0])),
        mini(7, &floats(&[0.5, 0.5, 0.5])),
        mini(14, &positions_at.to_le_bytes()),
        mini(16, &turns_at.to_le_bytes()),
        mini(17, &[1, 0, 2, 0, 3, 0, 4, 0]),
    ]
    .concat();
    let mut parts = vec![chunk(0x1003, &info)];
    parts.extend(extra.iter().cloned());
    holder(0x1002, &parts)
}

fn shorts(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

#[test]
fn reads_tracks_with_their_own_frames_shared_frames_or_one_pose() {
    let own = track(
        "Own",
        0,
        -1,
        -1,
        &[
            chunk(0x1004, &shorts(&[1, 2, 3, 4, 5, 6])),
            chunk(0x1006, &shorts(&[0, 0, 0, 100, 0, 0, 0, 100])),
            chunk(0x1007, &[0b10]),
        ],
    );
    let shared = track("Shared", 1, 3, 4, &[]);
    let short = track("Short", 2, -1, -1, &[chunk(0x1006, &shorts(&[7, 8, 9]))]);
    let held = track("Held", 3, -1, 0, &[]);
    let file = holder(
        0x1000,
        &[
            info(2, 15.0, 8, 6),
            own,
            shared,
            short,
            held,
            chunk(0x1009, &shorts(&[0; 16])),
            chunk(0x100a, &shorts(&[0; 12])),
        ],
    );
    let animation = parse_ala(&file).unwrap();
    assert_eq!((animation.frames, animation.fps), (2, 15.0));
    assert_eq!((animation.duration(), animation.loop_time()), (2.0 / 15.0, 1.0 / 15.0));
    let [own, shared, short, held] = &animation.tracks[..] else { panic!("four tracks") };
    assert_eq!((own.name.as_str(), own.index, own.offset, own.scale), ("Own", Some(0), [1.0, 2.0, 3.0], [0.5; 3]));
    assert_eq!(animation.positions_of(own).map(|(values, stride, at)| (values.len(), stride, at)), Some((6, 3, 0)));
    assert_eq!(animation.turns_of(own).map(|(_, stride, at)| (stride, at)), Some((4, 0)));
    assert_eq!(own.visibility.as_deref(), Some(&[0b10][..]));
    assert_eq!(shared.positions, Some(Frames::Shared { stride: 6, at: 3 }));
    assert_eq!(shared.turns, Some(Frames::Shared { stride: 8, at: 4 }));
    assert_eq!(animation.turns_of(shared).map(|(values, ..)| values.len()), Some(16));
    assert_eq!((short.turns.is_none(), short.default_turn.as_deref()), (true, Some(&[7, 8, 9][..])));
    assert_eq!((held.positions.is_none(), held.turns.is_some()), (true, true));
    assert_eq!(held.default_turn.as_deref(), Some(&[1, 2, 3, 4][..]));
}

#[test]
fn an_animation_without_a_rate_runs_at_30_frames_a_second() {
    let animation = parse_ala(&holder(0x1000, &[info(0, 0.0, 0, 0)])).unwrap();
    assert_eq!((animation.frames, animation.fps, animation.duration()), (1, 30.0, 1.0 / 30.0));
    let nan = parse_ala(&holder(0x1000, &[info(4, f32::NAN, 0, 0)])).unwrap();
    assert_eq!(nan.fps, 30.0);
    assert_eq!(parse_ala(&chunk(0x2000, &[])).unwrap().tracks.len(), 0);
}

#[test]
fn shared_frames_need_their_block_and_their_column() {
    let file = holder(
        0x1000,
        &[
            info(2, 30.0, 0, 6),
            track("A", 0, 2, 2, &[]),
            chunk(0x1009, &shorts(&[0; 8])),
            chunk(0x100a, &shorts(&[0; 12])),
        ],
    );
    let animation = parse_ala(&file).unwrap();
    assert_eq!(animation.tracks[0].positions, Some(Frames::Shared { stride: 6, at: 2 }));
    assert_eq!(animation.tracks[0].turns, None);
}

#[test]
fn the_frames_a_moment_lies_between() {
    let animation = parse_ala(&holder(0x1000, &[info(5, 30.0, 0, 0)])).unwrap();
    assert_eq!(animation.frame_keys(2.5, false), (2, 3));
    assert_eq!(animation.frame_keys(9.0, false), (3, 3));
    assert_eq!(animation.frame_keys(2.5, true), (2, 3));
    assert_eq!(animation.frame_keys(3.5, true), (3, 0));
    assert_eq!(animation.frame_keys(9.0, true), (1, 2));
    let single = parse_ala(&holder(0x1000, &[info(1, 30.0, 0, 0)])).unwrap();
    assert_eq!((single.frame_keys(0.7, false), single.frame_keys(0.7, true)), ((0, 0), (0, 0)));
}

#[test]
fn a_damaged_animation_is_refused() {
    let odd = holder(0x1000, &[track("A", 0, -1, -1, &[chunk(0x1004, &[1, 2, 3])])]);
    assert_eq!(parse_ala(&odd), Err(Error::Length));
}

#[test]
fn animations_are_named_and_found_by_kind() {
    assert_eq!(animation_name("Ships/tie_fighter.ALO", "IDLE", 0), "SHIPS/TIE_FIGHTER_IDLE_00.ALA");
    assert_eq!(animation_name("prop", "Die", 112), "PROP_Die_112.ALA");
    let have = ["TIE_IDLE_00.ALA", "TIE_IDLE_01.ALA", "TIE_IDLE_03.ALA", "TIE_DIE_00.ALA", "TIE_MOVE_01.ALA"];
    let kinds = animation_kinds("TIE", |name| have.contains(&name));
    assert_eq!(
        kinds,
        [
            ("IDLE", vec!["TIE_IDLE_00.ALA".to_owned(), "TIE_IDLE_01.ALA".to_owned()]),
            ("DIE", vec!["TIE_DIE_00.ALA".to_owned()])
        ]
    );
    assert_eq!(ANIMATION_KINDS.len(), 119);
    let bytes = holder(0x1000, &[info(3, 30.0, 0, 0)]);
    let read = |path: &str| (path == "Data/Art/Models/TIE_IDLE_00.ALA").then(|| bytes.clone());
    assert_eq!(load_animation(&read, "tie_idle_00.ala").map(|animation| animation.frames), Some(3));
}
