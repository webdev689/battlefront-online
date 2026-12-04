//! Collision meshes, hit shapes, boxes and the ray test against them (the reference's `game/collmesh.js`).
//!
//! A model's triangles are placed by its bones at rest and kept in a tree of boxes: a box holding more than four is
//! split in two at the middle of their centres along its longest side. Numbers are worked as the reference works
//! them: in 64 bits, and kept in 32 where it keeps them in a `Float32Array`.

use crate::alo::{Mesh, Model};

const IDENTITY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A skeleton the reference cannot walk: a bone's parent is not one of its bones; for collision, a bone is its own
/// ancestor; for posing, a bone has no pose. The reference throws there, and the unit is not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokenSkeleton;

impl std::fmt::Display for BrokenSkeleton {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a bone's parent or pose is missing, or a bone is its own ancestor")
    }
}

impl std::error::Error for BrokenSkeleton {}

/// Triangles in a tree of boxes, for the ray test.
#[derive(Debug, Clone, PartialEq)]
pub struct Collision {
    /// Each triangle's three corners, nine numbers to a triangle.
    pub triangles: Vec<f32>,
    /// The triangles in the tree's order: each leaf's are a run of it.
    pub order: Vec<u32>,
    /// The root first, then each node's first half and all below it before its second.
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    /// The lowest corner, then the highest.
    pub bounds: [f32; 6],
    /// Its two halves, when it is split.
    pub halves: Option<[u32; 2]>,
    /// Where its triangles start in the order, and how many: none when it is split.
    pub first: u32,
    pub count: u32,
}

/// Each bone's pose against the model at rest: its parent's pose times its own (`restBones`).
pub(crate) fn rest_bones(model: &Model) -> Result<Vec<[f64; 12]>, BrokenSkeleton> {
    let bones = &model.bones;
    let parent_of = |bone: usize| -> Result<Option<usize>, BrokenSkeleton> {
        let parent = bones[bone].parent;
        if parent < 0 || parent as usize == bone {
            return Ok(None);
        }
        let parent = parent as usize;
        if parent < bones.len() { Ok(Some(parent)) } else { Err(BrokenSkeleton) }
    };
    let mut placed: Vec<Option<[f64; 12]>> = vec![None; bones.len()];
    for start in 0..bones.len() {
        // Up to a bone already placed or a root, then back down placing each.
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(bone) = at.filter(|&bone| placed[bone].is_none()) {
            if chain.contains(&bone) {
                return Err(BrokenSkeleton);
            }
            chain.push(bone);
            at = parent_of(bone)?;
        }
        for &bone in chain.iter().rev() {
            let own = bones[bone].matrix.map_or(IDENTITY, |matrix| matrix.map(f64::from));
            let pose = match parent_of(bone)?.and_then(|parent| placed[parent]) {
                Some(parent) => times(&parent, &own),
                None => own,
            };
            placed[bone] = Some(pose);
        }
    }
    Ok(placed.into_iter().map(|pose| pose.unwrap_or(IDENTITY)).collect())
}

/// Two poses of three rows of four, the second taken first.
fn times(parent: &[f64; 12], own: &[f64; 12]) -> [f64; 12] {
    let mut out = [0.0; 12];
    for row in 0..3 {
        let [p0, p1, p2, p3] = [parent[row * 4], parent[row * 4 + 1], parent[row * 4 + 2], parent[row * 4 + 3]];
        for column in 0..3 {
            out[row * 4 + column] = p0 * own[column] + p1 * own[4 + column] + p2 * own[8 + column];
        }
        out[row * 4 + 3] = p0 * own[3] + p1 * own[7] + p2 * own[11] + p3;
    }
    out
}

fn place(pose: &[f64; 12], x: f64, y: f64, z: f64) -> [f64; 3] {
    [0, 1, 2].map(|row| pose[row * 4] * x + pose[row * 4 + 1] * y + pose[row * 4 + 2] * z + pose[row * 4 + 3])
}

