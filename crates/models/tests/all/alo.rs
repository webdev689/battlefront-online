use crate::{chunk, floats, holder, mini, text};
use models::{Error, Keep, Param, load_model, model_paths, parse_alo};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn bone(name: &str, parent: i32, visible: u32, billboard: Option<u32>, matrix: [f32; 12]) -> Vec<u8> {
    let mut pose = parent.to_le_bytes().to_vec();
    pose.extend(visible.to_le_bytes());
    if let Some(mode) = billboard {
        pose.extend(mode.to_le_bytes());
    }
    pose.extend(floats(&matrix));
    let kind = if billboard.is_some() { 0x206 } else { 0x205 };
    holder(0x202, &[chunk(0x203, &text(name)), chunk(kind, &pose)])
}

fn mesh_info(bbox: [f32; 6], hidden: u32, collision: u32) -> Vec<u8> {
    let mut info = 0_u32.to_le_bytes().to_vec();
    info.extend(floats(&bbox));
    info.extend(0_u32.to_le_bytes());
    info.extend(hidden.to_le_bytes());
    info.extend(collision.to_le_bytes());
    chunk(0x402, &info)
}

fn material(shader: &str, params: &[Vec<u8>]) -> Vec<u8> {
    let mut parts = vec![chunk(0x10101, &text(shader))];
    parts.extend(params.iter().cloned());
    holder(0x10100, &parts)
}

fn param(kind: u32, name: &str, value: &[u8]) -> Vec<u8> {
    chunk(kind, &[mini(1, &text(name)), mini(2, value)].concat())
}

/// A vertex of 128 bytes: position, normal, uv, tangent, binormal, colour, then skin indices and weights.
fn vertex(at: f32) -> Vec<u8> {
    let mut out = floats(&[at, at + 1.0, at + 2.0, 0.0, 1.0, 0.0, 0.25, 0.75]);
    out.resize(56, 0);
    out.extend(floats(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.5, 0.5, 1.0]));
    out.resize(96, 0);
    for index in [3_u32, 4, 5, 6] {
        out.extend(index.to_le_bytes());
    }
    out.extend(floats(&[0.5, 0.25, 0.25, 0.0]));
    out
}

fn geometry(format: &str, vertices: &[Vec<u8>], indices: &[u16]) -> Vec<u8> {
    let mut counts = u32::try_from(vertices.len()).unwrap().to_le_bytes().to_vec();
    counts.extend(u32::try_from(indices.len() / 3).unwrap().to_le_bytes());
    let indices: Vec<u8> = indices.iter().flat_map(|index| index.to_le_bytes()).collect();
    holder(
        0x10000,
        &[
            chunk(0x10001, &counts),
            chunk(0x10002, &text(format)),
            chunk(0x10004, &indices),
            chunk(0x10005, &vertices.concat()),
            chunk(0x10006, &[7_u32, 9].iter().flat_map(|bone| bone.to_le_bytes()).collect::<Vec<u8>>()),
        ],
    )
}

fn mesh(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![chunk(0x401, &text(name))];
    all.extend(parts.iter().cloned());
    holder(0x400, &all)
}

fn connection(object: u32, bone: u32) -> Vec<u8> {
    chunk(0x602, &[mini(2, &object.to_le_bytes()), mini(3, &bone.to_le_bytes())].concat())
}

fn ship() -> Vec<u8> {
    let skeleton = holder(
        0x200,
        &[chunk(0x201, &[0; 4]), bone("Root", -1, 1, None, IDENTITY), bone("Turret", 0, 0, Some(2), IDENTITY)],
    );
    let hull = mesh(
        "Hull",
        &[
            mesh_info([-1.0, -2.0, -3.0, 1.0, 2.0, 3.0], 0, 0),
            material(
                "MeshBumpColorize.FXO",
                &[
                    param(0x10103, "Shininess", &floats(&[4.5])),
                    param(0x10105, "BaseTexture", &text("hull.tga")),
                    param(0x10102, "Shininess", &7_i32.to_le_bytes()),
                    param(0x10104, "Emissive", &floats(&[0.1, 0.2, 0.3])),
                    param(0x10106, "Color", &floats(&[1.0, 0.5, 0.25, 1.0])),
                    param(0x10199, "Odd", &[1, 2, 3, 4]),
                ],
            ),
            geometry("alD3dVertNU2U3U3C", &[vertex(0.0), vertex(10.0)], &[0, 1, 0]),
            geometry("alD3dVertB4I4NU2U3U3", &[vertex(20.0)], &[0, 0, 0]),
        ],
    );
    let shadow = mesh(
        "Shadow",
        &[
            mesh_info([0.0; 6], 1, 1),
            material("Shadowvolume.fx", &[]),
            geometry("alD3dVertRSkinNU2", &[vertex(5.0)], &[0, 0, 0]),
        ],
    );
    let proxy = chunk(
        0x603,
        &[
            mini(5, &text("FX_Engine")),
            mini(6, &1_u32.to_le_bytes()),
            mini(7, &1_u32.to_le_bytes()),
            mini(8, &0_u32.to_le_bytes()),
        ]
        .concat(),
    );
    let connections = holder(0x600, &[connection(0, 1), connection(2, 0), connection(9, 0), proxy]);
    [skeleton, hull, chunk(0x1300, &[]), shadow, connections].concat()
}

