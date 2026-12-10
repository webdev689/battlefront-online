use models::{Bone, BrokenSkeleton, Geometry, Material, Mesh, Model, ModelBounds, SubMesh, Vertices, model_bounds};

const MOVED: [f32; 12] = [1.0, 0.0, 0.0, 10.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
const SOLID: &str = "meshbumpcolorize.fx";
const UNIT: ModelBounds = ModelBounds { min: [-1.0; 3], max: [1.0; 3], radius: 1.0 };

fn bone(parent: i32) -> Bone {
    Bone { name: String::new(), parent, visible: true, billboard: 0, matrix: Some(MOVED) }
}

fn sub(shader: &str, format: &str, positions: &[f32]) -> SubMesh {
    let geometry = Geometry {
        vertex_count: (positions.len() / 3) as u32,
        format: format.to_owned(),
        stride: 128,
        vertices: Some(Vertices { positions: positions.to_vec(), ..Vertices::default() }),
        indices: Some(vec![0, 0, 0]),
        ..Geometry::default()
    };
    SubMesh { material: Some(Material { shader: shader.to_owned(), ..Material::default() }), geometry }
}

fn mesh(name: &str, bone: Option<u32>, subs: Vec<SubMesh>) -> Mesh {
    Mesh { name: name.to_owned(), bone, subs, ..Mesh::default() }
}

fn bounds(meshes: Vec<Mesh>) -> ModelBounds {
    model_bounds(&Model { bones: vec![bone(-1)], meshes, ..Model::default() }).unwrap()
}

#[test]
fn the_box_is_around_each_shown_solid_sub_mesh_placed_by_its_bone() {
    let found = bounds(vec![
        mesh("Hull", Some(0), vec![sub(SOLID, "alD3dVertNU2", &[0.0, 0.0, 0.0, 1.0, 2.0, 3.0])]),
        mesh("Mast", None, vec![sub(SOLID, "alD3dVertNU2", &[0.0, 0.0, 5.0])]),
    ]);
    assert_eq!(found, ModelBounds { min: [0.0, 0.0, 0.0], max: [11.0, 2.0, 5.0], radius: 5.5 });
}

#[test]
fn hidden_see_through_and_undrawn_sub_meshes_are_left_out_and_nothing_left_is_a_unit_box() {
    let point = [100.0, 100.0, 100.0];
    let hidden = Mesh { hidden: true, ..mesh("Hidden", None, vec![sub(SOLID, "alD3dVertNU2", &point)]) };
    let mut without_material = sub(SOLID, "alD3dVertNU2", &point);
    without_material.material = None;
    let mut without_triangles = sub(SOLID, "alD3dVertNU2", &point);
    without_triangles.geometry.indices = None;
    let mut unread = sub(SOLID, "alD3dVertNU2", &point);
    unread.geometry.stride = 0;
    let mut subs = vec![without_material, without_triangles, unread];
    for shader in ["meshadditive.fx", "meshalpha.fx", "meshshield.fx", "nebula.fx", "grass.fx", "meshcollision.fx"] {
        subs.push(sub(shader, "alD3dVertNU2", &point));
    }
    subs.push(sub("shadowvolume.fx", "alD3dVertNU2", &point));
    assert_eq!(bounds(vec![hidden, mesh("Parts", None, subs)]), UNIT);
}

#[test]
fn of_a_chain_of_levels_of_detail_the_finest_counts_and_of_alternates_the_first() {
    let mut finest = sub(SOLID, "alD3dVertNU2", &[2.0, 2.0, 2.0]);
    finest.geometry.indices = Some(vec![0; 6]);
    let found = bounds(vec![
        mesh("Hull_LOD0", None, vec![sub(SOLID, "alD3dVertNU2", &[1.0, 1.0, 1.0])]),
        mesh("hull_lod1", None, vec![finest]),
        mesh("Engine_ALT1", None, vec![sub(SOLID, "alD3dVertNU2", &[9.0, 9.0, 9.0])]),
        mesh("Engine_ALT0", None, vec![sub(SOLID, "alD3dVertNU2", &[-2.0, -2.0, -2.0])]),
    ]);
    assert_eq!(found, ModelBounds { min: [-2.0; 3], max: [2.0; 3], radius: 2.0 });
}

#[test]
fn a_vertex_that_is_not_a_number_stands_where_the_first_whole_one_does() {
    let positions = [f32::NAN, 0.0, 0.0, 5.0, 5.0, 5.0, 6.0, 7.0, 8.0];
    let found = bounds(vec![mesh("Hull", None, vec![sub(SOLID, "alD3dVertNU2", &positions)])]);
    assert_eq!(found, ModelBounds { min: [5.0; 3], max: [6.0, 7.0, 8.0], radius: 1.0 });
}

#[test]
fn a_skinned_mesh_hangs_on_the_root() {
    let mut skinned = sub(SOLID, "alD3dVertRSkinNU2", &[1.0, 1.0, 1.0]);
    skinned.geometry.bone_map = Some(vec![0]);
    let found = bounds(vec![mesh("Body", Some(0), vec![skinned])]);
    assert_eq!((found.min, found.max), ([1.0; 3], [1.0; 3]));
}

#[test]
fn a_skeleton_buildmodel_throws_on_is_refused() {
    let model = Model { bones: vec![bone(4)], ..Model::default() };
    assert_eq!(model_bounds(&model), Err(BrokenSkeleton));
}
