use super::{CONSTANTS, load, units};
use crate::{Error, crc32};

#[test]
fn an_object_reads_its_values_as_the_rules_do() {
    let db = units(
        r#"<Units><SpaceUnit Name="Corellian_Corvette">
            <Max_Speed> 3.5 </Max_Speed>
            <Behavior>SELECTABLE, unit_ai</Behavior><Behavior>Hunt | SELECTABLE</Behavior>
            <Is_Bomber>No</Is_Bomber><Is_Escort> YES </Is_Escort><Is_Blank></Is_Blank>
            <Position_Offset>1, 2.5 x</Position_Offset>
            <Spawn>A, 2,, B ,3</Spawn><Spawn> , </Spawn>
            <Property_Flags>SmallShip | Gunship</Property_Flags>
        </SpaceUnit></Units>"#,
        &[],
    );
    let corvette = db.object_type(" corellian_CORVETTE ").unwrap();
    assert_eq!((corvette.tag(), corvette.name()), ("SpaceUnit", "Corellian_Corvette"));
    assert_eq!(corvette.str("max_speed"), "3.5");
    assert_eq!(corvette.num("Max_Speed"), Some(3.5));
    assert_eq!(corvette.num("Missing"), None);
    assert_eq!(corvette.list("Behavior"), ["SELECTABLE", "unit_ai", "Hunt", "SELECTABLE"]);
    assert_eq!(corvette.behaviors(), ["SELECTABLE", "UNIT_AI", "HUNT"]);
    assert_eq!((corvette.bool("Is_Bomber"), corvette.bool("Is_Escort")), (Some(false), Some(true)));
    assert_eq!((corvette.bool("Is_Blank"), corvette.has("Is_Blank"), corvette.has("Is_Bomber")), (None, false, true));
    let offset = corvette.vec("Position_Offset").unwrap();
    assert_eq!((offset[0], offset[1], offset[2].is_nan()), (1.0, 2.5, true));
    assert_eq!(corvette.tuples("Spawn"), [vec!["A", "2", "B", "3"]]);
    assert!(corvette.has_property(" gunship") && !corvette.has_property("") && !corvette.has_property("Gun"));
    assert!(db.object_type("").is_none());
}

#[test]
fn a_variant_takes_what_it_does_not_give_from_the_type_it_varies() {
    let db = units(
        r#"<Units>
            <SpaceUnit Name="Child"><Variant_Of_Existing_Type>Parent</Variant_Of_Existing_Type><Speed>2</Speed></SpaceUnit>
            <SpaceUnit Name="Parent"><Variant_Of_Existing_Type>Grandparent</Variant_Of_Existing_Type><Speed>1</Speed>
                <Armor>Heavy</Armor><Weapons><Fire>Laser</Fire></Weapons></SpaceUnit>
            <SpaceUnit Name="Grandparent"><Shield>50</Shield></SpaceUnit>
        </Units>"#,
        &[],
    );
    let child = db.object_type("Child").unwrap();
    assert_eq!((child.str("Speed"), child.str("Armor"), child.str("Shield")), ("2", "Heavy", "50"));
    assert_eq!(child.sub("weapons")[0].val("Fire"), Some("Laser"));
    assert!(child.sub("Missing").is_empty());
    assert_eq!(child.parent().unwrap().name(), "Parent");
}

#[test]
fn a_variant_that_would_make_a_loop_is_left_unlinked() {
    let db = units(
        r#"<Units>
            <Unit Name="A"><Variant_Of_Existing_Type>B</Variant_Of_Existing_Type></Unit>
            <Unit Name="B"><Variant_Of_Existing_Type>A</Variant_Of_Existing_Type></Unit>
            <Unit Name="Self"><Variant_Of_Existing_Type>Self</Variant_Of_Existing_Type></Unit>
        </Units>"#,
        &[],
    );
    assert_eq!(db.object_type("A").unwrap().parent().map(|parent| parent.name()), Some("B"));
    assert!(db.object_type("B").unwrap().parent().is_none());
    assert!(db.object_type("Self").unwrap().parent().is_none());
}

#[test]
fn a_later_object_of_a_name_takes_the_earlier_s_place_and_only_it_is_linked() {
    let db = units(
        r#"<Units>
            <Unit Name="First"/><Unit Name="Base"><Speed>9</Speed></Unit>
            <Unit Name="Twice"><Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type></Unit>
            <Unit Name="Third"/>
            <Unit Name="TWICE"><Armor>Light</Armor></Unit>
            <Unit><Speed>1</Speed></Unit><Unit Name=""/>
        </Units>"#,
        &[],
    );
    let names: Vec<&str> = db.types.iter().map(|object| object.name()).collect();
    assert_eq!(names, ["First", "Base", "TWICE", "Third"]);
    let twice = db.object_type("twice").unwrap();
    assert!(twice.parent().is_none());
    assert_eq!(twice.str("Speed"), "");
}

