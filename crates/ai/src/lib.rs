//! The computer players, as the reference's AI files give them ([`GalacticForces`]): so far the galactic AI's picture
//! of forces, what a weighted type list finds at a planet ([`types_present`]), its network of routes
//! ([`GalacticNetwork`]), how its fleets may move ([`AiRoute`], [`reach_list`]), its budget ([`GalacticBudget`]) and
//! the equations every AI reads ([`parse`], [`Reason`]). The strategic weights they stand on are the galaxy's
//! (`galaxy::strategic_power`), as auto-resolve reads them too.

mod budget;
mod equations;
mod forces;
mod network;
mod route;
mod type_list;

pub use budget::{BudgetRow, Category, GalacticBudget};
pub use equations::{
    Equations, Expression, Parameter, Reason, Senses, Word, category_parameter, parse, type_parameter,
};
pub use forces::{ForceEntry, ForceObject, ForceUnit, GalacticForces, Side};
pub use network::{GalacticNetwork, Matrix, Row, Seen};
pub use route::{AiRoute, STATUSES, hostile_place, reach_list, status_of};
pub use type_list::{Listed, types_present};
