//! The box around a model and its radius, as `buildModel` makes them for a model built headless (the reference's
//! `model.js`): what sizes a space unit, its hit shape and its formation's spacing.
//!
//! The box is around each sub-mesh that is drawn, shown and solid, placed by its bone at rest: of each chain of
//! levels of detail, the one with the most triangles; no alternate but the first.

use crate::alo::{Mesh, Model, SubMesh};
use crate::collision::BrokenSkeleton;
use crate::pose::Pose;
use crate::three::{IDENTITY, Matrix};

/// A model's box, its lowest and highest corners against its root, and its radius: half the box's larger width
/// across x and y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelBounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub radius: f64,
}

/// A box as three.js's `Box3` keeps it: empty while any lowest corner lies above its highest.
#[derive(Clone, Copy)]
struct Box3 {
    min: [f64; 3],
    max: [f64; 3],
}

impl Box3 {
    const EMPTY: Box3 = Box3 { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };

    fn is_empty(&self) -> bool {
        (0..3).any(|axis| self.max[axis] < self.min[axis])
    }

    /// The box around this one and another (`Box3.union`); a point is a box of one.
    fn take(&mut self, lowest: [f64; 3], highest: [f64; 3]) {
        for axis in 0..3 {
            self.min[axis] = js::min(self.min[axis], lowest[axis]);
            self.max[axis] = js::max(self.max[axis], highest[axis]);
        }
    }

    /// The box around this one's eight corners, each placed by a matrix (`Box3.applyMatrix4`).
    fn placed(&self, matrix: &Matrix) -> Box3 {
        if self.is_empty() {
            return *self;
        }
        let mut placed = Box3::EMPTY;
        for corner in 0..8 {
            let pick = |axis: usize| if corner >> (2 - axis) & 1 == 1 { self.max[axis] } else { self.min[axis] };
            let point = apply(matrix, [pick(0), pick(1), pick(2)]);
            placed.take(point, point);
        }
        placed
    }
}

/// `Vector3.applyMatrix4`, with its divide by the fourth row.
fn apply(matrix: &Matrix, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let w = 1.0 / (matrix[3] * x + matrix[7] * y + matrix[11] * z + matrix[15]);
    [0, 1, 2].map(|row| (matrix[row] * x + matrix[4 + row] * y + matrix[8 + row] * z + matrix[12 + row]) * w)
}

/// The box and radius of a model built headless. A skeleton `buildModel` throws on is refused.
pub fn model_bounds(model: &Model) -> Result<ModelBounds, BrokenSkeleton> {
    let pose = Pose::new(model)?;
    let lesser = lesser_levels(&model.meshes);
    let mut bounds = Box3::EMPTY;
    for (mesh, lesser) in model.meshes.iter().zip(lesser) {
        if lesser || alternate(&mesh.name).is_some_and(|number| number != "0") {
            continue;
        }
        // A skinned mesh hangs on the root; any other on its bone, else the root.
        let skinned = mesh.subs.iter().any(|sub| sub.geometry.bone_map.is_some() && sub.geometry.skinned());
        let bone =
            if skinned { None } else { mesh.bone.and_then(|bone| pose.bones().get(usize::try_from(bone).ok()?)) };
        let world = bone.map_or(&IDENTITY, |bone| bone.world());
        for sub in &mesh.subs {
            let Some(shader) = drawn_shader(sub) else { continue };
            if !mesh.hidden && !see_through(shader) {
                let placed = geometry_box(sub).placed(world);
                bounds.take(placed.min, placed.max);
            }
        }
    }
    if bounds.is_empty() {
        bounds = Box3 { min: [-1.0; 3], max: [1.0; 3] };
    }
    let [width, depth] = [0, 1].map(|axis| bounds.max[axis] - bounds.min[axis]);
    Ok(ModelBounds { min: bounds.min, max: bounds.max, radius: js::max(width, depth) / 2.0 })
}

