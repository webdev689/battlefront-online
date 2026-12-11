use std::collections::BTreeMap;

use xml::{AnimationCue, LandTables, terrain};

/// The tables of the files given by their names under Data/XML.
fn tables(files: &[(&str, &str)]) -> LandTables {
    let files: BTreeMap<String, Vec<u8>> =
        files.iter().map(|(name, text)| (format!("Data/XML/{name}"), text.as_bytes().to_vec())).collect();
    LandTables::load(&|path| files.get(path).cloned())
}

#[test]
fn no_files_give_empty_tables_and_the_radar_s_own_fog() {
    let tables = tables(&[]);
    assert!(tables.surface.is_empty() && tables.weather.is_empty() && tables.moves.is_empty());
    assert_eq!(tables.radar.fog, [10.0, 10.0, 10.0, 100.0]);
}

#[test]
fn a_surface_kind_reads_none_as_no_effect_and_a_group_finds_its_bones_in_its_kinds() {
    let tables = tables(&[(
        "SurfaceFX.xml",
        r#"<Empty/><SurfaceFX><Group name="Tank_Fx">
            <Surface name="MUD"><Decal_Name>NONE</Decal_Name><Speed_Mod>-0.25</Speed_Mod><Particle_Name>Splash</Particle_Name></Surface>
            <Surface name="Lava"><Terrain_Damage>5</Terrain_Damage><Dynamic_Track_Right_Bone>right</Dynamic_Track_Right_Bone></Surface>
        </Group></SurfaceFX>"#,
    )]);
    let group = &tables.surface["TANK_FX"];
    let mud = &group.kinds["mud"];
    assert_eq!((mud.decal.as_str(), mud.particle.as_str(), mud.speed), ("", "Splash", -0.25));
    assert_eq!(group.kinds["lava"].damage, 5.0);
    assert_eq!(group.bones, ["right"]);
}

#[test]
fn weather_sorts_its_changes_by_how_their_tags_start() {
    let tables = tables(&[(
        "WeatherModifiers.xml",
        r#"<Weather><Modifier name="Rain">
            <SIGHT_RANGE_MOD name="infantry">0.5</SIGHT_RANGE_MOD><Max_Speed name="tank">2</Max_Speed>
            <Speed_Mod name="tank">0.75</Speed_Mod><Speed_Mod>0.1</Speed_Mod><Display_Text> Rainy </Display_Text>
        </Modifier></Weather>"#,
    )]);
    let rain = &tables.weather["rain"];
    assert_eq!(rain.sight["INFANTRY"], 0.5);
    assert_eq!(rain.speed.len(), 1);
    assert_eq!(rain.speed["TANK"], 0.75);
    assert_eq!(rain.display, "Rainy");
}

#[test]
fn a_scenario_keeps_its_phases_within_their_least_lengths() {
    let tables = tables(&[(
        "WeatherScenarios.xml",
        r#"<S><Scenario name="Storm" emitter_name="rain_emitter"><Phase><Duration>0.5</Duration><Ease_Out_Duration>0</Ease_Out_Duration></Phase>
           <Note/></Scenario></S>"#,
    )]);
    let storm = &tables.scenarios["STORM"];
    assert_eq!(storm.emitter, "rain_emitter");
    assert_eq!(storm.phases.len(), 1);
    let phase = &storm.phases[0];
    assert_eq!((phase.name.as_str(), phase.seconds, phase.ease), ("clear", 1.0, 0.1));
}

#[test]
fn a_difficulty_is_named_without_its_default_ending() {
    let tables = tables(&[(
        "DifficultyAdjustments.xml",
        r#"<D><Adjust Name="Hard_DEFAULT"><Damage_Multiplier>1.5</Damage_Multiplier></Adjust></D>"#,
    )]);
    assert_eq!(tables.difficulty["hard"].damage, 1.5);
    assert_eq!(tables.difficulty["hard"].health, 1.0);
}

#[test]
fn a_decal_takes_its_size_and_slots_from_lists_of_numbers() {
    let tables = tables(&[(
        "TerrainDecalFX.xml",
        r#"<D><Decal Name="scorch"><Scale>15</Scale><UV_Slot>0,1 2 3 4</UV_Slot><Permanent>True</Permanent><Render_Mode>bump</Render_Mode></Decal></D>"#,
    )]);
    let scorch = &tables.decals["SCORCH"];
    assert_eq!((scorch.width, scorch.height), (15.0, 15.0));
    assert_eq!(scorch.slots, [[0.0, 1.0], [2.0, 3.0]]);
    assert!(scorch.keeps && scorch.bump && !scorch.additive);
}

#[test]
fn a_movement_class_is_the_kinds_of_ground_it_names() {
    let tables = tables(&[(
        "MovementClassTypeDefs.xml",
        "<M><Infantry>Clear | steep|INFANTRYONLY</Infantry><Nothing>none</Nothing></M>",
    )]);
    assert_eq!(tables.moves["INFANTRY"], terrain::CLEAR | terrain::STEEP | terrain::INFANTRY_ONLY);
    assert!(!tables.moves.contains_key("NOTHING"));
}

#[test]
fn animation_events_are_timed_in_hundredths_of_a_frame() {
    let tables =
        tables(&[("AnimationSFXMaps.txt", "SOUND walk_00 300 SFX_Step\nsurface Walk_00 60 Dust foot\nNOTE a b c\n")]);
    let events = &tables.animation_events["WALK_00"];
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].time, 0.1);
    assert_eq!(events[0].what, AnimationCue::Sound("SFX_Step".to_owned()));
    assert_eq!(events[1].what, AnimationCue::Surface { surface: "Dust".to_owned(), bone: "foot".to_owned() });
}

#[test]
fn the_radar_reads_colour_sets_outside_comments() {
    let tables = tables(&[(
        "RadarMap.xml",
        r#"<Radar><!-- <Land_FOW_Color>1,1,1,1</Land_FOW_Color> --><Passability_Color_Settings name="Land">
            <Color name="passability_water">0,0,x,255</Color></Passability_Color_Settings>
            <Land_FOW_Color>20,30,40,50</Land_FOW_Color></Radar>"#,
    )]);
    assert_eq!(tables.radar.sets["LAND"]["water"], [0.0, 0.0, 0.0, 255.0]);
    assert_eq!(tables.radar.fog, [20.0, 30.0, 40.0, 50.0]);
}

#[test]
fn lightning_orders_its_ranges_and_scales_its_colours() {
    let tables = tables(&[(
        "LightningEffectTypes.xml",
        r#"<L><Bolt name="blue"><Width_Min>4</Width_Min><Width_Max>2</Width_Max><Color_End>255,0</Color_End></Bolt></L>"#,
    )]);
    let blue = &tables.lightning["BLUE"];
    assert_eq!(blue.width, [2.0, 4.0]);
    assert_eq!(blue.to, [1.0, 0.0]);
    assert_eq!(blue.texture, "lightning_default.tga");
}
