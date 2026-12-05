//! Particle systems in ALO files, read as the reference reads them (`parseParticles` in `particles.js`), and how far
//! a system's particles may reach (`particleReach`). The numbers are JavaScript's, each sum in the reference's order,
//! with its `Math.hypot`, `Math.min`, `Math.max` and `sort` from [`js`] and the cosine from `libm`.

use crate::chunks::{Error, Reader};
use crate::emitter::parse_emitter;

/// The values a track is baked into over a particle's life (`SAMPLES`).
pub const SAMPLES: usize = 32;
/// A burst effect that ends within this many seconds is short (`SHORT_EFFECT_SECONDS`).
pub(crate) const SHORT_EFFECT_SECONDS: f64 = 5.0;
/// What each of the seven tracks holds where a file gives none; the first four are read as bytes.
pub(crate) const TRACK_DEFAULTS: [f64; 7] = [255.0, 255.0, 255.0, 255.0, 5.0, 2.0, 0.0];
/// The track of a particle's size, which its reach takes the largest of.
const SIZE_TRACK: usize = 4;
/// The farthest any system is taken to reach.
const MOST_REACH: f64 = 50_000.0;

/// An effect's emitters, as `parseParticles` gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleSystem {
    pub name: String,
    /// Whether particles stay where they are when the effect moves on.
    pub leave: bool,
    /// Every emitter in the file, in order, those [`ParticleSystem::listed`] leaves out among them, as a trail may
    /// be one of those.
    pub emitters: Vec<Emitter>,
}

/// Where particles start, or which way and how fast they go (`parseGroup`): a kind, then the shape each kind reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Group {
    pub kind: u32,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub cube: f64,
    pub sphere_radius: f64,
    pub sphere_edge: bool,
    pub cylinder_radius: f64,
    pub cylinder_edge: bool,
    pub cylinder_height: f64,
    pub point: [f64; 3],
}

/// One emitter (`parseEmitter`), with what the reference works out from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    pub name: String,
    pub texture: String,
    pub blend: u32,
    pub burst: bool,
    pub object_space: bool,
    pub radial_speed: f64,
    pub acceleration: [f64; 3],
    pub radial_acceleration: f64,
    pub gravity: f64,
    pub lifetime: f64,
    pub textures: u32,
    pub random_scale: f64,
    pub random_life: f64,
    pub index: u32,
    pub random_rotation: f64,
    pub random_rotation_direction: bool,
    pub delay: f64,
    pub burst_delay: f64,
    pub per_burst: u32,
    pub bursts: u32,
    pub per_second: u32,
    pub random_colour: [f64; 4],
    pub grey_random: bool,
    pub world_oriented: bool,
    pub skip_time: f64,
    pub emit_mode: u32,
    pub heat: bool,
    pub weather: bool,
    pub weather_cube: f64,
    pub weather_fade_start: f64,
    pub weather_fade_length: f64,
    pub weather_offset: f64,
    pub stretch: bool,
    pub stretch_factor: f64,
    pub wind: bool,
    pub wind_disturb: bool,
    pub no_depth: bool,
    pub static_rotation: bool,
    pub inherit: bool,
    pub inherit_fraction: f64,
    /// The index of the emitter started where a particle dies, or below 0 for none.
    pub link_death: i32,
    /// The index of the emitter a particle trails, or below 0 for none.
    pub link_life: i32,
    pub velocity: Group,
    pub position: Group,
    /// Seven tracks over a particle's life, each baked into [`SAMPLES`] values.
    pub tracks: [[f32; SAMPLES]; 7],
    /// Started only by another emitter, as its trail or where its particles die.
    pub slave: bool,
    /// The emitter this one's particles trail, its place in [`ParticleSystem::emitters`].
    pub trail: Option<usize>,
    pub max_speed: f64,
    /// Textures across a side of the texture's grid.
    pub grid: u32,
    /// Seconds between bursts, or between particles.
    pub interval: f64,
    pub short_effect: bool,
}

