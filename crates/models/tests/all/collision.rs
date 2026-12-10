use models::{
    Bone, BrokenSkeleton, Geometry, Mesh, Model, SubMesh, Vertices, collision_box, collision_half_extents,
    collision_mesh, shape_mesh, visible_half_extents,
};

const MOVED: [f32; 12] = [1.0, 0.0, 0.0, 10.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
const TURNED: [f32; 12] = [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
const TRIANGLE: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0];

fn bone(parent: i32, matrix: Option<[f32; 12]>) -> Bone {
    Bone { name: String::new(), parent, visible: true, billboard: 0, matrix }
}

fn sub(format: &str, positions: &[f32], indices: &[u16]) -> SubMesh {
    let vertices = Vertices { positions: positions.to_vec(), ..Vertices::default() };
    let geometry = Geometry {
        vertex_count: (positions.len() / 3) as u32,
        format: format.to_owned(),
        stride: 128,
        vertices: Some(vertices),
        indices: Some(indices.to_vec()),
        ..Geometry::default()
    };
    SubMesh { material: None, geometry }
}

fn mesh(name: &str, collision: bool, bone: Option<u32>, subs: Vec<SubMesh>) -> Mesh {
    Mesh { name: name.to_owned(), collision, bone, subs, ..Mesh::default() }
}

fn boxed(name: &str, collision: bool, bone: Option<u32>, bbox: [f32; 6]) -> Mesh {
    Mesh { bbox: Some(bbox), ..mesh(name, collision, bone, Vec::new()) }
}

#[test]
fn bones_are_placed_by_their_parents() {
    let one = || vec![sub("alD3dVertNU2", &TRIANGLE, &[0, 1, 2])];
    let model = Model {
        bones: vec![bone(-1, Some(MOVED)), bone(0, Some(TURNED)), bone(2, None)],
        meshes: vec![mesh("Child", true, Some(1), one()), mesh("OwnParent", true, Some(2), one())],
        ..Model::default()
    };
    let found = collision_mesh(&model).unwrap().unwrap();
    assert_eq!(
        found.triangles,
        [10.0, 0.0, 0.0, 10.0, 1.0, 0.0, 9.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]
    );
}

#[test]
fn a_skeleton_with_a_missing_parent_or_a_loop_is_refused() {
    for bones in [vec![bone(-1, None), bone(5, None)], vec![bone(1, None), bone(0, None)]] {
        let model = Model { bones, ..Model::default() };
        assert_eq!(collision_mesh(&model), Err(BrokenSkeleton));
        assert_eq!(collision_half_extents(&model), Err(BrokenSkeleton));
    }
    let unused =
        Model { bones: vec![bone(3, None)], meshes: vec![boxed("Box", false, None, [0.0; 6])], ..Model::default() };
    assert_eq!(collision_box(&unused), Ok(None));
}

#[test]
fn a_collision_mesh_is_its_collision_meshes_placed_by_their_bones() {
    let square = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, f32::NAN, 1.0, 0.0];
    let model = Model {
        bones: vec![bone(-1, Some(MOVED))],
        meshes: vec![
            mesh("Hull", true, Some(0), vec![sub("alD3dVertNU2", &square, &[0, 1, 2, 0, 2, 3, 0, 1, 9, 0, 1])]),
            mesh("Hull_Shield", true, Some(0), vec![sub("alD3dVertNU2", &TRIANGLE, &[0, 1, 2])]),
            mesh("Skin", true, Some(0), vec![sub("alD3dVertRSkinNU2", &TRIANGLE, &[0, 1, 2])]),
            mesh("Shown", false, Some(0), vec![sub("alD3dVertNU2", &TRIANGLE, &[0, 1, 2])]),
        ],
        ..Model::default()
    };
    let found = collision_mesh(&model).unwrap().unwrap();
    assert_eq!(
        found.triangles,
        [10.0, 0.0, 0.0, 11.0, 0.0, 0.0, 11.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]
    );
    assert_eq!(found.bounds(), [0.0, 0.0, 0.0, 11.0, 1.0, 0.0]);
    let none = Model { meshes: vec![model.meshes[3].clone()], ..Model::default() };
    assert_eq!(collision_mesh(&none), Ok(None));
}