fn pose_of<'a>(bones: &'a [[f64; 12]], mesh: &Mesh) -> Option<&'a [f64; 12]> {
    mesh.bone.and_then(|bone| bones.get(bone as usize))
}

/// What a shot meets: the collision meshes, leaving out shields (`collisionOf`).
pub fn collision_mesh(model: &Model) -> Result<Option<Collision>, BrokenSkeleton> {
    mesh_set(model, |mesh| mesh.collision && !has(&mesh.name, "SHIELD"))
}

/// The model's shown shape: its meshes that are not hidden, collision, shadows, lights, alternates, shields or
/// stealth effects (`shapeOf`).
pub fn shape_mesh(model: &Model) -> Result<Option<Collision>, BrokenSkeleton> {
    mesh_set(model, |mesh| {
        let name = &mesh.name;
        let alternate = name
            .to_ascii_uppercase()
            .match_indices("_ALT")
            .any(|(at, _)| matches!(name.as_bytes().get(at + 4), Some(b'1'..=b'9')));
        !mesh.collision
            && !mesh.hidden
            && !alternate
            && !["SHADOW", "LIGHT", "SHIELD", "STEALTH"].iter().any(|word| has(name, word))
    })
}

/// Whether a name holds a word, in any case of its ASCII letters.
fn has(name: &str, word: &str) -> bool {
    name.to_ascii_uppercase().contains(word)
}

fn mesh_set(model: &Model, keep: impl Fn(&Mesh) -> bool) -> Result<Option<Collision>, BrokenSkeleton> {
    let bones = rest_bones(model)?;
    let mut triangles = Vec::new();
    for mesh in model.meshes.iter().filter(|mesh| keep(mesh)) {
        for sub in &mesh.subs {
            let geometry = &sub.geometry;
            let (Some(indices), Some(vertices)) = (&geometry.indices, &geometry.vertices) else { continue };
            if geometry.vertex_count == 0 {
                continue;
            }
            // A skinned mesh's vertices are placed by its skin, not its bone; at rest they are left as they are.
            let pose = if geometry.skinned() { None } else { pose_of(&bones, mesh) };
            let positions: Vec<f32> = vertices
                .positions
                .chunks_exact(3)
                .flat_map(|point| {
                    let [x, y, z] = [point[0], point[1], point[2]].map(f64::from);
                    pose.map_or([x, y, z], |pose| place(pose, x, y, z)).map(|value| value as f32)
                })
                .collect();
            for corners in indices.chunks_exact(3) {
                let starts = [corners[0], corners[1], corners[2]].map(|index| usize::from(index) * 3);
                if starts.iter().any(|&start| start >= positions.len()) {
                    continue;
                }
                let triangle: [f64; 9] =
                    std::array::from_fn(|place| f64::from(positions[starts[place / 3] + place % 3]));
                if triangle.iter().all(|value| value.is_finite()) {
                    triangles.push(triangle);
                }
            }
        }
    }
    Ok((!triangles.is_empty()).then(|| build(&triangles)))
}

/// Half the size of the box around the collision meshes' boxes (`extentBoxOf`).
pub fn collision_half_extents(model: &Model) -> Result<[f64; 3], BrokenSkeleton> {
    half_extents(model, |mesh| mesh.collision)
}

/// Half the size of the box around the shown meshes' boxes, leaving out shadows (`visibleExtentsOf`).
pub fn visible_half_extents(model: &Model) -> Result<[f64; 3], BrokenSkeleton> {
    half_extents(model, |mesh| {
        !mesh.collision && !mesh.hidden && !mesh.name.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("shadow"))
    })
}

