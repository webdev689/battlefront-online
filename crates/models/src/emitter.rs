//! One emitter of a particle system read as the reference reads it (`parseEmitter`, `parseGroup` and `bakeTrack` in
//! `particles.js`): its settings in mini chunks, where its particles start and how they go, and its tracks baked.

use std::f64::consts::PI;

use crate::chunks::{Chunk, Error, Mini, Reader};
use crate::particles::{Emitter, Group, SAMPLES, SHORT_EFFECT_SECONDS, TRACK_DEFAULTS};

impl Default for Emitter {
    /// What an emitter is where its file says nothing, as the reference starts one.
    fn default() -> Self {
        Self {
            name: String::new(),
            texture: "p_particle_master.tga".into(),
            blend: 1,
            burst: false,
            object_space: false,
            radial_speed: 0.0,
            acceleration: [0.0; 3],
            radial_acceleration: 0.0,
            gravity: 0.0,
            lifetime: 2.0,
            textures: 64,
            random_scale: 0.0,
            random_life: 0.0,
            index: 0,
            random_rotation: 0.0,
            random_rotation_direction: true,
            delay: 0.0,
            burst_delay: 1.0,
            per_burst: 10,
            bursts: 1,
            per_second: 5,
            random_colour: [0.0; 4],
            grey_random: false,
            world_oriented: false,
            skip_time: 0.0,
            emit_mode: 0,
            heat: false,
            weather: false,
            weather_cube: 500.0,
            weather_fade_start: 50.0,
            weather_fade_length: 100.0,
            weather_offset: 0.0,
            stretch: false,
            stretch_factor: 50.0,
            wind: false,
            wind_disturb: false,
            no_depth: false,
            static_rotation: false,
            inherit: false,
            inherit_fraction: 1.0,
            link_death: -1,
            link_life: -1,
            velocity: Group::default(),
            position: Group::default(),
            tracks: [[0.0; SAMPLES]; 7],
            slave: false,
            trail: None,
            max_speed: 0.0,
            grid: 0,
            interval: 0.0,
            short_effect: false,
        }
    }
}

