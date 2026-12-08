//! What the space search reads of the game's data, from the reference's `pathfind.js`: its constants (`Pathfinder`'s
//! constructor), a type's space layers (`layerMask`) and where a structure's obstacle stands off its centre
//! (`offsetOf`); and from `pathcore.js`, how far a ship or structure reaches (`ext`).

use crate::geometry::Extent;
use crate::scene::{Constants, or};
use core::f64::consts::PI;
use js::{is_space, max};
use xml::Object;

/// Every space layer (`ALL_LAYERS`).
pub const ALL_LAYERS: u32 = 15;
/// The layers asteroids can harm (`ASTEROID_LAYERS`): frigates, capital ships and super capital ships.
pub const ASTEROID_LAYERS: [u32; 3] = [2, 4, 8];
/// The space layers by name, as bits (`LAYER_BITS`).
const LAYER_BITS: [(&str, u32); 4] = [("CORVETTE", 1), ("FRIGATE", 2), ("CAPITAL", 4), ("SUPERCAPITAL", 8)];

impl Constants {
    /// The search's constants from the game's, each its default where the game gives no finite number, and at least
    /// one try (`Pathfinder`'s constructor).
    pub fn read(game: &Object<'_>) -> Self {
        let number = |key: &str, fallback: f64| game.num(key).unwrap_or(fallback);
        Self {
            max_expansions: number("SpacePathfindMaxExpansions", 3500.0),
            coefficient: number("CurrentPathCostCoefficientSpace", 0.66),
            min_obstacle: number("MinObstacleCostSpace", 15.0),
            expansion_distance: number("XYExpansionDistanceSpace", 300.0),
            rotations: number("MaxRotationsSpace", 24.0),
            tries: max(1.0, number("SpacePathingTries", 6.0)),
            expansion_growth: number("SpacePathFailureMaxExpansionsCoefficient", 1.7),
            rotation_increment: number("SpacePathFailureRotationExpansionIncrement", 0.5),
            forward_increment: number("SpacePathFailureForwardExpansionIncrement", 0.5),
            occupation: number("OccupationRadiusCoefficientSpace", 1.2),
            static_bonus: number("SpaceStaticObstacleAvoidanceBonusDistance", 0.0),
            wait_cost: number("WaitOperatorCostCoefficient", 0.8),
            wait_distance: number("WaitOperatorBaseFrameTime", 100.0) * number("WaitOperatorSpeedCoefficient", 0.2),
            slow: number("WaitOperatorSpeedCoefficient", 0.2),
            cutoff: number("SpacePathFailureDistanceCutoffCoefficient", 0.25),
            off_map: number("OffMapCostPenalty", 20.0),
            horizon: number("SpaceObjectTrackingInterval", 90.0) / 30.0 * number("SpaceObjectTrackingTreeCount", 45.0),
            align: number("SpecialAlignedOperatorBonus", 0.6),
            match_face: number("MatchFacingDeltaSpace", 10.0) * PI / 180.0,
            penalty_180: number("FinalFacing180Penalty", 1.5),
        }
    }
}

/// How far apart the rings round a taken goal are: DestinationSearchRadiusIncrementSpace, 50 where the game gives no
/// finite number, and 10 at least (`Pathfinder`'s constructor).
pub fn ring_step(game: &Object<'_>) -> f64 {
    max(10.0, game.num("DestinationSearchRadiusIncrementSpace").unwrap_or(50.0))
}

/// A type's space layers as bits: each name its Space_Layer gives, in any case, between bars, commas and white space;
/// every layer where it names none (`layerMask`).
pub fn layer_mask(object: &Object<'_>) -> u32 {
    let names = object.str("Space_Layer").to_uppercase();
    let words = names.split(|character: char| matches!(character, '|' | ',') || is_space(character));
    let bit = |word: &str| LAYER_BITS.iter().find(|(name, _)| *name == word).map_or(0, |&(_, bit)| bit);
    let mask = words.fold(0, |mask, word| mask | bit(word));
    if mask == 0 { ALL_LAYERS } else { mask }
}