#[test]
fn reads_a_model_s_bones_meshes_connections_and_proxies() {
    let model = parse_alo(&ship(), Keep::All).unwrap();
    let names: Vec<(&str, i32, bool, u32)> =
        model.bones.iter().map(|bone| (bone.name.as_str(), bone.parent, bone.visible, bone.billboard)).collect();
    assert_eq!(names, [("Root", -1, true, 0), ("Turret", 0, false, 2)]);
    assert_eq!(model.bones[1].matrix, Some(IDENTITY));
    let hull = &model.meshes[0];
    assert_eq!((hull.name.as_str(), hull.hidden, hull.collision, hull.bone), ("Hull", false, false, Some(1)));
    assert_eq!(hull.bbox, Some([-1.0, -2.0, -3.0, 1.0, 2.0, 3.0]));
    let shadow = &model.meshes[1];
    assert_eq!((shadow.hidden, shadow.collision, shadow.bone), (true, true, Some(0)));
    assert_eq!(model.proxies.len(), 1);
    let proxy = &model.proxies[0];
    assert_eq!(
        (proxy.name.as_str(), proxy.bone, proxy.hidden, proxy.alt_decrease_stay_hidden),
        ("FX_Engine", Some(1), true, false)
    );
    assert!(!model.is_particle);
}

#[test]
fn a_material_s_shader_and_parameters_are_read_as_the_reference_reads_them() {
    let model = parse_alo(&ship(), Keep::All).unwrap();
    let material = model.meshes[0].subs[0].material.as_ref().unwrap();
    assert_eq!(material.shader, "meshbumpcolorize.fx");
    let params: Vec<(&str, &Param)> = material.params.iter().map(|(name, value)| (name.as_str(), value)).collect();
    assert_eq!(
        params,
        [
            ("Shininess", &Param::Int(7)),
            ("BaseTexture", &Param::Texture("hull.tga".to_owned())),
            ("Emissive", &Param::Float3([0.1, 0.2, 0.3])),
            ("Color", &Param::Float4([1.0, 0.5, 0.25, 1.0])),
            ("Odd", &Param::None),
        ]
    );
    assert_eq!(model.meshes[0].subs[1].material.as_ref(), Some(material));
}

#[test]
fn reads_every_vertex_stream_a_format_has() {
    let model = parse_alo(&ship(), Keep::All).unwrap();
    let coloured = &model.meshes[0].subs[0].geometry;
    assert_eq!((coloured.vertex_count, coloured.primitive_count, coloured.stride), (2, 1, 128));
    assert_eq!(coloured.indices.as_deref(), Some(&[0, 1, 0][..]));
    assert_eq!(coloured.bone_map.as_deref(), Some(&[7, 9][..]));
    let vertices = coloured.vertices.as_ref().unwrap();
    assert_eq!(vertices.positions, [0.0, 1.0, 2.0, 10.0, 11.0, 12.0]);
    assert_eq!(vertices.normals.as_deref(), Some(&[0.0, 1.0, 0.0, 0.0, 1.0, 0.0][..]));
    assert_eq!(vertices.uvs.as_deref(), Some(&[0.25, 0.75, 0.25, 0.75][..]));
    assert_eq!(vertices.tangents.as_deref().map(|values| &values[..3]), Some(&[1.0, 0.0, 0.0][..]));
    assert_eq!(vertices.binormals.as_deref().map(|values| &values[..3]), Some(&[0.0, 0.0, 1.0][..]));
    assert_eq!(vertices.colors.as_deref().map(|values| &values[..4]), Some(&[0.5, 0.5, 0.5, 1.0][..]));
    assert!(vertices.skin_indices.is_none());
    let skinned = model.meshes[0].subs[1].geometry.vertices.as_ref().unwrap();
    assert!(skinned.colors.is_none());
    assert_eq!(skinned.skin_indices.as_deref(), Some(&[3.0, 4.0, 5.0, 6.0][..]));
    assert_eq!(skinned.skin_weights.as_deref(), Some(&[0.5, 0.25, 0.25, 0.0][..]));
}