/// Each counted mesh's box placed by its bone, the box around them all, and half its size; 1 each way for none.
fn half_extents(model: &Model, counts: impl Fn(&Mesh) -> bool) -> Result<[f64; 3], BrokenSkeleton> {
    let bones = rest_bones(model)?;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for mesh in &model.meshes {
        let Some(bbox) = mesh.bbox.filter(|_| counts(mesh)) else { continue };
        let pose = pose_of(&bones, mesh).unwrap_or(&IDENTITY);
        let b = bbox.map(f64::from);
        let centre = [0, 1, 2].map(|axis| (b[axis] + b[axis + 3]) * 0.5);
        let half = [0, 1, 2].map(|axis| (b[axis + 3] - b[axis]).abs() * 0.5);
        for axis in 0..3 {
            let row = &pose[axis * 4..axis * 4 + 4];
            let middle = row[0] * centre[0] + row[1] * centre[1] + row[2] * centre[2] + row[3];
            let reach = row[0].abs() * half[0] + row[1].abs() * half[1] + row[2].abs() * half[2];
            low[axis] = js::min(low[axis], middle - reach);
            high[axis] = js::max(high[axis], middle + reach);
        }
    }
    // Only the first axis is asked, as the reference asks it.
    Ok(if high[0] >= low[0] { [0, 1, 2].map(|axis| (high[axis] - low[axis]) * 0.5) } else { [1.0; 3] })
}

/// The first mesh named COLLISIONBOX, as a box of twelve triangles (`collisionBoxOf`).
pub fn collision_box(model: &Model) -> Result<Option<Collision>, BrokenSkeleton> {
    let found = model
        .meshes
        .iter()
        .find_map(|mesh| mesh.bbox.filter(|_| mesh.name.eq_ignore_ascii_case("COLLISIONBOX")).map(|bbox| (mesh, bbox)));
    let Some((mesh, bbox)) = found else { return Ok(None) };
    let bones = rest_bones(model)?;
    let pose = pose_of(&bones, mesh);
    let b = bbox.map(f64::from);
    let corners: [[f64; 3]; 8] = std::array::from_fn(|corner| {
        let pick = |bit: usize, axis: usize| if corner & bit != 0 { b[axis + 3] } else { b[axis] };
        let [x, y, z] = [pick(1, 0), pick(2, 1), pick(4, 2)];
        pose.map_or([x, y, z], |pose| place(pose, x, y, z))
    });
    const FACES: [[usize; 4]; 6] = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    let join = |three: [usize; 3]| -> [f64; 9] { std::array::from_fn(|place| corners[three[place / 3]][place % 3]) };
    let triangles: Vec<[f64; 9]> = FACES
        .iter()
        .flat_map(|&[first, second, third, fourth]| [join([first, second, third]), join([first, third, fourth])])
        .collect();
    Ok(Some(build(&triangles)))
}

fn build(list: &[[f64; 9]]) -> Collision {
    let triangles: Vec<f32> = list.iter().flatten().map(|&value| value as f32).collect();
    let centres: Vec<f32> = list
        .iter()
        .flat_map(|corners| {
            (0..3).map(move |axis| ((corners[axis] + corners[3 + axis] + corners[6 + axis]) / 3.0) as f32)
        })
        .collect();
    let mut tree = Collision { triangles, order: (0..list.len() as u32).collect(), nodes: Vec::new() };
    split(&mut tree, &centres, 0, list.len());
    tree
}

/// A node for the triangles between two places in the order, split while it holds more than four; its place.
fn split(tree: &mut Collision, centres: &[f32], low: usize, high: usize) -> u32 {
    let id = tree.nodes.len();
    let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for &triangle in &tree.order[low..high] {
        for value in 0..9 {
            let (number, axis) = (f64::from(tree.triangles[triangle as usize * 9 + value]), value % 3);
            if number < least[axis] {
                least[axis] = number;
            }
            if number > most[axis] {
                most[axis] = number;
            }
        }
    }
    let bounds = [least[0], least[1], least[2], most[0], most[1], most[2]].map(|value| value as f32);
    tree.nodes.push(Node { bounds, halves: None, first: low as u32, count: (high - low) as u32 });
    if high - low > 4 {
        let size = [0, 1, 2].map(|axis| most[axis] - least[axis]);
        let axis = if size[0] >= size[1] && size[0] >= size[2] {
            0
        } else if size[1] >= size[2] {
            1
        } else {
            2
        };
        let centre = |triangle: u32| f64::from(centres[triangle as usize * 3 + axis]);
        js::sort_by(&mut tree.order[low..high], |&first, &second| centre(first) - centre(second));
        let middle = (low + high) / 2;
        tree.nodes[id].count = 0;
        let halves = [split(tree, centres, low, middle), split(tree, centres, middle, high)];
        tree.nodes[id].halves = Some(halves);
    }
    id as u32
}

