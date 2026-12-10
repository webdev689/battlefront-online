use crate::{chunk, floats, holder, mini, text};
use models::three::IDENTITY;
use models::{Animation, AnimationState, Bone, BrokenSkeleton, Model, Pose, parse_ala};

const AT_REST: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
/// A quarter turn about z, at x 10.
const TURNED: [f32; 12] = [0.0, -1.0, 0.0, 10.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn moved(x: f32, y: f32, z: f32) -> [f32; 12] {
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z]
}

fn bone(name: &str, parent: i32, matrix: [f32; 12]) -> Bone {
    Bone { name: name.to_owned(), parent, visible: true, billboard: 0, matrix: Some(matrix) }
}

fn pose(bones: Vec<Bone>) -> Pose {
    Pose::new(&Model { bones, ..Model::default() }).unwrap()
}

fn close<const N: usize>(found: [f64; N], wanted: [f64; N]) {
    let near = found.iter().zip(&wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-6);
    assert!(near, "{found:?} is not {wanted:?}");
}

fn animation(frames: u32, fps: f32, tracks: &[Vec<u8>]) -> Animation {
    let info = chunk(0x1001, &[mini(1, &frames.to_le_bytes()), mini(2, &fps.to_le_bytes())].concat());
    let mut parts = vec![info];
    parts.extend(tracks.iter().cloned());
    parse_ala(&holder(0x1000, &parts)).unwrap()
}

/// A track at an offset, its positions in steps of 1 from it.
fn track(name: &str, index: u32, offset: [f32; 3], held: Option<[i16; 4]>, frames: &[Vec<u8>]) -> Vec<u8> {
    let mut info = [mini(4, &text(name)), mini(5, &index.to_le_bytes()), mini(6, &floats(&offset))].concat();
    info.extend(mini(7, &floats(&[1.0, 1.0, 1.0])));
    if let Some(held) = held {
        info.extend(mini(17, &held.iter().flat_map(|part| part.to_le_bytes()).collect::<Vec<_>>()));
    }
    let mut parts = vec![chunk(0x1003, &info)];
    parts.extend(frames.iter().cloned());
    holder(0x1002, &parts)
}

fn positions(values: &[u16]) -> Vec<u8> {
    chunk(0x1004, &values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<_>>())
}

fn turns(values: &[i16]) -> Vec<u8> {
    chunk(0x1006, &values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<_>>())
}

fn visibility(bits: &[u8]) -> Vec<u8> {
    chunk(0x1007, bits)
}

#[test]
fn bones_stand_against_the_model_through_their_parents() {
    let pose = pose(vec![bone("Body", -1, TURNED), bone("Gun", 0, moved(5.0, 0.0, 0.0))]);
    let body = &pose.bones()[0];
    close(body.position, [10.0, 0.0, 0.0]);
    close(body.turn, [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()]);
    close(body.scale, [1.0, 1.0, 1.0]);
    close(pose.bones()[1].place(), [10.0, 5.0, 0.0]);
    assert_eq!(pose.bones()[1].parent(), Some(0));
}