#[test]
fn shadow_volumes_and_battles_keep_positions_only() {
    let model = parse_alo(&ship(), Keep::All).unwrap();
    let shadow = model.meshes[1].subs[0].geometry.vertices.as_ref().unwrap();
    assert_eq!((shadow.positions.as_slice(), shadow.normals.is_none()), (&[5.0, 6.0, 7.0][..], true));
    let battle = parse_alo(&ship(), Keep::Positions).unwrap();
    let hull = battle.meshes[0].subs[0].geometry.vertices.as_ref().unwrap();
    assert_eq!((hull.positions.len(), hull.normals.is_none(), hull.skin_indices.is_none()), (6, true, true));
    let outline = parse_alo(&ship(), Keep::Outline).unwrap();
    assert!(outline.meshes.iter().all(|mesh| mesh.subs.is_empty()));
    assert_eq!((outline.meshes[0].bbox, outline.bones.len()), (battle.meshes[0].bbox, 2));
}

#[test]
fn a_rigid_skin_binds_each_vertex_to_its_first_bone() {
    let rigid = mesh("Rigid", &[material("x.fx", &[]), geometry("alD3dVertRSkinNU2", &[vertex(0.0)], &[0, 0, 0])]);
    let model = parse_alo(&rigid, Keep::All).unwrap();
    let vertices = model.meshes[0].subs[0].geometry.vertices.as_ref().unwrap();
    assert_eq!(vertices.skin_indices.as_deref(), Some(&[3.0; 4][..]));
    assert_eq!(vertices.skin_weights.as_deref(), Some(&[1.0, 0.0, 0.0, 0.0][..]));
}

#[test]
fn vertices_running_past_the_file_leave_their_mesh_without_any() {
    let mut counts = 1000_u32.to_le_bytes().to_vec();
    counts.extend(0_u32.to_le_bytes());
    let cut = mesh("Cut", &[holder(0x10000, &[chunk(0x10001, &counts), chunk(0x10005, &vertex(0.0))])]);
    let geometry = &parse_alo(&cut, Keep::All).unwrap().meshes[0].subs[0].geometry;
    assert_eq!((geometry.stride, geometry.vertices.is_none()), (0, true));
}

#[test]
fn a_damaged_model_is_refused() {
    let odd = mesh("Odd", &[holder(0x10000, &[chunk(0x10004, &[1, 2, 3])])]);
    assert_eq!(parse_alo(&odd, Keep::All), Err(Error::Length));
    let short = holder(0x200, &[holder(0x202, &[chunk(0x205, &[0; 8])])]);
    assert_eq!(parse_alo(&short, Keep::All), Err(Error::PastEnd));
    let mut overlong = chunk(0x400, &[]);
    overlong[4] = 50;
    assert_eq!(parse_alo(&overlong, Keep::All).unwrap().meshes.len(), 0);
}

#[test]
fn a_particle_system_s_file_is_known_as_one() {
    assert!(parse_alo(&chunk(0x900, &[]), Keep::All).unwrap().is_particle);
}

#[test]
fn a_model_is_found_by_its_name_or_else_its_stem() {
    assert_eq!(
        model_paths("Ships/tie.fighter.alo"),
        ["Data/Art/Models/Ships/tie.fighter.alo", "Data/Art/Models/TIE.ALO"]
    );
    assert_eq!(model_paths("TIE.ALO"), ["Data/Art/Models/TIE.ALO"]);
    assert_eq!(model_paths("x/a\nb/c.alo"), ["Data/Art/Models/x/a\nb/c.alo", "Data/Art/Models/A\nB/C.ALO"]);
    let bytes = ship();
    let read = |path: &str| path.eq_ignore_ascii_case("Data/Art/Models/SHIP.ALO").then(|| bytes.clone());
    assert_eq!(load_model(&read, "ship.alo", Keep::All).map(|model| model.meshes.len()), Some(2));
    assert_eq!(load_model(&read, "Ships/ship.lod1.alo", Keep::All).map(|model| model.meshes.len()), Some(2));
    assert!(load_model(&read, "other.alo", Keep::All).is_none());
}
