//! Story power switches in battle, as the reference keeps them.

use tactical::BattlePowers;

#[test]
fn a_story_switches_a_factions_ability_of_a_type() {
    let mut powers = BattlePowers::new();
    // Names are matched in any case, spacing around them aside; one with no faction sets nothing.
    assert!(powers.set("Empire", "TIE_Fighter", "Turbo", true));
    assert!(!powers.set(" EMPIRE", "tie_fighter ", "turbo", true));
    assert!(!powers.set("", "TIE_Fighter", "Turbo", true));
    assert!(!powers.on("empire", "TIE_FIGHTER", "TURBO", true));
    assert!(!powers.on("Rebel", "TIE_Fighter", "Turbo", false));
    assert!(!powers.on("Empire", "TIE_Fighter", "Shields", false));
    assert!(powers.set("Empire", "TIE_Fighter", "Turbo", false));
    assert!(!powers.switched_off("Empire", "TIE_Fighter", "Turbo"));
    // The type and ability are joined by a bar, so a bar in either meets the other's, as in the reference.
    assert!(powers.set("Empire", "A|B", "C", true));
    assert!(!powers.on("Empire", "A", "B|C", true));
    assert!(!powers.switched_off("Empire", "A", ""));
}
