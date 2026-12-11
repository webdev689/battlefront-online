//! The computer players, as the reference's AI files give them ([`GalacticForces`]): so far the galactic AI's picture
//! of forces, what a weighted type list finds at a planet ([`types_present`]), its network of routes
//! ([`GalacticNetwork`]), how its fleets may move ([`AiRoute`], [`reach_list`]), its budget ([`GalacticBudget`]) and
//! the equations every AI reads ([`parse`], [`Reason`]). The strategic weights they stand on are the galaxy's
//! (`galaxy::strategic_power`), as auto-resolve reads them too.

mod brain;
mod brain_text;
mod budget;
mod equations;
mod forces;
mod network;
mod players;
mod route;
mod space_mind;
mod space_perceive;
mod space_view;
mod type_list;

pub use brain::{
    AiData, AiFiles, Brain, EQUATION_FILES, GOAL_SETS, GoalDefinition, Switch, Template, goal_functions, hash_order,
    read_brain,
};
pub use budget::{BudgetRow, Category, GalacticBudget};
pub use equations::{
    Equations, Expression, Parameter, Reason, Senses, Word, category_parameter, parse, type_parameter,
};
pub use forces::{ForceEntry, ForceObject, ForceUnit, GalacticForces, Side};
pub use network::{GalacticNetwork, Matrix, Row, Seen};
pub use players::{Adjustment, AiPlayer, adjustment_key, difficulty_adjustment, extension, level};
pub use route::{AiRoute, STATUSES, hostile_place, reach_list, status_of};
pub use space_mind::{Side as SpaceSide, SpaceMind};
pub use space_perceive::Spread;
pub use space_view::{
    SPACE_EQUATION_FILES, SPACE_GOAL_SETS, SpaceField, SpacePlayer, SpaceRetreat, SpaceTarget, SpaceTeam, SpaceUnit,
    SpaceView,
};
pub use type_list::{Listed, types_present};
