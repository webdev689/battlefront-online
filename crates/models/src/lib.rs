//! The game's models and animations, read as the reference reads them: ALO models ([`parse_alo`]) and ALA
//! animations ([`parse_ala`]), over the chunk layout they share ([`chunks`]); the collision meshes and boxes the
//! rules test shots against ([`collision_mesh`]); a model's box and radius ([`model_bounds`]); models posed by their
//! animations without drawing them ([`Pose`], [`AnimationState`]); and the particle systems of effects
//! ([`parse_particles`]).

mod ala;
mod alo;
mod animate;
mod bounds;
pub mod chunks;
mod collision;
mod emitter;
mod files;
mod geometry;
mod kinds;
mod particles;
mod pose;
mod rig;
#[cfg(test)]
mod tests;
pub mod three;

pub use ala::{Animation, Frames, Track, animation_name, parse_ala};
pub use alo::{Bone, Keep, Material, Mesh, Model, Param, Proxy, SubMesh, parse_alo};
pub use animate::AnimationState;
pub use bounds::{ModelBounds, model_bounds};
pub use chunks::Error;
pub use collision::{
    BrokenSkeleton, Collision, Node, collision_box, collision_half_extents, collision_mesh, shape_mesh,
    visible_half_extents,
};
pub use files::{load_animation, load_model, model_paths};
pub use geometry::{Geometry, Vertices};
pub use kinds::{ANIMATION_KINDS, animation_kinds};
pub use particles::{Emitter, Group, ParticleSystem, SAMPLES, parse_particles};
pub use pose::{Pose, PosedBone};