#[test]
fn a_mirrored_bone_is_its_first_axis_turned_about() {
    let pose = pose(vec![bone("Mirror", -1, [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0])]);
    assert_eq!(pose.bones()[0].scale, [-1.0, 1.0, 1.0]);
    assert_eq!(pose.bones()[0].turn, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(pose.bones()[0].world()[0], -1.0);
}

#[test]
fn a_bone_that_is_its_own_parent_or_ancestor_hangs_from_nothing() {
    let own = pose(vec![bone("Loose", 0, moved(1.0, 2.0, 3.0)), bone("Below", 0, moved(1.0, 0.0, 0.0))]);
    assert_eq!(own.bones()[0].world(), &IDENTITY);
    assert_eq!(own.bones()[1].world(), &IDENTITY);
    assert_eq!(own.bones()[0].position, [1.0, 2.0, 3.0]);
    let ring = pose(vec![bone("A", 1, moved(1.0, 0.0, 0.0)), bone("B", 0, moved(1.0, 0.0, 0.0))]);
    assert!(ring.bones().iter().all(|bone| bone.world() == &IDENTITY));
}

#[test]
fn a_bone_with_a_missing_parent_or_no_pose_is_refused() {
    let missing = Model { bones: vec![bone("A", -1, AT_REST), bone("B", 2, AT_REST)], ..Model::default() };
    assert_eq!(Pose::new(&missing), Err(BrokenSkeleton));
    let unposed = Bone { matrix: None, ..bone("A", -1, AT_REST) };
    assert_eq!(Pose::new(&Model { bones: vec![unposed], ..Model::default() }), Err(BrokenSkeleton));
}

#[test]
fn bones_are_found_by_name_in_any_case_else_by_the_part_of_a_body() {
    let pose = pose(vec![
        bone("Bip01", -1, AT_REST),
        bone("Bip01 Spine", 0, AT_REST),
        bone("Bip01 Spine1", 1, AT_REST),
        bone("Bip01 Spine2", 2, AT_REST),
        bone("Bip01 Head", 3, AT_REST),
        bone("Bip01 L Hand", 3, AT_REST),
        bone("Spine9", 0, AT_REST),
        bone("Turret", 0, AT_REST),
        bone("TURRET", 0, AT_REST),
    ]);
    assert_eq!(pose.bone("turret"), Some(8));
    assert_eq!(pose.bone("bip01 head"), Some(4));
    for hand in ["L_Hand", "LeftHand", "Hand_L", "l.hand"] {
        assert_eq!(pose.bone(hand), Some(5), "{hand}");
    }
    assert_eq!(pose.bone("R_Hand"), None);
    // The spine's bones above the head, in order: a spine bone off to the side is passed over.
    assert_eq!(pose.bone("Torso"), Some(2));
    assert_eq!(pose.bone("Chest"), Some(3));
    assert_eq!(pose.bone(""), None);
}

#[test]
fn an_animation_poses_its_bones_between_two_frames() {
    let arm = track(
        "Arm",
        0,
        [1.0, 0.0, 0.0],
        None,
        &[
            positions(&[0, 0, 0, 10, 0, 0, 20, 0, 0]),
            turns(&[0, 0, 0, 1000, 0, 0, 707, 707, 0, 0, 707, 707]),
            visibility(&[0b010]),
        ],
    );
    let clip = animation(3, 10.0, &[arm]);
    let mut pose = pose(vec![bone("Arm", -1, AT_REST)]);
    let mut state = AnimationState::new(&clip, &pose, false, 1.0, 0.0);
    assert!(state.step(&clip, &mut pose, 0.05));
    let arm = &pose.bones()[0];
    close(arm.position, [6.0, 0.0, 0.0]);
    let eighth = std::f64::consts::PI / 8.0;
    close(arm.turn, [0.0, 0.0, libm::sin(eighth), libm::cos(eighth)]);
    close(arm.place(), [6.0, 0.0, 0.0]);
    assert!(!arm.visible);
    assert!(arm.hidden_by_animation);
    assert_eq!(arm.shown_before_animation, Some(true));
    // Past the second frame it holds the last two, which are the same.
    assert!(state.step(&clip, &mut pose, 0.1));
    close(pose.bones()[0].position, [11.0, 0.0, 0.0]);
    assert!(pose.bones()[0].visible);
}

#[test]
fn an_animation_stops_just_short_of_its_end_or_comes_round_again() {
    let clip = animation(3, 10.0, &[track("Arm", 0, [0.0; 3], None, &[])]);
    let mut pose = pose(vec![bone("Arm", -1, AT_REST)]);
    let mut once = AnimationState::new(&clip, &pose, false, 2.0, 0.0);
    assert!(!once.step(&clip, &mut pose, 0.2));
    assert!(once.done);
    close([once.time], [0.3 - 1e-4]);
    assert!(!once.step(&clip, &mut pose, 0.1));
    once.seek(&clip, &mut pose, 2.0);
    assert!(!once.done);
    close([once.time], [0.9999 * 0.3]);
    // Looping, the last frame is the first again: a round is two frames.
    let mut looping = AnimationState::new(&clip, &pose, true, 1.0, 0.0);
    assert!(looping.step(&clip, &mut pose, 0.25));
    close([looping.time], [0.05]);
}

#[test]
fn a_track_moves_the_bone_of_its_name_else_the_one_at_its_place_when_it_has_no_name() {
    let clip = animation(
        1,
        30.0,
        &[
            track("arm", 7, [1.0, 0.0, 0.0], None, &[]),
            track("", 1, [2.0, 0.0, 0.0], None, &[]),
            track("Nothing", 2, [3.0, 0.0, 0.0], None, &[]),
        ],
    );
    let mut pose = pose(vec![bone("Arm", -1, AT_REST), bone("Leg", -1, AT_REST), bone("Tail", -1, AT_REST)]);
    AnimationState::new(&clip, &pose, false, 1.0, 0.0).pose(&clip, &mut pose);
    let places: Vec<[f64; 3]> = pose.bones().iter().map(|bone| bone.place()).collect();
    assert_eq!(places, vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 0.0]]);
}

#[test]
fn a_track_without_turns_holds_its_one_turn() {
    let clip = animation(2, 30.0, &[track("Arm", 0, [0.0; 3], Some([0, 0, 5, 5]), &[])]);
    let mut pose = pose(vec![bone("Arm", -1, AT_REST)]);
    AnimationState::new(&clip, &pose, false, 1.0, 0.0).pose(&clip, &mut pose);
    close(pose.bones()[0].turn, [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()]);
}

#[test]
fn at_rest_again_a_bone_hidden_at_rest_shows_once_an_animation_leaves_it_be() {
    let hidden = Bone { visible: false, ..bone("Laser", -1, AT_REST) };
    let mut pose = pose(vec![bone("Arm", -1, AT_REST), hidden]);
    let clip = animation(1, 30.0, &[track("Arm", 0, [4.0, 0.0, 0.0], None, &[])]);
    AnimationState::new(&clip, &pose, false, 1.0, 0.0).pose(&clip, &mut pose);
    assert_eq!(pose.bones()[0].place(), [4.0, 0.0, 0.0]);
    pose.rest();
    assert_eq!(pose.bones()[0].place(), [0.0, 0.0, 0.0]);
    assert!(!pose.bones()[1].visible);
    assert!(pose.bones()[1].hidden_by_animation);
    // As the reference does: rest marks it hidden by an animation, so the next track for it without bits shows it.
    let shows = animation(1, 30.0, &[track("Laser", 1, [0.0; 3], None, &[])]);
    AnimationState::new(&shows, &pose, false, 1.0, 0.0).pose(&shows, &mut pose);
    assert!(pose.bones()[1].visible);
}