/// The shader of a sub-mesh `buildModel` makes a part for: one with a material, triangles and vertices, and a
/// shader that is not for collision, shadows, light or heat.
fn drawn_shader(sub: &SubMesh) -> Option<&str> {
    let material = sub.material.as_ref()?;
    let geometry = &sub.geometry;
    if geometry.indices.is_none() || geometry.stride == 0 {
        return None;
    }
    let skipped =
        ["collision", "shadowvolume", "lightvisualize", "meshheat"].iter().any(|word| material.shader.contains(word));
    (!skipped).then_some(material.shader.as_str())
}

/// Whether a shader draws something seen through, which the headless box leaves out (`seeThrough`).
fn see_through(shader: &str) -> bool {
    let has = |words: &[&str]| words.iter().any(|word| shader.contains(word));
    let additive = has(&["additive", "nebula", "meshshield"]);
    let alpha = has(&["alpha", "tree.fx", "grass"]);
    shader == "meshshield.fx" || (shader != "planet.fx" && (additive || alpha))
}

/// The box around a sub-mesh's vertices, as three.js bounds its geometry: a vertex with a part that is not a finite
/// number stands where the first whole vertex does, or at the origin when none is whole.
fn geometry_box(sub: &SubMesh) -> Box3 {
    let positions = sub.geometry.vertices.as_ref().map_or(&[][..], |vertices| &vertices.positions[..]);
    let vertices: Vec<[f64; 3]> =
        positions.chunks_exact(3).map(|vertex| [vertex[0], vertex[1], vertex[2]].map(f64::from)).collect();
    let whole = |vertex: &[f64; 3]| vertex.iter().all(|part| part.is_finite());
    let stand_in = vertices.iter().copied().find(whole).unwrap_or([0.0; 3]);
    let mut bounds = Box3::EMPTY;
    for vertex in &vertices {
        let point = if whole(vertex) { *vertex } else { stand_in };
        bounds.take(point, point);
    }
    bounds
}

/// The chain of levels of detail a mesh is one of, by its name ending `_LOD` and a digit: the name without any
/// `_LOD` and the digit after it, in capitals.
fn chain(name: &str) -> Option<String> {
    let bytes = name.as_bytes();
    let ends_lod = bytes.len() >= 5
        && bytes[bytes.len() - 5..bytes.len() - 1].eq_ignore_ascii_case(b"_LOD")
        && bytes[bytes.len() - 1].is_ascii_digit();
    if !ends_lod {
        return None;
    }
    let mut kept = String::with_capacity(name.len());
    let mut at = 0;
    while at < name.len() {
        if bytes.get(at..at + 4).is_some_and(|word| word.eq_ignore_ascii_case(b"_LOD")) {
            at += 4;
            if bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            continue;
        }
        let character = name[at..].chars().next().unwrap_or_default();
        kept.push(character);
        at += character.len_utf8();
    }
    Some(kept.to_uppercase())
}

/// Whether each mesh is a lesser level of detail: of a chain, all but the first with the most triangles.
fn lesser_levels(meshes: &[Mesh]) -> Vec<bool> {
    let triangles =
        |mesh: &Mesh| -> usize { mesh.subs.iter().map(|sub| sub.geometry.indices.as_ref().map_or(0, Vec::len)).sum() };
    let chains: Vec<Option<String>> = meshes.iter().map(|mesh| chain(&mesh.name)).collect();
    let mut best: Vec<(&str, usize)> = Vec::new();
    for (at, chain) in chains.iter().enumerate() {
        let Some(chain) = chain else { continue };
        match best.iter_mut().find(|(name, _)| name == chain) {
            Some(kept) if triangles(&meshes[at]) > triangles(&meshes[kept.1]) => kept.1 = at,
            Some(_) => {}
            None => best.push((chain, at)),
        }
    }
    let best_of = |chain: &str| best.iter().find(|(name, _)| *name == chain).map(|kept| kept.1);
    chains
        .iter()
        .enumerate()
        .map(|(at, chain)| chain.as_deref().is_some_and(|chain| best_of(chain) != Some(at)))
        .collect()
}

/// The number of the first `_ALT` a name has with digits after it, as written.
fn alternate(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    (0..bytes.len().saturating_sub(4)).find_map(|at| {
        if !bytes[at..at + 4].eq_ignore_ascii_case(b"_ALT") {
            return None;
        }
        let digits = bytes[at + 4..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        (digits > 0).then(|| &name[at + 4..at + 4 + digits])
    })
}