#[test]
fn a_value_list_wrapped_in_its_own_tag_is_still_read() {
    let db = units(
        r#"<SpaceUnits><SpaceUnit Name="Nested_Hardpoints_Test">
            <Space_Model_Name>Test.ALO</Space_Model_Name>
            <HardPoints>
              <HardPoints>HP_Test_Laser, HP_Test_Ion</HardPoints>
            </HardPoints>
          </SpaceUnit></SpaceUnits>"#,
        &[
            ("HardPointDataFiles.xml", "<Files><File>Hardpoints_Test.xml</File></Files>"),
            (
                "Hardpoints_Test.xml",
                r#"<Hardpoints>
                    <HardPoint Name="HP_Test_Laser"><Type>HARD_POINT_WEAPON_LASER</Type></HardPoint>
                    <HardPoint Name="HP_Test_Ion"><Type>HARD_POINT_WEAPON_ION_CANNON</Type></HardPoint>
                    <HardPoint Name="HP_Test_Ion_2"><Variant_Of_Existing_Type>HP_Test_Ion</Variant_Of_Existing_Type></HardPoint>
                  </Hardpoints>"#,
            ),
        ],
    );
    let unit = db.object_type("Nested_Hardpoints_Test").unwrap();
    assert_eq!(unit.list("HardPoints"), ["HP_Test_Laser", "HP_Test_Ion"]);
    assert_eq!(unit.sub("HardPoints").len(), 1);
    assert_eq!(db.hardpoint("HP_Test_Ion").unwrap().str("Type"), "HARD_POINT_WEAPON_ION_CANNON");
    assert_eq!(db.hardpoint("hp_test_ion_2").unwrap().str("Type"), "HARD_POINT_WEAPON_ION_CANNON");
}

#[test]
fn a_sound_event_takes_its_preset_s_values() {
    let db = units(
        "<Units/>",
        &[
            ("SFXEventFiles.xml", "<Files><File>SFX.xml</File></Files>"),
            (
                "SFX.xml",
                r#"<SFXEvents>
                    <SFXEvent Name="Laser"><Use_Preset>Preset_Loud</Use_Preset><Samples>laser.wav</Samples></SFXEvent>
                    <SFXEvent Name="Preset_Loud"><Volume>90</Volume></SFXEvent>
                  </SFXEvents>"#,
            ),
        ],
    );
    let laser = db.sfx.get("LASER").unwrap();
    assert_eq!((laser.str("Volume"), laser.str("Samples")), ("90", "laser.wav"));
}

#[test]
fn the_constants_give_the_armour_table() {
    let constants = r#"<GameConstants><Max_Players>8</Max_Players>
        <Damage_To_Armor_Mod>Damage_Laser, Armor_Heavy, 0.5</Damage_To_Armor_Mod>
        <Damage_To_Armor_Mod>Damage_Ion, Armor_Heavy</Damage_To_Armor_Mod>
        <Damage_To_Armor_Mod>Damage_Laser</Damage_To_Armor_Mod>
        <Damage_To_Armor_Mod>damage_laser, armor_heavy, 0.25</Damage_To_Armor_Mod>
    </GameConstants>"#;
    let db = load(&[("GameConstants.xml", constants)]).unwrap();
    assert_eq!(db.constants().num("max_players"), Some(8.0));
    assert_eq!(db.damage_mod("Damage_Laser", "Armor_Heavy"), 0.25);
    assert!(db.damage_mod("Damage_Ion", "Armor_Heavy").is_nan());
    assert_eq!(db.damage_mod("Damage_Laser", "Armor_Light"), 1.0);
    assert!(db.types.is_empty());
}

#[test]
fn the_game_cannot_be_read_without_its_constants() {
    assert_eq!(load(&[]).unwrap_err(), Error::NoConstants);
    assert_eq!(load(&[("GameConstants.xml", "<!-- none -->")]).unwrap_err(), Error::NoConstants);
}

