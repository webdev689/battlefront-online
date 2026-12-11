//! Choosing a foe and the damage units track (`reference/land/targeting.mjs`): each case's database, priority sets,
//! world, squads and units made, then each step taken in turn, every ask's answer, and each unit's damage track,
//! rethink time and anti-air, with the random stream's draws, compared.

use std::collections::{BTreeMap, BTreeSet};

use game::Random;
use land::{Among, Attacker, GunAim, LandSetup, LandWorld, Ranks, Turret, UnitKind};
use maps::{Ground, Terrain};
use serde_json::Value;
use xml::{Database, PrioritySets};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn terrain(size: usize) -> Terrain {
    Terrain {
        size,
        width: 0,
        depth: 0,
        shade: vec![0; size * size],
        heights: vec![0.0; size * size],
        layer_index: vec![0; size * size],
        layers: vec![layer("grass.dds")],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn priority_sets(texts: &Value) -> PrioritySets {
    let bytes = |text: &str| -> Vec<u8> { text.chars().map(|character| character as u8).collect() };
    PrioritySets::load(&|path: &str| texts.get(path).map(|text| bytes(self::text(text))))
}

fn kind(name: &str) -> UnitKind {
    match name {
        "INFANTRY" => UnitKind::Infantry,
        "AIR" => UnitKind::Air,
        "STRUCTURE" => UnitKind::Structure,
        _ => UnitKind::Vehicle,
    }
}

fn place_of(database: &Database, name: &Value) -> usize {
    database.object_type(text(name)).expect("a type of the case").place()
}

fn world(database: &Database, terrain: &Terrain, case: &Value) -> LandWorld {
    let setup = LandSetup {
        factions: list(&case["factions"]).iter().map(|faction| text(faction).to_owned()).collect(),
        teams: (!case["teams"].is_null()).then(|| numbers(&case["teams"]).iter().map(|&team| team as i32).collect()),
        ..LandSetup::default()
    };
    let mut world = LandWorld::new(database, terrain, &setup);
    world.fog_on = flag(&case["fog"]);
    world.priority_sets = priority_sets(&case["files"]);
    for given in list(&case["squads"]) {
        let mut squad = world.make_squad(place_of(database, &given["type"]), number(&given["side"]) as i32);
        (squad.native, squad.full) = (flag(&given["native"]), number(&given["full"]));
        world.squads.push(squad);
    }
    for given in list(&case["units"]) {
        let id = world.add_unit(place_of(database, &given["type"]), number(&given["side"]) as i32);
        let squad = usize::try_from(number(&given["squad"]) as i64).ok();
        let squad_id = squad.map(|at| world.squads[at].id);
        let unit = world.unit_mut(id).expect("the unit just made");
        (unit.x, unit.y, unit.z, unit.aim_z) = (number(&given["x"]), number(&given["y"]), 0.0, 6.0);
        (unit.dead, unit.flies, unit.structure, unit.cloaked, unit.inside) = (
            flag(&given["dead"]),
            flag(&given["flies"]),
            flag(&given["structure"]),
            flag(&given["cloaked"]),
            flag(&given["inside"]),
        );
        (unit.retreating, unit.untargetable, unit.limbo, unit.no_opportunity) = (
            flag(&given["retreating"]),
            flag(&given["untargetable"]),
            flag(&given["limbo"]),
            flag(&given["noOpportunity"]),
        );
        unit.confuse_until = Some(number(&given["confuseUntil"])).filter(|until| !until.is_nan());
        (unit.hit_radius, unit.max_health, unit.health) =
            (number(&given["hitRadius"]), number(&given["maxHealth"]), number(&given["health"]));
        (unit.max_shield, unit.shield, unit.heading) =
            (number(&given["maxShield"]), number(&given["shield"]), number(&given["heading"]));
        unit.kind = kind(text(&given["kind"]));
        (unit.speed, unit.turn, unit.rooted, unit.setup) =
            (number(&given["speed"]), number(&given["turn"]), flag(&given["rooted"]), flag(&given["setup"]));
        unit.armed = flag(&given["armed"]);
        unit.turret = (!given["turret"].is_null())
            .then(|| Turret { extent: number(&given["turret"][0]), yaw: number(&given["turret"][1]) });
        unit.ranks = (!given["ranks"].is_null()).then(|| Ranks {
            vehicle: 9999.0,
            infantry: 9999.0,
            air: number(&given["ranks"]),
            other: 9999.0,
        });
        if flag(&given["walking"]) {
            unit.path = vec![paths::LandPoint { x: 0.0, y: 0.0 }];
        }
        unit.priority_set = (!given["prioSet"].is_null()).then(|| text(&given["prioSet"]).to_owned());
        unit.stickiness = (!given["stickiness"].is_null()).then(|| number(&given["stickiness"]));
        unit.squad = squad_id;
        if let Some(at) = squad {
            world.squads[at].members.push(id);
        }
    }
    world
}

fn gun(given: &Value) -> GunAim {
    GunAim {
        spare: list(&given["spare"]).iter().map(|kind| text(kind).to_owned()).collect::<BTreeSet<_>>(),
        turret: flag(&given["turret"]),
        cone: number(&given["cone"]),
        facing: number(&given["facing"]),
        on_head: flag(&given["onHead"]),
    }
}

fn truth(value: bool) -> f64 {
    f64::from(u8::from(value))
}

/// An answer that is a unit, by its place in the list; -1 for none.
fn place(world: &LandWorld, id: Option<u32>) -> f64 {
    id.and_then(|id| world.units.iter().position(|unit| unit.id == id)).map_or(-1.0, |at| at as f64)
}

struct Asked<'a> {
    world: &'a mut LandWorld,
    database: &'a Database,
    random: &'a mut Random,
    guns: &'a [GunAim],
}

impl Asked<'_> {
    fn id(&self, value: &Value) -> u32 {
        self.world.units[whole(value)].id
    }

    fn ids(&self, value: &Value) -> Vec<u32> {
        list(value).iter().map(|at| self.id(at)).collect()
    }

    fn gun(&self, ask: &Value) -> Option<&GunAim> {
        usize::try_from(number(&ask["gun"]) as i64).ok().map(|at| &self.guns[at])
    }

    /// The port's answer to an ask, as numbers.
    fn answer(&mut self, ask: &Value) -> Vec<f64> {
        let database = self.database;
        let units = &ask["units"];
        let unit = |at: usize| units.get(at).map_or(0, whole);
        match text(&ask["kind"]) {
            "near" => {
                let found = self.world.foes_near(number(&ask["at"][0]), number(&ask["at"][1]), number(&ask["reach"]));
                found.into_iter().map(|id| place(self.world, Some(id))).collect()
            }
            "edge" => vec![self.world.edge_most()],
            "enemy" => {
                let (first, second) = (&self.world.units[unit(0)], &self.world.units[unit(1)]);
                vec![
                    truth(self.world.enemy(first, second)),
                    truth(self.world.target_enemy(database, first, second)),
                    truth(self.world.barred(database, first, second)),
                ]
            }
            "share" => vec![self.world.health_share(&self.world.units[unit(0)])],
            "fire" => {
                let (shooter, target) = (&self.world.units[unit(0)], &self.world.units[unit(1)]);
                vec![truth(LandWorld::can_fire_now(database, shooter, target, self.gun(ask)))]
            }
            "beats" => {
                let world = &*self.world;
                let (shooter, new, current) = (&world.units[unit(0)], &world.units[unit(1)], &world.units[unit(2)]);
                vec![truth(world.beats(database, shooter, new, current, self.gun(ask)))]
            }
            "pick" => {
                let (shooter, among, skip) = (self.id(&units[0]), self.ids(&ask["among"]), self.ids(&ask["skip"]));
                let gun = self.gun(ask).cloned();
                let found = self.world.pick_foe(
                    database,
                    shooter,
                    &among,
                    number(&ask["reach"]),
                    gun.as_ref(),
                    &skip,
                    flag(&ask["auto"]),
                );
                vec![place(self.world, found)]
            }
            "nearest" => {
                let (shooter, among) = (self.id(&units[0]), self.ids(&ask["among"]));
                let gun = self.gun(ask).cloned();
                let among = if flag(&ask["all"]) { Among::All } else { Among::Given(&among) };
                let found = self.world.nearest_foe(database, shooter, among, number(&ask["reach"]), gun.as_ref());
                vec![place(self.world, found)]
            }
            "track" => {
                let from = usize::try_from(number(&units[1]) as i64).ok().map(|at| self.world.units[at].id);
                let target = self.id(&units[0]);
                self.world.track_damage(database, self.random, target, number(&ask["damage"]), from);
                Vec::new()
            }
            "attacked" => {
                let by = whole(&ask["by"][1]);
                let attacker = if text(&ask["by"][0]) == "squad" {
                    Attacker::Squad(self.world.squads[by].id)
                } else {
                    Attacker::Unit(self.world.units[by].id)
                };
                let target = self.id(&units[0]);
                vec![truth(self.world.attacked_by(database, target, attacker))]
            }
            "kill" => {
                let target = self.id(&units[0]);
                vec![self.world.time_to_kill(database, target)]
            }
            "sticky" => {
                let (shooter, target) = (self.id(&units[0]), self.id(&units[1]));
                vec![truth(self.world.sticky(database, shooter, target))]
            }
            _ => {
                let (shooter, target) = (self.id(&units[0]), self.id(&units[1]));
                let gun = self.gun(ask).cloned();
                let kept =
                    self.world.rethink(database, self.random, shooter, target, number(&ask["reach"]), gun.as_ref());
                vec![place(self.world, Some(kept))]
            }
        }
    }
}

