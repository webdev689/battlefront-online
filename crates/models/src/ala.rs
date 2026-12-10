//! ALA, the game's animations (`parseALA`, `frameKeys`, `loopTime` and `animName` in the reference's `ala.js`): for
//! each bone a track of positions, turns and visibility, frame by frame.
//!
//! Positions are 16-bit steps from an offset by a scale; turns are quaternions of 16-bit parts. A track keeps its own
//! frames, or reads its column of a block every track shares, or holds one pose throughout.

use crate::chunks::{Chunk, Error, Reader};

const ANIMATION: u32 = 0x1000;
const INFO: u32 = 0x1001;
const TRACK: u32 = 0x1002;
const TRACK_INFO: u32 = 0x1003;
const TRACK_POSITIONS: u32 = 0x1004;
const TRACK_TURNS: u32 = 0x1006;
const TRACK_VISIBILITY: u32 = 0x1007;
const SHARED_TURNS: u32 = 0x1009;
const SHARED_POSITIONS: u32 = 0x100a;

#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    /// At least 1.
    pub frames: u32,
    /// Frames a second; 30 where the file gives none.
    pub fps: f32,
    pub tracks: Vec<Track>,
    shared_turns: Vec<i16>,
    shared_positions: Vec<u16>,
}

/// Frames read from a track's own data or from the block every track shares, `stride` values a frame from `at`.
#[derive(Debug, Clone, PartialEq)]
pub enum Frames<T> {
    Own(Vec<T>),
    Shared { stride: usize, at: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub name: String,
    /// The bone it moves, by place; used when the names do not match.
    pub index: Option<u32>,
    pub offset: [f32; 3],
    pub scale: [f32; 3],
    pub positions: Option<Frames<u16>>,
    pub turns: Option<Frames<i16>>,
    /// The turn it holds when it has no frames of turns: up to four parts.
    pub default_turn: Option<Vec<i16>>,
    /// A bit a frame, set where the bone shows.
    pub visibility: Option<Vec<u8>>,
}

impl Animation {
    /// How long it plays once, in seconds.
    pub fn duration(&self) -> f64 {
        f64::from(self.frames) / f64::from(self.fps)
    }

    /// How long one round of it takes looping: its last frame is its first again.
    pub fn loop_time(&self) -> f64 {
        f64::from(self.frames.saturating_sub(1).max(1)) / f64::from(self.fps)
    }

    /// The two frames a moment `frame` (in frames, fractional) lies between.
    pub fn frame_keys(&self, frame: f64, looping: bool) -> (u32, u32) {
        if looping {
            let count = self.frames.saturating_sub(1).max(1);
            // The reference floors the remainder; a frame is never negative here.
            let first = (frame % f64::from(count)).floor() as u32;
            return (first, (first + 1) % count);
        }
        let last = self.frames.saturating_sub(2);
        // A moment not a number takes the last frame.
        let (floor, last_frame) = (frame.floor(), f64::from(last));
        let first = (if floor < last_frame { floor } else { last_frame }) as u32;
        (first, (first + 1).min(last))
    }

    /// A track's frames of positions, `stride` values a frame from `at`.
    pub fn positions_of<'a>(&'a self, track: &'a Track) -> Option<(&'a [u16], usize, usize)> {
        match track.positions.as_ref()? {
            Frames::Own(values) => Some((values, 3, 0)),
            Frames::Shared { stride, at } => Some((&self.shared_positions, *stride, *at)),
        }
    }

    /// A track's frames of turns, `stride` values a frame from `at`.
    pub fn turns_of<'a>(&'a self, track: &'a Track) -> Option<(&'a [i16], usize, usize)> {
        match track.turns.as_ref()? {
            Frames::Own(values) => Some((values, 4, 0)),
            Frames::Shared { stride, at } => Some((&self.shared_turns, *stride, *at)),
        }
    }
}

/// What a track's info says before its frames are matched to their data.
struct Read {
    track: Track,
    positions_at: i16,
    turns_at: i16,
    own_positions: Option<Vec<u16>>,
    own_turns: Option<Vec<i16>>,
}