impl ParticleSystem {
    /// The emitters the effect shows: those not for weather, or all where every one is.
    pub fn listed(&self) -> impl Iterator<Item = &Emitter> {
        let all_weather = self.emitters.iter().all(|emitter| emitter.weather);
        self.emitters.iter().filter(move |emitter| all_weather || !emitter.weather)
    }

    /// How far from the effect its particles may reach (`particleReach`): for each listed emitter, where it starts,
    /// how far its speed and pushes carry it over its longest life, and its largest size.
    pub fn reach(&self) -> f64 {
        let mut reach = 0.0;
        for emitter in self.listed() {
            let life = emitter.lifetime * (1.0 + emitter.random_life.abs());
            let speed = emitter.velocity.reach() + emitter.radial_speed.abs();
            let push = js::hypot(&emitter.acceleration) + emitter.radial_acceleration.abs() + emitter.gravity.abs();
            let largest = emitter.tracks[SIZE_TRACK]
                .iter()
                .fold(f64::NEG_INFINITY, |largest, &size| js::max(largest, f64::from(size)));
            let size = largest * (1.0 + emitter.random_scale.abs()) * 0.5;
            reach = js::max(reach, emitter.position.reach() + speed * life + 0.5 * push * life * life + size);
        }
        js::min(reach, MOST_REACH)
    }
}

impl Group {
    /// The fastest a particle the group sets going may start (`groupSpeed`).
    pub fn speed(&self) -> f64 {
        match self.kind {
            1 => {
                let larger = |axis: usize| {
                    let (low, high) = (self.min[axis].abs(), self.max[axis].abs());
                    if low <= high { high } else { low }
                };
                js::hypot(&[larger(0), larger(1), larger(2)])
            }
            2 => (3.0 * self.cube * self.cube).sqrt(),
            3 => self.sphere_radius,
            4 | 5 => js::hypot(&[self.cylinder_height, self.cylinder_radius]),
            _ => js::hypot(&self.point),
        }
    }

    /// How far from the emitter the group reaches (`groupReach`).
    fn reach(&self) -> f64 {
        match self.kind {
            1 => {
                js::hypot(&std::array::from_fn::<f64, 3, _>(|axis| js::max(self.min[axis].abs(), self.max[axis].abs())))
            }
            2 => self.cube.abs() * 3.0_f64.sqrt(),
            3 => self.sphere_radius.abs(),
            4 => js::hypot(&[self.cylinder_radius, self.cylinder_height]),
            _ => js::hypot(&self.point),
        }
    }
}

/// An ALO file's particle system: none where it has no emitter.
///
/// # Errors
///
/// Where a value the reference reads runs past the end of the file, as the reference then reads none.
pub fn parse_particles(bytes: &[u8]) -> Result<Option<ParticleSystem>, Error> {
    let reader = Reader::new(bytes);
    let (mut name, mut leave, mut emitters) = (String::new(), true, Vec::new());
    for system in reader.top().iter().filter(|chunk| chunk.kind == 0x900) {
        for part in reader.chunks(system.start, system.end) {
            match part.kind {
                0 => name = reader.text(part.start, part.end)?,
                2 if part.end > part.start => leave = reader.u8(part.start)? != 0,
                0x800 => {
                    for chunk in reader.chunks(part.start, part.end).iter().filter(|chunk| chunk.kind == 0x700) {
                        emitters.push(parse_emitter(&reader, chunk)?);
                    }
                }
                _ => {}
            }
        }
    }
    link(&mut emitters);
    Ok((!emitters.is_empty()).then_some(ParticleSystem { name, leave, emitters }))
}

/// Each emitter's trail, and those started only by others marked so; an index names the last emitter with it.
fn link(emitters: &mut [Emitter]) {
    let find = |emitters: &[Emitter], index: i32| {
        let index = u32::try_from(index).ok()?;
        emitters.iter().rposition(|emitter| emitter.index == index)
    };
    for place in 0..emitters.len() {
        let trail = find(emitters, emitters[place].link_life);
        emitters[place].trail = trail;
        let death = find(emitters, emitters[place].link_death);
        for started in [trail, death].into_iter().flatten() {
            emitters[started].slave = true;
        }
    }
}
