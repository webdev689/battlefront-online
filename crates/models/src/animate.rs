//! An animation playing on a model's bones (`AnimState` in the reference's `ala.js`): a moment in it, moved on by the
//! game's time, and the bones posed at that moment from the two frames it lies between.

use crate::ala::{Animation, Track};
use crate::pose::{Pose, PosedBone};
use crate::three::{normalize, slerp};

#[derive(Debug, Clone, PartialEq)]
pub struct AnimationState {
    pub looping: bool,
    /// How many seconds of it a second of the game plays.
    pub speed: f64,
    /// Seconds into it.
    pub time: f64,
    /// Played to its end, when not looping.
    pub done: bool,
    /// Each track's place among the animation's and the bone it moves.
    bound: Vec<(usize, usize)>,
}

impl AnimationState {
    /// An animation ready to play on a model's bones, `time` seconds in. A track moves the bone at its place when
    /// that bone has its name, else the last bone of its name in any case, else, for a track with no name, the bone
    /// at its place; a track with none of these moves nothing.
    pub fn new(animation: &Animation, pose: &Pose, looping: bool, speed: f64, time: f64) -> AnimationState {
        let bound = animation
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(track_at, track)| Some((track_at, bound_bone(track, pose)?)))
            .collect();
        AnimationState { looping, speed, time, done: false, bound }
    }

    /// Plays from a fraction of the way through, 0 to just short of 1, and poses the bones there.
    pub fn seek(&mut self, animation: &Animation, pose: &mut Pose, fraction: f64) {
        self.done = false;
        self.time = js::max(0.0, js::min(0.9999, fraction)) * animation.duration();
        self.step(animation, pose, 0.0);
    }

    /// Moves on `seconds` and poses the bones; whether it still plays.
    pub fn step(&mut self, animation: &Animation, pose: &mut Pose, seconds: f64) -> bool {
        if self.done {
            return false;
        }
        self.advance(animation, seconds);
        self.pose(animation, pose);
        !self.done
    }

    /// Moves on `seconds` without posing; whether it still plays. Looping, it comes round again; else it stops just
    /// short of its end.
    pub fn advance(&mut self, animation: &Animation, seconds: f64) -> bool {
        if self.done {
            return false;
        }
        self.time += seconds * self.speed;
        let end = if self.looping { animation.loop_time() } else { animation.duration() };
        if self.time >= end {
            if self.looping {
                self.time %= end;
            } else {
                self.time = animation.duration() - 1e-4;
                self.done = true;
            }
        }
        !self.done
    }

    /// Poses the bones at its moment: each between its two frames, then every bone's matrix.
    pub fn pose(&self, animation: &Animation, pose: &mut Pose) {
        let frame = js::max(0.0, self.time * f64::from(animation.fps));
        let keys = frame_keys(animation, frame, self.looping);
        let (first, second) = (keys.map(|keys| keys.0), keys.map(|keys| keys.1));
        let between = frame - frame.floor();
        for &(track_at, bone_at) in &self.bound {
            let track = &animation.tracks[track_at];
            let bone = &mut pose.bones_mut()[bone_at];
            bone.position = match animation.positions_of(track) {
                Some((values, stride, at)) => [0, 1, 2].map(|part| {
                    let (from, to) = (read(values, first, stride, at + part), read(values, second, stride, at + part));
                    f64::from(track.offset[part]) + f64::from(track.scale[part]) * (from + (to - from) * between)
                }),
                None => track.offset.map(f64::from),
            };
            if let Some((values, stride, at)) = animation.turns_of(track) {
                let turn = |key: Option<u32>| normalize([0, 1, 2, 3].map(|part| read(values, key, stride, at + part)));
                bone.turn = slerp(turn(first), turn(second), between);
            } else if let Some(held) = &track.default_turn {
                let part = |at: usize| held.get(at).map_or(f64::NAN, |&value| f64::from(value));
                bone.turn = normalize([part(0), part(1), part(2), part(3)]);
            }
            show(bone, track, first.unwrap_or(0));
        }
        pose.update();
    }
}

/// The bone a track moves (`bound` in `AnimState`'s constructor).
fn bound_bone(track: &Track, pose: &Pose) -> Option<usize> {
    let at = track.index.and_then(|index| usize::try_from(index).ok()).filter(|&at| at < pose.bones().len());
    if let Some(at) = at.filter(|&at| pose.bones()[at].name() == track.name) {
        return Some(at);
    }
    pose.named(&track.name.to_uppercase()).or(at.filter(|_| track.name.is_empty()))
}

/// The two frames a moment lies between, as `frameKeys` gives them; none where the reference's are not a number,
/// which reads every value as not a number and the first byte of visibility.
fn frame_keys(animation: &Animation, frame: f64, looping: bool) -> Option<(u32, u32)> {
    let unknown = frame.is_nan() || (looping && frame.is_infinite());
    if unknown { None } else { Some(animation.frame_keys(frame, looping)) }
}

/// A frame's value, not a number past the values, as a typed array reads it.
fn read<T: Copy + Into<f64>>(values: &[T], key: Option<u32>, stride: usize, at: usize) -> f64 {
    let place = key.and_then(|key| usize::try_from(key).ok()?.checked_mul(stride)?.checked_add(at));
    place.and_then(|place| values.get(place)).map_or(f64::NAN, |&value| value.into())
}

/// Shows or hides a bone by a track's bit for a frame; with no bits, a bone an animation hid shows as it did before.
fn show(bone: &mut PosedBone, track: &Track, frame: u32) {
    match &track.visibility {
        Some(bits) => {
            if !bone.hidden_by_animation {
                bone.shown_before_animation = Some(bone.visible);
            }
            // The frame is taken as a 32-bit whole number, as JavaScript's shift takes it.
            let byte = usize::try_from((frame as i32) >> 3).ok().and_then(|at| bits.get(at)).copied().unwrap_or(0);
            bone.visible = (byte >> (frame & 7)) & 1 == 1;
            bone.hidden_by_animation = !bone.visible;
        }
        None if bone.hidden_by_animation => {
            bone.visible = bone.shown_before_animation.unwrap_or(true);
            bone.hidden_by_animation = false;
        }
        None => {}
    }
}