#[test]
fn factions_come_from_their_list_or_else_the_two_files_of_the_game() {
    let factions = [
        ("Factions.xml", r#"<Factions><Faction Name="Empire"/></Factions>"#),
        ("Expansion_Factions.xml", r#"<Factions><Faction Name="Underworld"/></Factions>"#),
    ];
    let db = load(&[CONSTANTS, factions[0], factions[1]]).unwrap();
    let names: Vec<&str> = db.factions.iter().map(|faction| faction.name()).collect();
    assert_eq!(names, ["Empire", "Underworld"]);
    let listed = ("FactionFiles.xml", "<Files><Group><File> Expansion_Factions.xml </File></Group></Files>");
    let db = load(&[CONSTANTS, factions[0], factions[1], listed]).unwrap();
    assert!(db.faction("empire").is_none() && db.faction("UNDERWORLD").is_some());
}

#[test]
fn categories_are_read_from_their_enumeration_and_share_bits() {
    let db = units(
        r#"<Units><Unit Name="Gunboat"><CategoryMask>Corvette | Fighter</CategoryMask></Unit><Unit Name="None"/></Units>"#,
        &[(
            "Enum/GameObjectCategoryType.xml",
            "<GameObjectCategoryType><Fighter>1</Fighter><Bomber>0x2</Bomber><Corvette>5</Corvette><Bad>1.5</Bad><Capital>8</Capital></GameObjectCategoryType>",
        )],
    );
    assert_eq!((db.category_mask(" corvette"), db.category_mask("Bad"), db.category_mask("Frigate")), (5, 0, 0));
    let gunboat = db.object_type("Gunboat").unwrap();
    assert_eq!(gunboat.own_categories(), ["CORVETTE", "FIGHTER"]);
    assert_eq!(db.categories(&gunboat), ["CORVETTE", "FIGHTER"]);
    assert!(db.categories(&db.object_type("None").unwrap()).is_empty());
    assert!(db.is_category_list(&["Fighter", "BOMBER"]));
    assert!(!db.is_category_list(&["Fighter", "X_Wing"]) && !db.is_category_list(&[]));
}

#[test]
fn a_category_takes_every_category_sharing_a_bit_with_it() {
    let db = units(
        r#"<Units><Unit Name="Gunboat"><CategoryMask>Corvette</CategoryMask></Unit></Units>"#,
        &[("Enum/GameObjectCategoryType.xml", "<E><Fighter>1</Fighter><Bomber>2</Bomber><Corvette>5</Corvette></E>")],
    );
    assert_eq!(db.categories(&db.object_type("Gunboat").unwrap()), ["CORVETTE", "FIGHTER"]);
}

#[test]
fn a_type_is_found_by_the_crc_of_its_name() {
    assert_eq!(crc32("A"), 0xd3d9_9e8b);
    let db = units(r#"<Units><Unit Name="X_Wing"/></Units>"#, &[]);
    assert_eq!(db.type_by_crc(crc32("X_WING")).unwrap().name(), "X_Wing");
    assert!(db.type_by_crc(crc32("X_Wing")).is_none());
}

#[test]
fn a_unit_for_sale_needs_a_ground_base_unless_it_names_a_level() {
    let db = units(
        r#"<Units>
            <Unit Name="Bought"><Build_Cost_Credits>500</Build_Cost_Credits></Unit>
            <Unit Name="Both"><Build_Cost_Credits>-1</Build_Cost_Credits><Required_Ground_Base_Level>2</Required_Ground_Base_Level><Required_Star_Base_Level>3</Required_Star_Base_Level></Unit>
            <Unit Name="Space"><Build_Cost_Credits>500</Build_Cost_Credits><Required_Star_Base_Level>3</Required_Star_Base_Level></Unit>
            <Unit Name="Hero"><Build_Cost_Credits>500</Build_Cost_Credits><Is_Named_Hero> Yes </Is_Named_Hero></Unit>
            <Unit Name="Structure"><Build_Cost_Credits>500</Build_Cost_Credits><Behavior>Dummy_Ground_Structure</Behavior></Unit>
            <Unit Name="Free"/>
        </Units>"#,
        &[],
    );
    let levels = |name: &str| {
        let object = db.object_type(name).unwrap();
        (object.num("Required_Ground_Base_Level"), object.num("Required_Star_Base_Level"))
    };
    assert_eq!(levels("Bought"), (Some(1.0), None));
    assert_eq!(levels("Both"), (Some(2.0), Some(0.0)));
    assert_eq!(levels("Space"), (None, Some(3.0)));
    assert_eq!(levels("Hero"), (None, None));
    assert_eq!(levels("Structure"), (None, None));
    assert_eq!(levels("Free"), (None, None));
}

#[test]
fn own_blocks_leave_out_the_parents() {
    let db = units(
        r#"<Units>
            <SpaceUnit Name="Base"><Abilities><Blast_Ability Name="Cannon"/></Abilities></SpaceUnit>
            <SpaceUnit Name="Plain"><Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type></SpaceUnit>
            <SpaceUnit Name="Own"><Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type>
              <ABILITIES><Laser_Defense_Ability Name="Defence"/></ABILITIES>
              <abilities><Stealth_Ability Name="Cloak"/></abilities>
            </SpaceUnit>
          </Units>"#,
        &[],
    );
    let plain = db.object_type("Plain").unwrap();
    assert!(plain.record().own_blocks("Abilities").is_empty());
    assert_eq!(plain.sub("Abilities").len(), 1);
    let own = db.object_type("Own").unwrap();
    let names: Vec<&str> =
        own.record().own_blocks("abilities").iter().map(|block| block.children[0].tag.as_str()).collect();
    assert_eq!(names, ["Laser_Defense_Ability", "Stealth_Ability"]);
}
