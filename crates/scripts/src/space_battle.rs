//! The space world as the script host runs on it (`sim.js`'s `World`, which the reference's host reads as
//! `game.world`), with the object database its types come from.

use std::rc::Rc;

use game::RuleMode;
use xml::Database;

use crate::host::Battle;

/// A space battle: its world and the database its types come from.
#[derive(Debug)]
pub struct SpaceBattle {
    pub world: space::World,
    pub database: Rc<Database>,
}

impl Battle for SpaceBattle {
    fn time(&self) -> f64 {
        self.world.time
    }

    fn draw(&mut self) -> f64 {
        self.world.random.draw()
    }

    fn database(&self) -> Option<&Database> {
        Some(&self.database)
    }

    fn rules(&self) -> RuleMode {
        self.world.rules
    }
}
