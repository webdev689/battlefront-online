//! The game's models and animations, read as the reference reads them: ALO models ([`parse_alo`]) and ALA
//! animations ([`parse_ala`]), over the chunk layout they share ([`chunks`]), and the collision meshes and boxes the
//! rules test shots against ([`collision_mesh`]).

mod ala;
mod alo;
pub mod chunks;
mod collision;
mod files;
mod geometry;
mod kinds;
#[cfg(test)]
mod tests;

pub use ala::{Animation, Frames, Track, animation_name, parse_ala};
pub use alo::{Bone, Keep, Material, Mesh, Model, Param, Proxy, SubMesh, parse_alo};
pub use chunks::Error;
pub use collision::{
    BrokenSkeleton, Collision, Node, collision_box, collision_half_extents, collision_mesh, shape_mesh,
    visible_half_extents,
};
pub use files::{load_animation, load_model, model_paths};
pub use geometry::{Geometry, Vertices};
pub use kinds::{ANIMATION_KINDS, animation_kinds};
