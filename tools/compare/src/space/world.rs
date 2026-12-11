//! A space battle's world (`reference/space/world.mjs`): each case's database and setup set up by the port, the same
//! steps taken after (units, squadrons and companies hit, killed and made, time passing, the map's objects coming back,
//! bounties bought, bonus sources offered, the step's turn for bonuses, story powers switched, upgrades taking effect,
//! projectiles' mods running out, units told to launch what they keep, units and squadrons ordered alone and in groups,
//! the units' own turns and their abilities and squadrons' used, players' commands), the units with statuses compared
//! after each step, and every unit, squadron, player and team compared with the world's events, what abilities and
//! commands answered and left on it, the holders of bonuses, the wings, the random stream's draws and its state.

mod arrive;
mod build;
mod campaign;
mod check;
mod commands;
mod fields;
mod fire;
mod groups;
mod moves;
mod play;
mod sight;
mod special;
mod squads;
mod step;
mod swarms;
mod tsw;

use game::RuleMode;
use serde_json::Value;
use space::{
    AbilityTarget, Adjust, Hit, MapObject, PlayerEntry, PlayerSetup, Refusal, Setup, Target, TeamSetup, Unit, World,
    definitions,
};
use xml::{Database, PrioritySets};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use check::{Check, optional, player, team, unit};
use play::Held;

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// A value the setup may leave out.
fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

#[expect(clippy::cast_possible_truncation, reason = "the case's whole numbers fit")]
fn integer(value: &Value) -> i32 {
    number(value) as i32
}

/// The case's database and targeting priority sets.
fn database(texts: &Value) -> (Database, PrioritySets) {
    // The reference's texts are of windows-1252's characters at and above 160, where it agrees with Unicode.
    let bytes = |text: &str| -> Vec<u8> {
        text.chars()
            .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
            .collect()
    };
    let read = |path: &str| texts.get(path).map(|text| bytes(self::text(text)));
    let database = Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"));
    (database, PrioritySets::load(&read))
}

fn spawn_point(value: &Value) -> [f64; 3] {
    let [x, y] = place(value);
    [x, y, given(&value["heading"]).map_or(f64::NAN, number)]
}

fn place(value: &Value) -> [f64; 2] {
    [number(&value["x"]), number(&value["y"])]
}

fn player_entry(value: &Value) -> PlayerEntry {
    let defaults = PlayerSetup::default();
    let setup = PlayerSetup {
        human: given(&value["human"]).is_some_and(flag),
        credits: given(&value["credits"]).map_or(defaults.credits, number),
        pop_cap: given(&value["popCap"]).map_or(defaults.pop_cap, number),
        name: given(&value["name"]).map_or(defaults.name, |name| text(name).to_owned()),
        difficulty: given(&value["difficulty"]).map_or(defaults.difficulty, |name| text(name).to_owned()),
    };
    let adjust = given(&value["adjust"]).map(|adjust| Adjust {
        health: number(&adjust["health"]),
        shield: number(&adjust["shield"]),
        damage: number(&adjust["damage"]),
        credit: number(&adjust["credit"]),
        build_space: number(&adjust["buildSpace"]),
    });
    let upgrades = given(&value["upgrades"]).map(list).unwrap_or_default();
    PlayerEntry {
        id: integer(&value["id"]),
        team: integer(&value["team"]),
        setup,
        adjust,
        ai_player_type: given(&value["aiPlayerType"]).map(|kind| text(kind).to_owned()),
        campaign_tech: given(&value["campaignTech"]).map(number),
        credit_cap: given(&value["creditCap"]).map(number),
        autofire: given(&value["autofire"]).map(flag),
        spawn: given(&value["spawn"]).map(place),
        upgrades: upgrades.iter().map(|name| text(name).to_owned()).collect(),
    }
}