pub fn parse_ala(bytes: &[u8]) -> Result<Animation, Error> {
    let reader = Reader::new(bytes);
    let mut animation =
        Animation { frames: 1, fps: 30.0, tracks: Vec::new(), shared_turns: Vec::new(), shared_positions: Vec::new() };
    let (mut turns_block, mut positions_block) = (0, 0);
    let (mut shared_turns, mut shared_positions) = (None, None);
    let mut read = Vec::new();
    for top in reader.top().iter().filter(|chunk| chunk.kind == ANIMATION) {
        for chunk in reader.chunks(top.start, top.end) {
            match chunk.kind {
                INFO => {
                    for mini in reader.minis(&chunk) {
                        match mini.kind {
                            1 => animation.frames = reader.u32(mini.start)?.max(1),
                            2 => {
                                let fps = reader.f32(mini.start)?;
                                // No rate, or not a number, is 30.
                                animation.fps = if fps == 0.0 || fps.is_nan() { 30.0 } else { fps };
                            }
                            11 => turns_block = reader.u32(mini.start)? as usize,
                            12 => positions_block = reader.u32(mini.start)? as usize,
                            _ => {}
                        }
                    }
                }
                TRACK => read.push(read_track(&reader, &chunk)?),
                SHARED_TURNS => shared_turns = Some(reader.i16s(&chunk)?),
                SHARED_POSITIONS => shared_positions = Some(reader.u16s(&chunk)?),
                _ => {}
            }
        }
    }
    let frames = animation.frames as usize;
    for Read { mut track, positions_at, turns_at, own_positions, own_turns } in read {
        track.positions = match own_positions {
            Some(own) => Some(Frames::Own(own)),
            None if shared_positions.is_some() && positions_at >= 0 && positions_block != 0 => {
                Some(Frames::Shared { stride: positions_block, at: positions_at as usize })
            }
            None => None,
        };
        track.turns = match own_turns {
            Some(own) if own.len() >= frames.saturating_mul(4) => Some(Frames::Own(own)),
            Some(own) => {
                // Too few frames: the first turn is held throughout.
                track.default_turn = Some(own.iter().take(4).copied().collect());
                None
            }
            None if shared_turns.is_some() && turns_at >= 0 && turns_block != 0 => {
                Some(Frames::Shared { stride: turns_block, at: turns_at as usize })
            }
            None => None,
        };
        animation.tracks.push(track);
    }
    animation.shared_turns = shared_turns.unwrap_or_default();
    animation.shared_positions = shared_positions.unwrap_or_default();
    Ok(animation)
}

fn read_track(reader: &Reader<'_>, chunk: &Chunk) -> Result<Read, Error> {
    let track = Track {
        name: String::new(),
        index: None,
        offset: [0.0; 3],
        scale: [0.0; 3],
        positions: None,
        turns: None,
        default_turn: None,
        visibility: None,
    };
    let mut read = Read { track, positions_at: -1, turns_at: -1, own_positions: None, own_turns: None };
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            TRACK_INFO => {
                for mini in reader.minis(&part) {
                    match mini.kind {
                        4 => read.track.name = reader.text(mini.start, mini.start + mini.size)?,
                        5 => read.track.index = Some(reader.u32(mini.start)?),
                        6 => read.track.offset = reader.floats(mini.start)?,
                        7 => read.track.scale = reader.floats(mini.start)?,
                        14 => read.positions_at = reader.i16(mini.start)?,
                        16 => read.turns_at = reader.i16(mini.start)?,
                        17 => {
                            let parts = (0..4).map(|part| reader.i16(mini.start + part * 2));
                            read.track.default_turn = Some(parts.collect::<Result<_, _>>()?);
                        }
                        _ => {}
                    }
                }
            }
            TRACK_POSITIONS => read.own_positions = Some(reader.u16s(&part)?),
            TRACK_TURNS => read.own_turns = Some(reader.i16s(&part)?),
            TRACK_VISIBILITY => read.track.visibility = Some(reader.slice(part.start, part.end)?.to_vec()),
            _ => {}
        }
    }
    Ok(read)
}

/// The file of a model's animation of a kind: `TIE_FIGHTER_IDLE_00.ALA` for `tie_fighter.alo`, `IDLE` and 0.
pub fn animation_name(model: &str, kind: &str, number: u32) -> String {
    let cut = model.len().saturating_sub(4);
    let stem = match (model.get(..cut), model.get(cut..)) {
        (Some(stem), Some(ending)) if ending.eq_ignore_ascii_case(".alo") => stem,
        _ => model,
    };
    format!("{}_{kind}_{number:02}.ALA", stem.to_uppercase())
}