/// An emitter from its chunk; its trail and whether others start it are for the system to say.
pub(crate) fn parse_emitter(reader: &Reader<'_>, chunk: &Chunk) -> Result<Emitter, Error> {
    let mut emitter = Emitter::default();
    let mut tracks: [Option<[f32; SAMPLES]>; 7] = [None; 7];
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            0x03 => {
                let path = reader.text(part.start, part.end)?;
                let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
                if !file.is_empty() {
                    emitter.texture = file.into();
                }
            }
            0x16 => emitter.name = reader.text(part.start, part.end)?,
            0x02 => {
                for mini in reader.minis(&part) {
                    setting(reader, &mini, &mut emitter)?;
                }
            }
            0x29 => {
                let chunks = reader.chunks(part.start, part.end);
                let groups = chunks.iter().filter(|group| group.kind == 0x1100);
                let groups = groups.map(|group| parse_group(reader, group)).collect::<Result<Vec<_>, _>>()?;
                if let Some(&velocity) = groups.first() {
                    emitter.velocity = velocity;
                }
                if let Some(&position) = groups.get(2) {
                    emitter.position = position;
                }
            }
            0x01 => {
                let parts = reader.chunks(part.start, part.end);
                for (track, pair) in parts.chunks_exact(2).take(7).enumerate() {
                    tracks[track] = Some(parse_track(reader, track, &pair[0], &pair[1])?);
                }
            }
            0x36 => {
                for mini in reader.minis(&part) {
                    match mini.kind {
                        0x37 => emitter.link_death = reader.i32(mini.start)?,
                        0x39 => emitter.link_life = reader.i32(mini.start)?,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    for (track, baked) in tracks.into_iter().enumerate() {
        emitter.tracks[track] = baked.unwrap_or([TRACK_DEFAULTS[track] as f32; SAMPLES]);
    }
    settle(&mut emitter);
    Ok(emitter)
}

/// One setting of the emitter from a mini chunk; a kind the reference does not know is passed over.
fn setting(reader: &Reader<'_>, mini: &Mini, emitter: &mut Emitter) -> Result<(), Error> {
    let at = mini.start;
    let float = || reader.f32(at).map(f64::from);
    let flag = || reader.u8(at).map(|byte| byte != 0);
    let floats = |count: usize| (0..count).map(|place| reader.f32(at + place * 4).map(f64::from));
    match mini.kind {
        0x04 => emitter.blend = reader.u32(at)?,
        0x07 => emitter.burst = flag()?,
        0x08 => emitter.object_space = flag()?,
        0x09 => emitter.radial_speed = float()?,
        0x0a => emitter.acceleration = vector(floats(3))?,
        0x0b => emitter.radial_acceleration = float()?,
        0x0c => emitter.gravity = float()?,
        0x0f => emitter.lifetime = float()?,
        0x10 => emitter.textures = reader.u32(at)?,
        0x12 => emitter.random_scale = float()?,
        0x13 => emitter.random_life = float()?,
        0x14 => emitter.index = reader.u32(at)?,
        0x17 => emitter.random_rotation = js::min(1.0, js::max(0.0, float()?)),
        0x23 => emitter.random_rotation_direction = flag()?,
        0x24 => emitter.delay = float()?,
        0x25 => emitter.burst_delay = float()?,
        0x26 => emitter.per_burst = reader.u32(at)?,
        0x27 => emitter.bursts = reader.u32(at)?,
        0x28 => emitter.inherit_fraction = float()?,
        0x2a => emitter.per_second = reader.u32(at)?,
        0x2c => emitter.random_colour = vector(floats(4))?,
        0x2d => emitter.grey_random = flag()?,
        0x2e => emitter.world_oriented = flag()?,
        0x31 => emitter.wind = flag()?,
        0x33 => emitter.skip_time = float()?,
        0x34 => emitter.emit_mode = reader.u32(at)?,
        0x3b => emitter.heat = flag()?,
        0x3d => emitter.weather = flag()?,
        0x3e => emitter.weather_cube = float()?,
        0x3f => emitter.weather_fade_start = float()?,
        0x40 => emitter.weather_fade_length = float()?,
        0x41 => emitter.stretch = flag()?,
        0x42 => emitter.stretch_factor = float()?,
        0x43 => emitter.inherit = flag()?,
        0x44 => emitter.wind_disturb = flag()?,
        0x46 => emitter.no_depth = flag()?,
        0x47 => emitter.weather_offset = float()?,
        0x48 => emitter.static_rotation = flag()?,
        _ => {}
    }
    Ok(())
}

fn vector<const N: usize>(mut floats: impl Iterator<Item = Result<f64, Error>>) -> Result<[f64; N], Error> {
    let mut vector = [0.0; N];
    for value in &mut vector {
        *value = floats.next().unwrap_or(Ok(0.0))?;
    }
    Ok(vector)
}

/// What the reference works out once an emitter is read: weather falls in a cube, unpushed; and its speed, grid,
/// interval and whether it ends soon.
fn settle(emitter: &mut Emitter) {
    if emitter.weather {
        emitter.position = Group { kind: 2, cube: emitter.weather_cube * 0.5, ..Group::default() };
        (emitter.acceleration, emitter.gravity, emitter.radial_acceleration) = ([0.0; 3], 0.0, 0.0);
        (emitter.burst, emitter.inherit) = (false, false);
    }
    emitter.max_speed = if emitter.inherit {
        1000.0
    } else {
        js::hypot(&emitter.acceleration) + emitter.velocity.speed() + emitter.gravity
    };
    emitter.grid = js::max(1.0, f64::from(emitter.textures).sqrt().floor()) as u32;
    emitter.interval = if emitter.burst {
        js::max(0.001, emitter.burst_delay)
    } else {
        1.0 / js::max(1.0, f64::from(emitter.per_second))
    };
    emitter.short_effect = emitter.burst
        && emitter.bursts > 0
        && emitter.delay + f64::from(emitter.bursts) * emitter.burst_delay <= SHORT_EFFECT_SECONDS;
}

/// A group's first shape (`parseGroup`), or none of kind 0 at the emitter where it has none.
fn parse_group(reader: &Reader<'_>, chunk: &Chunk) -> Result<Group, Error> {
    let Some(shape) = reader.chunks(chunk.start, chunk.end).into_iter().find(|shape| shape.kind == 0x1101) else {
        return Ok(Group::default());
    };
    let at = shape.start;
    let float = |place: usize| reader.f32(at + place * 4).map(f64::from);
    Ok(Group {
        kind: reader.u32(at)?,
        min: [float(1)?, float(2)?, float(3)?],
        max: [float(4)?, float(5)?, float(6)?],
        cube: float(7)?,
        sphere_radius: float(8)?,
        sphere_edge: reader.u8(at + 36)? != 0,
        cylinder_radius: float(10)?,
        cylinder_edge: reader.u8(at + 44)? != 0,
        cylinder_height: float(12)?,
        point: [float(13)?, float(14)?, float(15)?],
    })
}

/// A track from its pair of chunks: its first and last values and how to go between them, then its keys, each a
/// time and a value. The first four tracks hold bytes; the sixth steps unless told otherwise.
fn parse_track(reader: &Reader<'_>, track: usize, ends: &Chunk, keys: &Chunk) -> Result<[f32; SAMPLES], Error> {
    let read = |at: usize| {
        if track < 4 { reader.u8(at).map(f64::from) } else { reader.f32(at).map(f64::from) }
    };
    let (mut start, mut end) = (TRACK_DEFAULTS[track], TRACK_DEFAULTS[track]);
    let mut interpolation = if track == 5 { 2 } else { 0 };
    for mini in reader.minis(ends) {
        match mini.kind {
            2 => start = read(mini.start)?,
            3 => end = read(mini.start)?,
            4 => interpolation = reader.u32(mini.start)?,
            _ => {}
        }
    }
    let mut points = Vec::new();
    for mini in reader.minis(keys).iter().filter(|mini| mini.kind == 5 && mini.size == 8) {
        points.push([f64::from(reader.f32(mini.start + 4)?), read(mini.start)?]);
    }
    Ok(bake(start, end, interpolation, points))
}

/// A track's value at each of [`SAMPLES`] times over a life (`bakeTrack`): between the keys around it, in a line,
/// along a cosine (1) or held (2), each kept as a 32-bit float as the reference's table keeps it.
fn bake(start: f64, end: f64, interpolation: u32, mut keys: Vec<[f64; 2]>) -> [f32; SAMPLES] {
    js::sort_by(&mut keys, |first, second| first[0] - second[0]);
    let mut points = Vec::with_capacity(keys.len() + 2);
    points.push([0.0, start]);
    points.extend(keys);
    points.push([1.0, end]);
    let mut table = [0.0; SAMPLES];
    for (sample, value) in table.iter_mut().enumerate() {
        let time = sample as f64 / SAMPLES as f64;
        let mut at = 0;
        while at < points.len() - 2 && time >= points[at + 1][0] {
            at += 1;
        }
        let ([before_time, before], [after_time, after]) = (points[at], points[at + 1]);
        let mut along = if after_time > before_time {
            js::min(1.0, js::max(0.0, (time - before_time) / (after_time - before_time)))
        } else {
            0.0
        };
        if interpolation == 2 {
            along = 0.0;
        } else if interpolation == 1 {
            along = (1.0 - libm::cos(PI * along)) / 2.0;
        }
        *value = (before + (after - before) * along) as f32;
    }
    table
}