fn setup(database: &Database, value: &Value) -> Setup {
    let rules = given(&value["rules"]).map(|rules| RuleMode {
        campaign: flag(&rules["campaign"]),
        skirmish: flag(&rules["skirmish"]),
        corrupted: flag(&rules["corrupted"]),
    });
    let teams = list(&value["teams"]).iter().map(|team| TeamSetup {
        faction: text(&team["faction"]).to_owned(),
        map_side: flag(&team["mapSide"]),
        spawn_points: list(&team["spawnPoints"]).iter().map(spawn_point).collect(),
        station: given(&team["station"]).map(whole),
    });
    let objects = list(&value["mapObjects"]).iter().map(|object| MapObject {
        kind: text(&object["type"]).to_owned(),
        player: integer(&object["player"]),
        x: number(&object["x"]),
        y: number(&object["y"]),
        z: number(&object["z"]),
        heading: number(&object["heading"]),
        roll: number(&object["roll"]),
        pitch: number(&object["pitch"]),
        map_index: whole(&object["mapIndex"]),
    });
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a seed is a 32-bit whole number")]
    let seed = number(&value["seed"]) as u32;
    let [min, max] = [&value["playMin"], &value["playMax"]].map(|corner| match numbers(corner).as_slice() {
        &[x, y] => [x, y],
        other => panic!("not a corner: {other:?}"),
    });
    Setup {
        seed,
        min,
        max,
        fog: flag(&value["fog"]),
        autofire: given(&value["autofire"]).map(flag),
        skirmish: flag(&value["skirmish"]),
        campaign: flag(&value["campaign"]),
        rules,
        teams: teams.collect(),
        players: list(&value["players"]).iter().map(player_entry).collect(),
        map_objects: objects.collect(),
        fields: fields::setup(database, value),
        special_weapon_source: special::source(database, value),
    }
}