/// The reference's answer to an ask, as numbers.
fn reference_answer(ask: &Value) -> Vec<f64> {
    let answer = &ask["answer"];
    match answer {
        Value::Null => Vec::new(),
        Value::Bool(value) => vec![truth(*value)],
        Value::Array(values) => {
            values.iter().map(|value| value.as_bool().map_or_else(|| number(value), truth)).collect()
        }
        _ => vec![number(answer)],
    }
}

fn compare_units(tally: &mut Tally, index: usize, world: &LandWorld, step: &Value) {
    let units = list(&step["units"]);
    for (unit, reference) in world.units.iter().zip(units) {
        let track = &reference["track"];
        tally.number(index, "tracks", truth(unit.damage_track.is_some()), truth(!track.is_null()));
        if let Some(port) = &unit.damage_track
            && !track.is_null()
        {
            tally.number(index, "taken", port.taken, number(&track[0]));
            tally.number(index, "rate", port.rate, number(&track[1]));
            tally.number(index, "next", port.next, number(&track[2]));
            let reference_by: BTreeMap<Attacker, f64> = list(&track[3])
                .iter()
                .map(|entry| {
                    let at = whole(&entry[1]);
                    let key = if text(&entry[0]) == "squad" {
                        Attacker::Squad(world.squads[at].id)
                    } else {
                        Attacker::Unit(world.units[at].id)
                    };
                    (key, number(&entry[2]))
                })
                .collect();
            tally.number(index, "attackers", port.by.len() as f64, reference_by.len() as f64);
            for (key, done) in &port.by {
                tally.number(index, "attacker's damage", *done, reference_by.get(key).copied().unwrap_or(f64::NAN));
            }
        }
        tally.number(index, "rethink at", unit.rethink_at.unwrap_or(f64::NAN), number(&reference["rethinkAt"]));
        let anti_air = &reference["antiAir"];
        let reference_anti_air = if anti_air.is_null() { -1.0 } else { truth(flag(anti_air)) };
        tally.number(index, "anti-air", unit.anti_air.map_or(-1.0, truth), reference_anti_air);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let raised = Ground::default();
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let terrain = terrain(whole(&case["size"]));
        let mut world = world(&database, &terrain, case);
        let mut random = Random::seeded(whole(&case["seed"]) as u32);
        let guns: Vec<GunAim> = list(&case["guns"]).iter().map(gun).collect();
        for step in list(&case["steps"]) {
            world.time += number(&step["dt"]);
            for moved in list(&step["moves"]) {
                let unit = &mut world.units[whole(&moved[0])];
                (unit.x, unit.y) = (number(&moved[1]), number(&moved[2]));
            }
            for died in list(&step["deaths"]) {
                let unit = &mut world.units[whole(died)];
                unit.dead = !unit.dead;
            }
            for flown in list(&step["flights"]) {
                let unit = &mut world.units[whole(flown)];
                unit.flies = !unit.flies;
            }
            world.calm_sides = numbers(&step["calm"]).iter().map(|&side| side as i32).collect();
            world.ai_suspended = flag(&step["suspended"]);
            if flag(&step["look"]) {
                world.team_sight(&database, &terrain, &raised);
            }
            for ask in list(&step["asks"]) {
                let mut asked = Asked { world: &mut world, database: &database, random: &mut random, guns: &guns };
                let port = asked.answer(ask);
                let reference = reference_answer(ask);
                let what = text(&ask["kind"]);
                tally.number(index, &format!("{what} answers"), port.len() as f64, reference.len() as f64);
                for (port, reference) in port.iter().zip(&reference) {
                    tally.number(index, what, *port, *reference);
                }
            }
            compare_units(tally, index, &world, step);
            tally.number(index, "draws", random.draws() as f64, number(&step["draws"]));
        }
    }
}