/// The scale a ship or structure's reach and offset are taken at: its own, else its type's Scale_Factor, else 1. Its
/// own counts as none where 0 or not a number, as JavaScript's `||` reads it (`o.scale || t.num('Scale_Factor', 1) ||
/// 1`).
pub fn path_scale(own: f64, object: &Object<'_>) -> f64 {
    or(own, or(object.num("Scale_Factor").unwrap_or(1.0), 1.0))
}

/// Where a structure's obstacle stands off its centre, along and across its facing, scaled: the first two numbers of
/// its Space_Obstacle_Offset, read as `Number` reads each part between runs of commas and white space, those not
/// finite left out. None where there are fewer than two, or both are 0 (`offsetOf`). A leading comma makes an empty
/// part, which reads as 0.
pub fn obstacle_offset(object: &Object<'_>, own_scale: f64) -> Option<[f64; 2]> {
    let text = object.str("Space_Obstacle_Offset");
    let parts: Vec<&str> = text.split(|character: char| character == ',' || is_space(character)).collect();
    let last = parts.len() - 1;
    // A run of separators parts the text once: the empty parts inside a run are not parts.
    let runs = parts.into_iter().enumerate().filter(|&(at, part)| at == 0 || at == last || !part.is_empty());
    let numbers: Vec<f64> = runs.map(|(_, part)| js::number(part)).filter(|number| number.is_finite()).collect();
    let scale = path_scale(own_scale, object);
    match numbers[..] {
        [along, across, ..] if along != 0.0 || across != 0.0 => Some([along * scale, across * scale]),
        _ => None,
    }
}

/// What sizes a ship or structure for the search, besides its type (`ext`'s `o`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub structure: bool,
    /// The scale it is drawn at: none where 0 or not a number.
    pub scale: f64,
    /// Its model's box, the least corner then the most, across x and y (`model.box`), once its model is read.
    pub model_box: Option<[[f64; 2]; 2]>,
    /// Half its collision meshes' box, along and across (`extBox`), once its model is read.
    pub collision_half: Option<[f64; 2]>,
    /// Its radius: none where 0 or not a number.
    pub radius: f64,
}

/// How far a ship or structure reaches, scaled (`ext`). A structure reaches as far every way: its soft footprint
/// radius, else its obstacle radius, else the farthest side of its model's box, else its radius or 40; 4 at least. A
/// ship reaches its hard extents, else half its collision box, else half its model's box, else 0. The reference keeps
/// the first it works out on the object (`pathExt`), and gives it ever after.
pub fn path_extent(body: &Body, object: &Object<'_>) -> Extent {
    let scale = path_scale(body.scale, object);
    let number = |key: &str| object.num(key).unwrap_or(0.0);
    if body.structure {
        let soft = number("Custom_Soft_Footprint_Radius");
        let obstacle = number("Space_Obstacle_Radius");
        let reach = if soft > 0.0 {
            soft
        } else if obstacle > 0.0 {
            obstacle
        } else if let Some([least, most]) = body.model_box {
            max(max(max(most[0].abs(), least[0].abs()), most[1].abs()), least[1].abs())
        } else {
            or(body.radius, 40.0)
        };
        let radius = max(4.0, reach * scale);
        return Extent { long: radius, wide: radius, radius };
    }
    let model_half = body.model_box.map(|[least, most]| [(most[0] - least[0]) * 0.5, (most[1] - least[1]) * 0.5]);
    let half = body.collision_half.or(model_half);
    let reach = |hard: f64, axis: usize| {
        if hard > 0.0 { hard * scale } else { half.map_or(0.0, |half| half[axis] * scale) }
    };
    let long = reach(number("Custom_Hard_XExtent"), 0);
    let wide = reach(number("Custom_Hard_YExtent"), 1);
    Extent { long, wide, radius: max(long, wide) }
}