/// What the steps taken once the world is set up left: the numbers of the units made, what each unit told to launch
/// and each use of an ability answered, after each step the units with statuses, what the grid found, and after each
/// turn and look about every unit's sight and scan.
#[derive(Default)]
struct After {
    made: Vec<Option<u32>>,
    deploys: Vec<bool>,
    uses: Vec<Option<String>>,
    held: Vec<Held>,
    looks: Vec<sight::Looked>,
    scans: Vec<sight::Scanned>,
    fires: Vec<fire::Fired>,
    calls: Vec<Option<String>>,
    asked: Vec<(&'static str, Value)>,
    moved: Vec<usize>,
    /// What a tactical superweapon's fire or close answered.
    answers: Vec<bool>,
    /// What players' commands answered.
    commands: Vec<commands::Answered>,
}

/// The steps taken once the world is set up, as the reference took them.
fn afterwards(database: &Database, world: &mut World, steps: &Value, campaign: &mut Option<campaign::Opened>) -> After {
    let mut after = After::default();
    let After { made, deploys, uses, held, looks, scans, fires, calls, asked, moved, answers, commands } = &mut after;
    for (index, step) in list(steps).iter().enumerate() {
        let at =
            |world: &World, key: &str| given(&step[key]).and_then(|at| world.units.get(whole(at))).map(|unit| unit.id);
        // A player the world has: the reference finds none by another number.
        let player = |world: &World, key: &str| given(&step[key]).map(integer).filter(|&id| world.player(id).is_some());
        if campaign::take(database, world, step, campaign) || groups::take(database, world, step, moved) {
        } else if commands::take(database, world, step, commands) {
            campaign::commanded(database, world, step, campaign);
        } else if squads::take(database, world, step, deploys)
            || moves::take(world, step)
            || sight::take(database, world, step, looks)
            || fire::take(world, step)
            || arrive::take(database, world, step, calls)
            || build::take(database, world, step, asked)
            || step::take(world, step, uses)
            || step::close(database, world, step, uses)
            || special::take(database, world, step, uses)
            || tsw::take(database, world, step, answers)
            || fields::take(database, world, step)
            || swarms::take(database, world, step, uses)
        {
        } else if let Some(kill) = given(&step["kill"]) {
            if let Some(unit) = world.units.get_mut(whole(kill)) {
                unit.dead = true;
            }
        } else if let Some(target) = given(&step["hit"]) {
            let hardpoint = given(&step["hp"]).and_then(|hp| {
                let owner = world.units.get(whole(&hp[0]))?;
                (whole(&hp[1]) < owner.hardpoints.len()).then(|| (owner.id, whole(&hp[1])))
            });
            let projectile = given(&step["proj"]).and_then(|name| database.object_type(text(name)));
            let hit = Hit {
                damage_type: text(&step["damageType"]).to_owned(),
                hardpoint,
                attacker: player(world, "attacker"),
                from: at(world, "from"),
                projectile: projectile.map(|projectile| projectile.place()),
                shields: given(&step["shields"]).is_none_or(flag),
                hull: given(&step["hull"]).is_none_or(flag),
                script: given(&step["script"]).is_some_and(flag),
            };
            if let Some(target) = world.units.get(whole(target)).map(|unit| unit.id) {
                world.damage(database, target, number(&step["amount"]), &hit);
            }
        } else if given(&step["die"]).is_some() {
            if let Some(dying) = at(world, "die") {
                let attacker = player(world, "attacker");
                world.kill(database, dying, attacker);
            }
        } else if let Some(time) = given(&step["time"]) {
            world.time += number(time);
        } else if given(&step["respawn"]).is_some() {
            world.respawn_due(database);
        } else if given(&step["bounty"]).is_some() {
            buy_bounty(database, world, step);
        } else if let Some(flagged) = given(&step["flags"]) {
            if let Some(unit) = world.units.get_mut(whole(flagged)) {
                unit.invulnerable = flag(&step["invulnerable"]);
                unit.limbo = flag(&step["limbo"]);
                unit.cannot_die = flag(&step["cannotDie"]);
            }
        } else if let Some(off) = given(&step["bountyOff"]) {
            world.bounty.enabled = !flag(off);
        } else if let Some(offer) = given(&step["offer"]) {
            let kind = database.object_type(text(offer)).unwrap_or_else(|| panic!("no type: {step}"));
            let (host, owner) = (at(world, "host"), integer(&step["owner"]));
            world.bonus_source(database, &kind, owner, host, flag(&step["alias"]), flag(&step["carried"]));
        } else if given(&step["tick"]).is_some() {
            world.tick_bonuses(database);
        } else if let Some(turn) = given(&step["turn"]) {
            for _ in 0..whole(&step["times"]) {
                world.update(database, number(turn));
            }
        } else if let Some(user) = given(&step["use"]) {
            let able = given(&step["able"]).is_some_and(flag);
            let squad = given(&step["squad"]).and_then(|at| world.squads.get(whole(at))).map(|squad| squad.id);
            let user = if able {
                let able: Vec<&Unit> = world.units.iter().filter(|unit| !unit.abilities.is_empty()).collect();
                able.get(whole(user) % able.len().max(1)).copied()
            } else {
                world.units.get(whole(user))
            };
            if let Some(user) = squad.or_else(|| user.map(|unit| unit.id)) {
                uses.push(use_ability(database, world, user, able, step));
            }
        } else if given(&step["expire"]).is_some() {
            world.expire_projectile_mods(database);
        } else if let Some(upgrade) = given(&step["upgrade"]) {
            let kind = database.object_type(text(upgrade)).unwrap_or_else(|| panic!("no type: {step}"));
            world.apply_upgrade(database, integer(&step["player"]), &kind, None);
        } else if let Some(faction) = given(&step["power"]) {
            let kind = database.object_type(text(&step["type"])).unwrap_or_else(|| panic!("no type: {step}"));
            let ability = text(&step["ability"]);
            let changed = world.powers.set(text(faction), kind.name(), ability, flag(&step["disabled"]));
            if changed || flag(&step["always"]) {
                world.refresh_bonuses(database, kind.place());
            }
        } else {
            let player = integer(&step["player"]);
            let kind = database.object_type(text(&step["type"])).unwrap_or_else(|| panic!("no type: {step}"));
            let place = [number(&step["x"]), number(&step["y"]), number(&step["heading"])];
            let known = world.player(player).is_some();
            let jump = given(&step["jump"]).is_some_and(flag);
            made.push(match (known, jump) {
                (false, _) => None,
                (true, false) => world.spawn(database, &kind, player, place),
                (true, true) => world.spawn_from_hyperspace(database, &kind, player, place),
            });
        }
        play::record(world, index, held);
        sight::record(world, index, step, scans);
        fire::record(world, index, step, fires);
    }
    after
}

/// A unit's or squadron's ability used, as the step names it: by its kind, or by its place among its abilities (a
/// squadron's its first fighter's), counted round where `round`; at what it is aimed at (one of its live enemies by
/// their place among them, where it has that one, else the point), at one of those enemies, at a unit or squadron by
/// its place among the world's, at a point, or at nothing.
fn use_ability(database: &Database, world: &mut World, user: u32, round: bool, step: &Value) -> Option<String> {
    let first = world.squad(user).map_or(Some(user), |squad| squad.fighters.first().copied());
    let abilities = first.and_then(|first| world.unit(first)).map(|unit| definitions(database, unit));
    let abilities = abilities.unwrap_or_default();
    let which = whole(&step["which"]);
    let which = if round { which % abilities.len().max(1) } else { which };
    let kind = match given(&step["kind"]) {
        Some(kind) => text(kind).to_owned(),
        None => abilities.get(which).map_or_else(|| "NOPE".to_owned(), |ability| ability.kind.clone()),
    };
    let team = |world: &World, id: u32| {
        let owner = world.unit(id).map(|unit| unit.player).or_else(|| world.squad(id).map(|squad| squad.player));
        owner.and_then(|owner| world.player(owner)).map(|player| player.team)
    };
    let enemy = |world: &World, at: &Value| {
        let live = world.units.iter().filter(|other| !other.dead && other.player >= 0);
        let mut enemies = live.filter(|other| team(world, other.id) != team(world, user));
        enemies.nth(whole(at)).map(|other| AbilityTarget::Unit(other.id))
    };
    let aimed = abilities.iter().find(|ability| ability.kind == kind).map(|ability| ability.target);
    let target = given(&step["target"]).and_then(|target| {
        let point = || AbilityTarget::Point { x: number(&target["x"]), y: number(&target["y"]) };
        if let Some(fit) = given(&target["fit"]) {
            match aimed {
                Some(Target::Unit) => enemy(world, fit),
                Some(Target::Point) => enemy(world, fit).or_else(|| Some(point())),
                _ => None,
            }
        } else if let Some(at) = given(&target["enemy"]) {
            enemy(world, at)
        } else if let Some(at) = given(&target["unit"]) {
            world.units.get(whole(at)).map(|other| AbilityTarget::Unit(other.id))
        } else if let Some(at) = given(&target["squad"]) {
            world.squads.get(whole(at)).map(|squad| AbilityTarget::Unit(squad.id))
        } else {
            Some(point())
        }
    });
    let used = if flag(&step["approach"]) && flag(&step["on"]) {
        world.use_ability_closing(database, user, &kind, target)
    } else {
        world.use_ability(database, user, &kind, flag(&step["on"]), target)
    };
    used.err().map(Refusal::message)
}

/// A player's bounties from a type's Bounty_On_Faction_Ability, as buying the type gives them (`upgradeStation`'s
/// neighbour in `sim.js`), shared with their team where it applies to all allies.
fn buy_bounty(database: &Database, world: &mut World, step: &Value) {
    let buyer = integer(&step["bounty"]);
    let Some(team) = world.player(buyer).filter(|player| player.id >= 0).map(|player| player.team) else { return };
    let name = text(&step["type"]);
    let kind = database.object_type(name).unwrap_or_else(|| panic!("no type: {name}"));
    let allies: Vec<i32> =
        world.players.iter().filter(|player| player.id >= 0 && player.team == team).map(|player| player.id).collect();
    for block in kind.sub("Abilities") {
        for ability in &block.children {
            if ability.tag.eq_ignore_ascii_case("bounty_on_faction_ability") {
                world.bounty.add(buyer, ability, &name.to_uppercase(), &allies);
            }
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let (database, priority_sets) = database(&case["texts"]);
        let answer = &case["answer"];
        let mut check = Check { case: index, tally };
        let mut world = match World::set_up(&database, &setup(&database, &case["setup"])) {
            Ok(world) => world,
            Err(_) => {
                check.text("refused", "true", &answer["refused"]);
                continue;
            }
        };
        world.priority_sets = priority_sets;
        special::place(&database, &mut world, &case["setup"]);
        world.fog_lifted = integer(&case["setup"]["fogLifted"]);
        step::sides(&mut world, &case["setup"]);
        tsw::install(&database, &mut world, &case["setup"]);
        let mut campaign = campaign::open(&database, &mut world, &case["setup"]);
        let After { made, deploys, uses, held, looks, scans, fires, calls, asked, moved, answers: fired, commands } =
            afterwards(&database, &mut world, &case["setup"]["afterwards"], &mut campaign);
        check.text("refused", "false", &answer["refused"]);
        if answer["refused"] == true {
            continue;
        }
        let made: Vec<String> = made.iter().map(|id| optional(*id)).collect();
        let reference: Vec<String> = list(&answer["made"]).iter().map(|id| optional(id.as_u64())).collect();
        check.tally.text(index, "made after", &format!("{made:?}"), &format!("{reference:?}"));
        let uses: Vec<String> = uses.iter().map(|answer| optional(answer.as_ref())).collect();
        let answers = list(&answer["uses"]).iter();
        let reference: Vec<String> = answers.map(|answer| optional(answer.as_str())).collect();
        check.tally.text(index, "uses", &format!("{uses:?}"), &format!("{reference:?}"));
        check.flags("deploys", &deploys, &answer["deploys"]);
        play::held(&mut check, &held, &answer["held"]);
        sight::looks(&mut check, &looks, &answer["looks"]);
        sight::scans(&mut check, &scans, &answer["scans"]);
        fire::fires(&mut check, &fires, &answer["fires"]);
        fire::shots(&mut check, &database, &world, &answer["shots"]);
        let units = list(&answer["units"]);
        check.number("units", world.units.len() as f64, &Value::from(units.len()));
        for (port, reference) in world.units.iter().zip(units) {
            unit(&mut check, &database, port, reference);
            sight::unit(&mut check, port, reference);
            moves::unit(&mut check, &world, port, reference);
            fire::unit(&mut check, port, reference);
            squads::unit(&mut check, &database, port, reference);
            fields::unit(&mut check, &world, port, &reference["fields"]);
            swarms::unit(&mut check, port, &reference["swarm"]);
        }
        squads::squads(&mut check, &database, &world, &answer["squads"]);
        let players = list(&answer["players"]);
        check.number("players", world.players.len() as f64, &Value::from(players.len()));
        for (port, reference) in world.players.iter().zip(players) {
            player(&mut check, &database, &world, port, reference, true);
        }
        player(&mut check, &database, &world, &world.neutral, &answer["neutral"], false);
        let teams = list(&answer["teams"]);
        check.number("teams", world.teams.len() as f64, &Value::from(teams.len()));
        for (port, reference) in world.teams.iter().zip(teams) {
            team(&mut check, port, reference);
        }
        check::world(&mut check, &database, &world, answer);
        arrive::check(&mut check, &database, &world, &calls, &answer["arrivals"]);
        build::check(&mut check, &database, &world, &asked, &answer["builds"]);
        step::check(&mut check, &world, &answer["step"]);
        groups::check(&mut check, &world, &moved, answer);
        special::check(&mut check, &database, &world, answer);
        commands::check(&mut check, &database, &world, &commands, answer);
        tsw::check(&mut check, &database, &world, &fired, answer);
        campaign::check(&mut check, &database, &world, campaign, &answer["campaign"]);
        fields::world(&mut check, &world, &answer["fields"]);
        sight::world(&mut check, &world, answer);
        let income: Vec<f64> = world.income_mod_units.iter().map(|&id| f64::from(id)).collect();
        check.numbers("income modifying units", &income, &answer["incomeModUnits"]);
        check.number("draws", world.random.draws() as f64, &answer["draws"]);
        let state: Vec<f64> = world.random.state().iter().map(|&word| f64::from(word)).collect();
        check.numbers("stream state", &state, &answer["state"]);
    }
}