#[test]
fn a_shape_leaves_out_shadows_lights_alternates_shields_and_stealth() {
    let one = || vec![sub("alD3dVertNU2", &TRIANGLE, &[0, 1, 2])];
    let names = ["Hull", "SHADOW_1", "Light", "Engine_ALT2", "Engine_alt0", "shield", "Stealth_fx"];
    let mut meshes: Vec<Mesh> = names.iter().map(|name| mesh(name, false, None, one())).collect();
    meshes.push(Mesh { hidden: true, ..mesh("Hidden", false, None, one()) });
    meshes.push(mesh("Collision", true, None, one()));
    let found = shape_mesh(&Model { meshes, ..Model::default() }).unwrap().unwrap();
    assert_eq!(found.triangles.len(), 18);
}

#[test]
fn half_extents_are_of_the_box_around_the_counted_boxes_placed_by_their_bones() {
    let bbox = [-1.0, -2.0, -3.0, 1.0, 2.0, 3.0];
    let model = Model {
        bones: vec![bone(-1, Some(TURNED))],
        meshes: vec![
            boxed("Hull", true, Some(0), bbox),
            boxed("Shown", false, None, bbox),
            boxed("Shadow", false, None, [9.0; 6]),
        ],
        ..Model::default()
    };
    assert_eq!(collision_half_extents(&model), Ok([2.0, 1.0, 3.0]));
    assert_eq!(visible_half_extents(&model), Ok([1.0, 2.0, 3.0]));
    assert_eq!(collision_half_extents(&Model::default()), Ok([1.0; 3]));
    let unread =
        Model { meshes: vec![boxed("Hull", true, None, [f32::NAN, 0.0, 0.0, 1.0, 1.0, 1.0])], ..Model::default() };
    assert_eq!(collision_half_extents(&unread), Ok([1.0; 3]));
}

#[test]
fn a_collision_box_is_twelve_triangles_and_a_segment_meets_its_nearest_side() {
    let model = Model {
        bones: vec![bone(-1, Some(MOVED))],
        meshes: vec![
            mesh("COLLISIONBOX", false, None, Vec::new()),
            boxed("CollisionBox", false, Some(0), [0.0, 0.0, 0.0, 2.0, 4.0, 6.0]),
        ],
        ..Model::default()
    };
    let found = collision_box(&model).unwrap().unwrap();
    assert_eq!((found.triangles.len(), found.bounds()), (108, [10.0, 0.0, 0.0, 12.0, 4.0, 6.0]));
    assert_eq!(found.hit([11.0, 2.0, -10.0], [0.0, 0.0, 20.0]), Some(0.5));
    assert_eq!(found.hit([11.0, 2.0, 16.0], [0.0, 0.0, -20.0]), Some(0.5));
    assert_eq!(found.hit([11.0, 2.0, -10.0], [0.0, 0.0, 5.0]), None);
    assert_eq!(found.hit([20.0, 2.0, -10.0], [0.0, 0.0, 20.0]), None);
}

#[test]
fn triangles_are_split_along_the_longest_side_at_the_middle_of_their_centres() {
    let row: Vec<f32> = (0..10)
        .rev()
        .flat_map(|step| {
            let shift = step as f32 * 2.0;
            [shift, 0.0, 0.0, shift + 1.0, 0.0, 0.0, shift + 1.0, 1.0, 0.0]
        })
        .collect();
    let indices: Vec<u16> = (0..30).collect();
    let model =
        Model { meshes: vec![mesh("Row", true, None, vec![sub("alD3dVertNU2", &row, &indices)])], ..Model::default() };
    let found = collision_mesh(&model).unwrap().unwrap();
    assert_eq!(found.order, [9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    let shape: Vec<(Option<[u32; 2]>, u32, u32)> =
        found.nodes.iter().map(|node| (node.halves, node.first, node.count)).collect();
    assert_eq!(
        shape,
        [
            (Some([1, 4]), 0, 0),
            (Some([2, 3]), 0, 0),
            (None, 0, 2),
            (None, 2, 3),
            (Some([5, 6]), 5, 0),
            (None, 5, 2),
            (None, 7, 3)
        ]
    );
    assert_eq!(found.hit([4.5, 0.25, -1.0], [0.0, 0.0, 4.0]), Some(0.25));
}
