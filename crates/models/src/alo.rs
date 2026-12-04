//! ALO, the game's models (`parseALO` in the reference's `alo.js`): a skeleton of bones, meshes hung on them, lights,
//! and proxies where effects and weapons attach.

use crate::chunks::{Chunk, Error, Reader};
use crate::geometry::{Geometry, read_geometry};

const SKELETON: u32 = 0x200;
const BONE: u32 = 0x202;
const BONE_NAME: u32 = 0x203;
const BONE_POSE: u32 = 0x205;
const BONE_POSE_BILLBOARD: u32 = 0x206;
const MESH: u32 = 0x400;
const MESH_NAME: u32 = 0x401;
const MESH_INFO: u32 = 0x402;
const CONNECTIONS: u32 = 0x600;
const CONNECTION: u32 = 0x602;
const PROXY: u32 = 0x603;
const PARTICLE: u32 = 0x900;
const LIGHT: u32 = 0x1300;
const SUB_MESH: u32 = 0x10000;
const MATERIAL: u32 = 0x10100;
const SHADER: u32 = 0x10101;
const PARAM_INT: u32 = 0x10102;
const PARAM_FLOAT: u32 = 0x10103;
const PARAM_FLOAT3: u32 = 0x10104;
const PARAM_TEXTURE: u32 = 0x10105;
const PARAM_FLOAT4: u32 = 0x10106;

/// What of a model to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keep {
    /// Everything, for drawing.
    #[default]
    All,
    /// Vertex positions only, as the battles keep them (bounds, hit shapes, collision hulls).
    Positions,
    /// Bones, mesh names and boxes, connections and proxies: no materials or geometry.
    Outline,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
    pub proxies: Vec<Proxy>,
    /// A particle system's file, not a model.
    pub is_particle: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    /// Its parent's place, or below 0 for none.
    pub parent: i32,
    pub visible: bool,
    /// How it turns to face the camera; 0 for not at all.
    pub billboard: u32,
    /// Its pose against its parent, three rows of four.
    pub matrix: Option<[f32; 12]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub hidden: bool,
    pub collision: bool,
    /// Its bounds: the lowest corner, then the highest.
    pub bbox: Option<[f32; 6]>,
    pub subs: Vec<SubMesh>,
    /// The bone it hangs on.
    pub bone: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubMesh {
    /// The material last named in its mesh before it.
    pub material: Option<Material>,
    pub geometry: Geometry,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Material {
    /// The shader's file, in small letters, `.fxo` read as `.fx`.
    pub shader: String,
    /// Each parameter by name, in the order first named; a repeated name keeps its last value.
    pub params: Vec<(String, Param)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Int(i32),
    Float(f32),
    Float3([f32; 3]),
    Float4([f32; 4]),
    Texture(String),
    /// Named with no value the reference reads.
    None,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proxy {
    pub name: String,
    pub bone: Option<u32>,
    pub hidden: bool,
    pub alt_decrease_stay_hidden: bool,
}

/// A connection's target: a mesh, by its place among the meshes, or a light.
enum Object {
    Mesh(usize),
    Light,
}

pub fn parse_alo(bytes: &[u8], keep: Keep) -> Result<Model, Error> {
    let reader = Reader::new(bytes);
    let mut model = Model::default();
    let mut objects = Vec::new();
    for chunk in reader.top() {
        match chunk.kind {
            SKELETON => {
                for bone in reader.chunks(chunk.start, chunk.end).iter().filter(|bone| bone.kind == BONE) {
                    model.bones.push(read_bone(&reader, bone)?);
                }
            }
            MESH => {
                objects.push(Object::Mesh(model.meshes.len()));
                model.meshes.push(read_mesh(&reader, &chunk, keep)?);
            }
            LIGHT => objects.push(Object::Light),
            CONNECTIONS => read_connections(&reader, &chunk, &objects, &mut model)?,
            PARTICLE => model.is_particle = true,
            _ => {}
        }
    }
    Ok(model)
}

fn read_bone(reader: &Reader<'_>, chunk: &Chunk) -> Result<Bone, Error> {
    let mut bone = Bone { name: String::new(), parent: -1, visible: true, billboard: 0, matrix: None };
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            BONE_NAME => bone.name = reader.text(part.start, part.end)?,
            BONE_POSE | BONE_POSE_BILLBOARD => {
                bone.parent = reader.i32(part.start)?;
                bone.visible = reader.u32(part.start + 4)? != 0;
                let mut at = part.start + 8;
                if part.kind == BONE_POSE_BILLBOARD {
                    bone.billboard = reader.u32(at)?;
                    at += 4;
                }
                bone.matrix = Some(reader.floats(at)?);
            }
            _ => {}
        }
    }
    Ok(bone)
}

