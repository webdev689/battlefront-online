//! A sub-mesh's vertices and triangles (`parseGeometry`, `readVertices` and `readPositions` in the reference's
//! `alo.js`).

use crate::chunks::{Chunk, Error, Reader};

const COUNTS: u32 = 0x10001;
const FORMAT: u32 = 0x10002;
const INDICES: u32 = 0x10004;
const VERTICES: u32 = 0x10005;
const BONE_MAP: u32 = 0x10006;
const VERTICES_WIDE: u32 = 0x10007;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Geometry {
    pub vertex_count: u32,
    pub primitive_count: u32,
    /// The vertex format's name, as `alD3dVertNU2U3U3`: a format ending in `C` has colours, and one naming `RSkin`
    /// or `B4I4` is skinned.
    pub format: String,
    /// Bytes a vertex; 0 when the vertices could not be read.
    pub stride: usize,
    pub vertices: Option<Vertices>,
    pub indices: Option<Vec<u16>>,
    /// The model's bone for each of this sub-mesh's skinning slots.
    pub bone_map: Option<Vec<u32>>,
}

impl Geometry {
    pub fn skinned(&self) -> bool {
        self.format.contains("RSkin") || self.format.contains("B4I4")
    }
}

/// Each vertex's values, three to a position, normal, tangent and binormal, two to a texture place, four to a colour
/// and to the skinning indices and weights. Indices are kept as the reference keeps them, as 32-bit floats.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vertices {
    pub positions: Vec<f32>,
    pub normals: Option<Vec<f32>>,
    pub uvs: Option<Vec<f32>>,
    pub tangents: Option<Vec<f32>>,
    pub binormals: Option<Vec<f32>>,
    pub colors: Option<Vec<f32>>,
    pub skin_indices: Option<Vec<f32>>,
    pub skin_weights: Option<Vec<f32>>,
}

pub(crate) fn read_geometry(reader: &Reader<'_>, chunk: &Chunk, positions_only: bool) -> Result<Geometry, Error> {
    let mut geometry = Geometry::default();
    let mut vertices_at = None;
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            COUNTS => {
                geometry.vertex_count = reader.u32(part.start)?;
                geometry.primitive_count = reader.u32(part.start + 4)?;
            }
            FORMAT => geometry.format = reader.text(part.start, part.end)?,
            INDICES => geometry.indices = Some(reader.u16s(&part)?),
            VERTICES => (geometry.stride, vertices_at) = (128, Some(part.start)),
            VERTICES_WIDE => (geometry.stride, vertices_at) = (144, Some(part.start)),
            BONE_MAP => geometry.bone_map = Some(reader.u32s(&part)?),
            _ => {}
        }
    }
    if let Some(at) = vertices_at {
        // Vertices running past the file leave the sub-mesh without any, as the reference leaves it.
        let length = (geometry.vertex_count as usize).checked_mul(geometry.stride);
        match length.and_then(|length| reader.bytes.get(at..at.checked_add(length)?)) {
            Some(bytes) => {
                geometry.vertices = Some(if positions_only {
                    read_positions(bytes, geometry.stride)
                } else {
                    read_vertices(bytes, &geometry)
                });
            }
            None => geometry.stride = 0,
        }
    }
    Ok(geometry)
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn read_positions(bytes: &[u8], stride: usize) -> Vertices {
    let positions =
        bytes.chunks_exact(stride).flat_map(|vertex| (0..3).map(move |axis| float(vertex, axis * 4))).collect();
    Vertices { positions, ..Vertices::default() }
}

fn read_vertices(bytes: &[u8], geometry: &Geometry) -> Vertices {
    let stride = geometry.stride;
    let three = |from: usize| -> Vec<f32> {
        bytes.chunks_exact(stride).flat_map(|vertex| (0..3).map(move |axis| float(vertex, from + axis * 4))).collect()
    };
    let uvs = bytes.chunks_exact(stride).flat_map(|vertex| [float(vertex, 24), float(vertex, 28)]).collect();
    let colors = geometry.format.ends_with('C').then(|| {
        bytes.chunks_exact(stride).flat_map(|vertex| (0..4).map(move |part| float(vertex, 80 + part * 4))).collect()
    });
    let (mut skin_indices, mut skin_weights) = (None, None);
    if geometry.skinned() {
        // A rigid skin binds each vertex wholly to its first bone.
        let rigid = geometry.format.contains("RSkin");
        let indices_at = if stride == 144 { 112 } else { 96 };
        let (mut indices, mut weights) = (Vec::new(), Vec::new());
        for vertex in bytes.chunks_exact(stride) {
            let index = |slot: usize| {
                let at = indices_at + slot * 4;
                u32::from_le_bytes([vertex[at], vertex[at + 1], vertex[at + 2], vertex[at + 3]]) as f32
            };
            if rigid {
                indices.extend([index(0); 4]);
                weights.extend([1.0, 0.0, 0.0, 0.0]);
            } else {
                indices.extend((0..4).map(index));
                weights.extend((0..4).map(|slot| float(vertex, indices_at + 16 + slot * 4)));
            }
        }
        (skin_indices, skin_weights) = (Some(indices), Some(weights));
    }
    Vertices {
        positions: three(0),
        normals: Some(three(12)),
        uvs: Some(uvs),
        tangents: Some(three(56)),
        binormals: Some(three(68)),
        colors,
        skin_indices,
        skin_weights,
    }
}
