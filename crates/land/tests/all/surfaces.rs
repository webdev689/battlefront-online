use indexmap::IndexMap;
use land::{surface_at, surface_effect};
use maps::{Ground, Layer, Terrain, Water};
use tactical::Mod;
use xml::{LandTables, Surface, SurfaceGroup};

fn layer(kind: u32) -> Layer {
    Layer {
        texture: String::new(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind,
        hole: false,
    }
}

fn water(mode: u32, level: f64) -> Water {
    Water {
        mode,
        level,
        reflect: 0.0,
        bend: 0.0,
        bend_under: 0.0,
        tint_alpha: 0.0,
        tint: [0.0; 3],
        glint: [0.0; 3],
        textures: Default::default(),
        fade: 0.0,
        least: 0.0,
        ripples: Vec::new(),
    }
}

/// A terrain of two points a side, its ground at heights 0, 10, 20 and 30 and on layers 0 to 3 of kinds 2, 12, 6, 30.
fn terrain(water: Option<Water>) -> Terrain {
    Terrain {
        size: 2,
        width: 0,
        depth: 0,
        heights: vec![0.0, 10.0, 20.0, 30.0],
        layer_index: vec![0, 1, 2, 3],
        shade: vec![0; 4],
        layers: [2, 12, 6, 30].into_iter().map(layer).collect(),
        water,
        clouds: None,
        passability: None,
    }
}

#[test]
fn the_surface_is_the_layer_s_kind_at_the_nearest_point() {
    let ground = Ground::default();
    let dry = terrain(None);
    assert_eq!(surface_at(&dry, &ground, 0.0, 0.0), 2);
    assert_eq!(surface_at(&dry, &ground, 10.0, 0.0), 12);
    assert_eq!(surface_at(&dry, &ground, 9.0, 11.0), 6);
    assert_eq!(surface_at(&dry, &ground, 500.0, 500.0), 30);
    assert_eq!(surface_at(&dry, &ground, f64::NAN, 0.0), 0);
}

#[test]
fn ground_half_a_unit_under_water_is_the_water_s_surface() {
    let ground = Ground::default();
    assert_eq!(surface_at(&terrain(Some(water(2, 5.0))), &ground, 0.0, 0.0), 8);
    assert_eq!(surface_at(&terrain(Some(water(2, 0.5))), &ground, 0.0, 0.0), 2);
    assert_eq!(surface_at(&terrain(Some(water(0, 50.0))), &ground, 0.0, 0.0), 2);
    assert_eq!(surface_at(&terrain(Some(water(9, 50.0))), &ground, 0.0, 0.0), 2);
}

fn tables() -> LandTables {
    let kind =
        |defense: f64, dealt: f64, damage: f64| Surface { defense, dealt, damage, delay: 2.0, ..Surface::default() };
    let group = |kinds: Vec<(&str, Surface)>| SurfaceGroup {
        kinds: kinds.into_iter().map(|(name, kind)| (name.to_owned(), kind)).collect::<IndexMap<_, _>>(),
        bones: Vec::new(),
    };
    let surface = [
        ("TANK".to_owned(), group(vec![("good_ground", kind(0.25, 0.0, 0.0)), ("lava", kind(0.0, 0.0, 4.0))])),
        ("INFANTRY".to_owned(), group(vec![("good_ground", kind(0.5, 0.1, 0.0)), ("lava", kind(0.0, 0.0, -1.0))])),
    ];
    LandTables { surface: surface.into_iter().collect(), ..LandTables::default() }
}

#[test]
fn good_ground_gives_each_group_s_modifiers_that_are_not_zero() {
    let effect = surface_effect(&tables(), &["tank", "Infantry", "hover"], 12);
    let mods = [
        (Mod::Defense, "surface:TANK".to_owned(), 0.25),
        (Mod::Defense, "surface:INFANTRY".to_owned(), 0.5),
        (Mod::Damage, "surface:INFANTRY".to_owned(), 0.1),
    ];
    assert_eq!(effect.mods, mods);
    assert_eq!(effect.damage, 0.0);
}

#[test]
fn lava_burns_by_the_last_group_that_burns() {
    let effect = surface_effect(&tables(), &["TANK", "INFANTRY"], 8);
    assert!(effect.mods.is_empty());
    assert_eq!((effect.damage, effect.delay), (4.0, 2.0));
}

#[test]
fn a_surface_below_zero_or_of_no_name_does_nothing() {
    assert_eq!(surface_effect(&tables(), &["TANK"], -1), Default::default());
    assert_eq!(surface_effect(&tables(), &["TANK"], 10), Default::default());
}