impl Collision {
    /// The box around every triangle.
    pub fn bounds(&self) -> [f32; 6] {
        self.nodes[0].bounds
    }

    /// Where the segment from `origin` to `origin + direction` first meets a triangle, as a fraction of its length
    /// (`meshHit`).
    pub fn hit(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
        let inverse = direction.map(|part| 1.0 / if part == 0.0 || part.is_nan() { 1e-12 } else { part });
        // Each level halves its triangles, so the tree is at most 32 deep and the stack holds at most 33.
        let mut stack = [0_u32; 64];
        let mut size = 1;
        let mut best = 2.0;
        while size > 0 {
            size -= 1;
            let node = &self.nodes[stack[size] as usize];
            let (mut enter, mut leave) = (0.0, best);
            for axis in 0..3 {
                let mut near = (f64::from(node.bounds[axis]) - origin[axis]) * inverse[axis];
                let mut far = (f64::from(node.bounds[axis + 3]) - origin[axis]) * inverse[axis];
                if near > far {
                    (near, far) = (far, near);
                }
                if near > enter {
                    enter = near;
                }
                if far < leave {
                    leave = far;
                }
            }
            // Neither is ever NaN: a NaN side never replaces them.
            if enter > leave || enter > 1.0 {
                continue;
            }
            if let Some([first, second]) = node.halves {
                stack[size] = first;
                stack[size + 1] = second;
                size += 2;
                continue;
            }
            let run = node.first as usize..(node.first + node.count) as usize;
            for &triangle in &self.order[run] {
                let t = self.meets(triangle as usize * 9, origin, direction);
                if t >= 0.0 && t < best {
                    best = t;
                }
            }
        }
        (best <= 1.0).then_some(best)
    }

    /// Where the segment meets one triangle, as a fraction of its length; -1 where it does not.
    fn meets(&self, at: usize, origin: [f64; 3], direction: [f64; 3]) -> f64 {
        let corner = |place: usize| f64::from(self.triangles[at + place]);
        let [ox, oy, oz] = origin;
        let [dx, dy, dz] = direction;
        let (ax, ay, az) = (corner(0), corner(1), corner(2));
        let (e1x, e1y, e1z) = (corner(3) - ax, corner(4) - ay, corner(5) - az);
        let (e2x, e2y, e2z) = (corner(6) - ax, corner(7) - ay, corner(8) - az);
        let (px, py, pz) = (dy * e2z - dz * e2y, dz * e2x - dx * e2z, dx * e2y - dy * e2x);
        let det = e1x * px + e1y * py + e1z * pz;
        if det.abs() < 1e-12 {
            return -1.0;
        }
        let inv = 1.0 / det;
        let (sx, sy, sz) = (ox - ax, oy - ay, oz - az);
        let along_first = (sx * px + sy * py + sz * pz) * inv;
        // Written as the reference writes it: not a number passes on.
        #[expect(clippy::manual_range_contains, reason = "NaN must pass on, as in the reference")]
        if along_first < 0.0 || along_first > 1.0 {
            return -1.0;
        }
        let (qx, qy, qz) = (sy * e1z - sz * e1y, sz * e1x - sx * e1z, sx * e1y - sy * e1x);
        let along_second = (dx * qx + dy * qy + dz * qz) * inv;
        if along_second < 0.0 || along_first + along_second > 1.0 {
            return -1.0;
        }
        let t = (e2x * qx + e2y * qy + e2z * qz) * inv;
        if (0.0..=1.0).contains(&t) { t } else { -1.0 }
    }
}
