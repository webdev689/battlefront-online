//! Why a space unit's ability could not be used (`abilities.js`'s `useAbility` answers), in the reference's words.

/// Why a unit's ability could not be used (`useAbility`'s answers), in the reference's words by
/// [`Refusal::message`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refusal {
    NoSuchAbility,
    /// A campaign's black market holds it back.
    MustBeBought,
    /// A story switched it off.
    NotAvailable,
    GravityWellDestroyed,
    /// A nebula holds the unit's abilities, while it is in one and for a time after.
    InNebula,
    LeftNebula,
    /// A defence, while ions stun the unit or an ion storm holds its shields.
    IonStunned,
    InIonStorm,
    /// It recharges for so many whole seconds more.
    Recharging(f64),
    SelectEnemy,
    InvalidTarget,
    OutOfRange,
    SelectLocation,
    NotReady,
}

impl Refusal {
    #[must_use]
    pub fn message(self) -> String {
        let words = match self {
            Self::NoSuchAbility => "No such ability",
            Self::MustBeBought => "Must be bought on the Black Market",
            Self::NotAvailable => "Not available",
            Self::GravityWellDestroyed => "The gravity well is destroyed",
            Self::InNebula => "Abilities do not work inside a nebula",
            Self::LeftNebula => "Abilities are still recovering from the nebula",
            Self::IonStunned => "Disabled by an ion stun",
            Self::InIonStorm => "Shields do not work inside an ion storm",
            Self::Recharging(seconds) => return format!("Recharging ({}s)", seconds_text(seconds)),
            Self::SelectEnemy => "Select an enemy target",
            Self::InvalidTarget => "Cannot be used on that target",
            Self::OutOfRange => "Out of range",
            Self::SelectLocation => "Select a location",
            Self::NotReady => "Not ready",
        };
        words.to_owned()
    }
}

/// A whole number of seconds above 0 as JavaScript writes it: in full below 10²¹, else as a power of ten (`1e+21`);
/// `Infinity` past every number.
fn seconds_text(seconds: f64) -> String {
    if seconds.is_infinite() {
        "Infinity".to_owned()
    } else if seconds < 1e21 {
        format!("{seconds}")
    } else {
        format!("{seconds:e}").replacen('e', "e+", 1)
    }
}