fn read_mesh(reader: &Reader<'_>, chunk: &Chunk, keep: Keep) -> Result<Mesh, Error> {
    let mut mesh = Mesh::default();
    let mut material: Option<Material> = None;
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            MESH_NAME => mesh.name = reader.text(part.start, part.end)?,
            MESH_INFO => {
                mesh.bbox = Some(reader.floats(part.start + 4)?);
                mesh.hidden = reader.u32(part.start + 32)? != 0;
                mesh.collision = reader.u32(part.start + 36)? != 0;
            }
            _ if keep == Keep::Outline => {}
            MATERIAL => material = Some(read_material(reader, &part)?),
            SUB_MESH => {
                // Shadow volumes are never drawn: only their positions are read.
                let shadow = material.as_ref().is_some_and(|material| material.shader.contains("shadowvolume"));
                let positions_only = shadow || keep == Keep::Positions;
                mesh.subs.push(SubMesh {
                    material: material.clone(),
                    geometry: read_geometry(reader, &part, positions_only)?,
                });
            }
            _ => {}
        }
    }
    Ok(mesh)
}

fn read_material(reader: &Reader<'_>, chunk: &Chunk) -> Result<Material, Error> {
    let mut material = Material::default();
    for part in reader.chunks(chunk.start, chunk.end) {
        if part.kind == SHADER {
            let shader = reader.text(part.start, part.end)?.to_lowercase();
            material.shader = match shader.strip_suffix(".fxo") {
                Some(stem) => format!("{stem}.fx"),
                None => shader,
            };
            continue;
        }
        let (mut name, mut value) = (String::new(), Param::None);
        for mini in reader.minis(&part) {
            match mini.kind {
                1 => name = reader.text(mini.start, mini.start + mini.size)?,
                2 => {
                    value = match part.kind {
                        PARAM_INT => Param::Int(reader.i32(mini.start)?),
                        PARAM_FLOAT => Param::Float(reader.f32(mini.start)?),
                        PARAM_FLOAT3 => Param::Float3(reader.floats(mini.start)?),
                        PARAM_FLOAT4 => Param::Float4(reader.floats(mini.start)?),
                        PARAM_TEXTURE => Param::Texture(reader.text(mini.start, mini.start + mini.size)?),
                        _ => value,
                    }
                }
                _ => {}
            }
        }
        if !name.is_empty() {
            match material.params.iter_mut().find(|(named, _)| *named == name) {
                Some(kept) => kept.1 = value,
                None => material.params.push((name, value)),
            }
        }
    }
    Ok(material)
}

fn read_connections(reader: &Reader<'_>, chunk: &Chunk, objects: &[Object], model: &mut Model) -> Result<(), Error> {
    for part in reader.chunks(chunk.start, chunk.end) {
        match part.kind {
            CONNECTION => {
                let (mut object, mut bone) = (None, None);
                for mini in reader.minis(&part) {
                    match mini.kind {
                        2 => object = Some(reader.u32(mini.start)?),
                        3 => bone = Some(reader.u32(mini.start)?),
                        _ => {}
                    }
                }
                let target = object.and_then(|object| objects.get(usize::try_from(object).ok()?));
                if let Some(Object::Mesh(at)) = target {
                    model.meshes[*at].bone = bone;
                }
            }
            PROXY => {
                let mut proxy = Proxy::default();
                for mini in reader.minis(&part) {
                    match mini.kind {
                        5 => proxy.name = reader.text(mini.start, mini.start + mini.size)?,
                        6 => proxy.bone = Some(reader.u32(mini.start)?),
                        7 => proxy.hidden = reader.u32(mini.start)? != 0,
                        8 => proxy.alt_decrease_stay_hidden = reader.u32(mini.start)? != 0,
                        _ => {}
                    }
                }
                model.proxies.push(proxy);
            }
            _ => {}
        }
    }
    Ok(())
}
