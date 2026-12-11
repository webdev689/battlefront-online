//! A campaign's space battle set out (`campaignbattle.js`'s `placeCampaignBattle`, `markers` and `main.js`'s steps
//! after it, with `superweapon.js`'s `placeCampaignSpecialWeapons`): the sides' anchors and the retreat's way from
//! the map's markers, the defender's station and orbital structures, each side's fleet under its cap and lined up, its
//! flagship and the companies aboard it, the rest waiting as reinforcements, and the upgrades and special weapons the
//! galaxy gives. What it made is kept in a book ([`CampaignBook`]) for the result.

use indexmap::IndexMap;
use xml::{Database, Object};

use crate::campaign_fleet::{Fielded, Linked, best_of, flagship_rider, flagship_score, rides_flagship, split_for_cap};
use crate::campaign_layout::arrange;
use crate::special_weapon::SpecialWeapon;
use crate::world::World;

/// A ship, squadron or company a side brings (an entry of the battle's sides' `units`), as the galaxy names it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Roster {
    /// The galaxy's name for it (`gid`): its fleet's place and its own.
    pub gid: String,
    /// The type it fights as, by its place among the database's.
    pub kind: usize,
    /// The company it carries, where the galaxy names one the database has.
    pub company: Option<usize>,
    /// The name it was dealt, where it has one.
    pub unit_name: Option<String>,
    /// Whether it leads its fleet (its pathfinder).
    pub pathfinder: bool,
}

/// An orbital structure the defender holds (`orbital`): its type's name, the galaxy's name for it and its own name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Orbital {
    pub kind: String,
    pub gid: Option<String>,
    pub unit_name: Option<String>,
}

/// A side of the battle as the galaxy hands it: its team, its fleet, and for the defender the station type and the
/// orbital structures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignSide {
    pub team: i32,
    pub units: Vec<Roster>,
    pub station: Option<String>,
    pub orbital: Vec<Orbital>,
}

/// An object as the map's file lists it: its type's name, where it stands, and its turns in degrees.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapPlace {
    pub kind: String,
    pub position: [f64; 3],
    pub rotation: [f64; 3],
}

/// A campaign's space battle as the galaxy hands it (`setup.campaign`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignBattle {
    /// The planet fought over, by its place in the galaxy.
    pub planet: Option<usize>,
    pub attacker: CampaignSide,
    pub defender: CampaignSide,
    pub linked: Option<Linked>,
    /// The upgrades each faction carries into space, by the faction's name (`upgrades[faction].space`).
    pub upgrades: IndexMap<String, Vec<String>>,
    /// Who holds the planet, and the special weapons in space its ground structures give.
    pub planet_owner: Option<String>,
    pub planet_weapons: Vec<String>,
}

/// A ship that came to wait as a reinforcement: the galaxy's name for it, the type it waits as, the company it
/// carries, and its side's team.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub gid: String,
    pub kind: usize,
    pub company: Option<usize>,
    pub team: i32,
}

/// What a campaign's battle made of what the galaxy sent (`campaignBook`), for the result.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignBook {
    /// The unit or squadron each of the galaxy's ships became, by its name there, in the order first made.
    pub entity: IndexMap<String, u32>,
    pub waiting: Vec<Waiting>,
    /// The galaxy's ships that could not be made.
    pub absent: Vec<String>,
    pub station: Option<u32>,
    /// The orbital structure each named one became, none where it was not made.
    pub orbital: IndexMap<String, Option<u32>>,
    /// What each team called down or built, with its type, in the order it came (`called`).
    pub called: IndexMap<i32, Vec<(u32, usize)>>,
}

/// Where a marker stands, and the way it faces: none for an anchor the map lacks, which a station made there faces
/// as `spawn`'s default (0); not a number where the map's marker gives no turn.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Marker {
    x: f64,
    y: f64,
    z: f64,
    heading: Option<f64>,
}

/// A type's name as markers are matched (`markerName`): in capitals, each run of spaces and underscores one space.
fn marker_name(name: &str) -> String {
    let mut out = String::new();
    for character in name.to_uppercase().chars() {
        if character == '_' || js::is_space(character) {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(character);
        }
    }
    out
}

/// The markers of a name on the map (`markers`), in its order.
fn markers(map: &[MapPlace], name: &str) -> Vec<Marker> {
    let want = marker_name(name);
    let found = map.iter().filter(|place| marker_name(&place.kind) == want);
    found
        .map(|place| {
            let [x, y, z] = place.position;
            let heading = Some((place.rotation[2] * std::f64::consts::PI) / 180.0);
            Marker { x, y, z: crate::numbers::or_zero(z), heading }
        })
        .collect()
}

/// A ship as a side brings it (`side`'s roster): a company the galaxy names carries it; else a company's type
/// crosses space in its transport, carried.
fn fielded(database: &Database, unit: &Roster) -> Fielded {
    if unit.company.is_some() {
        return Fielded { kind: unit.kind, company: unit.company, pathfinder: unit.pathfinder };
    }
    let company =
        database.types.at(unit.kind).filter(|kind| tactical::force_kind(kind) == Some(tactical::ForceKind::Company));
    match company.and_then(|_| tactical::company_transport(database, Some(unit.kind))) {
        Some(transport) if transport != unit.kind => {
            Fielded { kind: transport, company: Some(unit.kind), pathfinder: unit.pathfinder }
        }
        _ => Fielded { kind: unit.kind, company: None, pathfinder: unit.pathfinder },
    }
}

impl World {
    /// The player a team's side is played by (`owner`): its first human, else its first.
    fn side_owner(&self, team: i32) -> Option<i32> {
        let players = &self.team(team)?.players;
        let human = players.iter().copied().find(|&id| self.player(id).is_some_and(|player| player.human));
        human.or_else(|| players.first().copied())
    }

    /// Gives a faction's players the upgrades the galaxy carries into space that they lack (`giveFreeUpgrades`), all
    /// or, before a station is placed, all but those that raise one.
    fn give_campaign_upgrades(&mut self, database: &Database, upgrades: &IndexMap<String, Vec<String>>, raising: bool) {
        let players: Vec<(i32, String)> = self
            .players
            .iter()
            .filter(|player| player.id >= 0)
            .map(|player| (player.id, player.faction_name.clone()))
            .collect();
        for (id, faction) in players {
            let Some(names) = upgrades.get(&faction) else { continue };
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            for (head, line) in tactical::free_upgrade_lines(database, &names, &faction) {
                let team = self.player(id).and_then(|player| self.team(player.team));
                let named = |kind: usize| database.types.at(kind).map(|kind| kind.name().to_uppercase());
                let held = |kind: &usize| {
                    named(*kind).is_some_and(|name| team.is_some_and(|team| team.upgrades.contains(&name)))
                };
                let Some(kind) = database.types.at(head).filter(|_| !line.iter().any(held)) else { continue };
                if raising || !raises_station(&kind) {
                    self.apply_upgrade(database, id, &kind, None);
                }
            }
        }
    }

    /// Places a campaign's special weapons in space (`placeCampaignSpecialWeapons`): each the planet's ground
    /// structures give, for the planet owner's player (their first human, else their first), else for a side the
    /// map sets out for that faction, at the map's source.
    pub fn place_campaign_special_weapons(&mut self, database: &Database, battle: &CampaignBattle) {
        let Some(owner) = battle.planet_owner.as_deref().filter(|_| !battle.planet_weapons.is_empty()) else { return };
        let ours = |player: &&crate::sides::Player| {
            player.id >= 0 && player.faction_name.to_uppercase() == owner.to_uppercase()
        };
        let players: Vec<&crate::sides::Player> = self.players.iter().filter(ours).collect();
        let mut player = players.iter().find(|player| player.human).or(players.first()).map(|player| player.id);
        if player.is_none()
            && let Some(faction) = database.faction(owner)
        {
            let name = faction.name().to_owned();
            let team = self.add_team(&name);
            if let Some(team) = self.team_mut(team) {
                team.map_side = true;
            }
            let id = i32::try_from(self.players.len()).unwrap_or(i32::MAX);
            let setup = crate::sides::PlayerSetup { credits: 0.0, name, ..crate::sides::PlayerSetup::default() };
            player = self.add_player(database, id, team, &setup).ok().map(|()| id);
        }
        let Some(player) = player else { return };
        let at = self.special_weapon_source.unwrap_or([0.0; 3]);
        for kind in battle.planet_weapons.iter().filter_map(|name| database.object_type(name)) {
            let index = kind.num("Special_Weapon_Index").unwrap_or(-1.0);
            if kind.bool("Is_Special_Weapon_In_Space") == Some(true) && index >= 0.0 {
                self.special_weapons.push(SpecialWeapon::new(&kind, player, at));
            }
        }
    }
}

/// Whether an upgrade raises a station (`raisesStation`).
fn raises_station(kind: &Object<'_>) -> bool {
    let blocks = kind.sub("Abilities");
    blocks
        .iter()
        .any(|block| block.children.iter().any(|ability| ability.tag.to_lowercase() == "starbase_upgrade_ability"))
}

/// What a side's placing makes of one ship (`side`'s spawned and companies).
struct Made {
    unit: usize,
    id: u32,
}

impl World {
    /// Opens a campaign's battle as its page does (`main.js`'s steps for `setup.campaign`): the battle set out
    /// ([`World::place_campaign_battle`]), its two sides weighed for an overrun, the planet's special weapons placed,
    /// and the upgrades the galaxy carries given again, those that raise a station too. The black market's holds
    /// ([`World::held_back`]) are the caller's to set.
    pub fn open_campaign_battle(
        &mut self,
        database: &Database,
        battle: &CampaignBattle,
        map: &[MapPlace],
    ) -> CampaignBook {
        let book = self.place_campaign_battle(database, battle, map);
        self.overrun_sides = vec![battle.attacker.team, battle.defender.team];
        self.place_campaign_special_weapons(database, battle);
        self.give_campaign_upgrades(database, &battle.upgrades, true);
        book
    }

    /// Sets a campaign's battle out (`placeCampaignBattle`): hyperspace held for a linked battle shown as a
    /// cinematic; the defender's anchor at its marker (else the middle), the attacker's at its entry marker nearest
    /// it (else across from it), and the retreat's way from the first entry marker's turns; the free upgrades but
    /// those that raise a station; the defender's station at a station marker the battle's stream draws (else its
    /// anchor) and its orbital structures at theirs; then the defender's side and the attacker's, the attacker's
    /// jumping in; and each team without a place to bring reinforcements in given its anchor, facing it there.
    pub fn place_campaign_battle(
        &mut self,
        database: &Database,
        battle: &CampaignBattle,
        map: &[MapPlace],
    ) -> CampaignBook {
        self.hold_hyperspace = battle.linked.as_ref().is_some_and(|linked| linked.cinematic == 2.0);
        let stations = markers(map, "Space Station Position");
        let defend = markers(map, "Defending Forces Position").first().copied();
        let defend = defend.unwrap_or(Marker { x: 0.0, y: 0.0, z: 0.0, heading: None });
        let mut entries = markers(map, "Attacker Entry Position");
        let superweapon_place = markers(map, "Death Star Position").first().copied();
        let distance = |marker: &Marker| js::hypot(&[marker.x - defend.x, marker.y - defend.y]);
        js::sort_by(&mut entries, |a, b| distance(a) - distance(b));
        let across = |value: f64| if value == 0.0 || value.is_nan() { None } else { Some(-value) };
        let entry = entries.first().copied().unwrap_or(Marker {
            x: across(defend.x).unwrap_or(-2000.0),
            y: across(defend.y).unwrap_or(0.0),
            z: 0.0,
            heading: None,
        });
        let first_entry = map.iter().find(|place| marker_name(&place.kind) == "ATTACKER ENTRY POSITION");
        let turn = |at: usize| first_entry.map_or(0.0, |place| crate::numbers::or_zero(place.rotation[at]));
        let (pitch, yaw) = ((turn(1) * std::f64::consts::PI) / 180.0, (turn(2) * std::f64::consts::PI) / 180.0);
        self.retreat_direction =
            Some([-libm::cos(pitch) * libm::cos(yaw), -libm::cos(pitch) * libm::sin(yaw), libm::sin(pitch)]);
        self.retreat_marker = first_entry.map(|place| {
            let [x, y, z] = place.position;
            [x, y, crate::numbers::or_zero(z)]
        });
        let mut book = CampaignBook::default();
        self.give_campaign_upgrades(database, &battle.upgrades, false);
        let defender = &battle.defender;
        if let Some(name) = defender.station.as_ref().filter(|name| !name.is_empty()) {
            let draw = self.random.draw();
            let at = stations.get((draw * stations.len() as f64).floor() as usize).copied().unwrap_or(defend);
            let owner = self.side_owner(defender.team);
            let made = database.object_type(name).zip(owner);
            let station = made
                .and_then(|(kind, owner)| self.spawn(database, &kind, owner, [at.x, at.y, at.heading.unwrap_or(0.0)]));
            book.station = station;
            if let Some(team) = self.team_mut(defender.team) {
                (team.station, team.first_station) = (station, station);
            }
        }
        let orbital = markers(map, "Orbital Special Structure Position");
        for (at, structure) in defender.orbital.iter().enumerate() {
            let kind = database.object_type(&structure.kind);
            let owner = self.side_owner(defender.team);
            let made = match (kind, orbital.get(at), owner) {
                (Some(kind), Some(place), Some(owner)) => {
                    self.spawn(database, &kind, owner, [place.x, place.y, place.heading.unwrap_or(0.0)])
                }
                _ => None,
            };
            if let Some(gid) = structure.gid.as_ref().filter(|gid| !gid.is_empty()) {
                book.orbital.insert(gid.clone(), made);
            }
            self.take_unit_name(database, made, structure.unit_name.as_deref());
        }
        let toward = |from: &Marker, to: &Marker| libm::atan2(to.y - from.y, to.x - from.x);
        let setting = Setting { at: defend, facing: toward(&defend, &entry), hyperspace: false, superweapon_place };
        self.place_side(database, battle, defender, &setting, &mut book);
        let setting = Setting { at: entry, facing: toward(&entry, &defend), hyperspace: true, superweapon_place };
        self.place_side(database, battle, &battle.attacker, &setting, &mut book);
        for team in &mut self.teams {
            if team.spawn_points.is_empty() {
                let at = if team.id == defender.team { defend } else { entry };
                let heading = at.heading.filter(|heading| heading.is_finite());
                let heading = heading.unwrap_or_else(|| libm::atan2(-at.y, -at.x));
                team.spawn_points.push([at.x, at.y, heading]);
            }
        }
        self.recount_pop(database);
        book
    }
}

/// Where a side is placed: its anchor, the way it faces, whether it jumps in, and where a super stands.
struct Setting {
    at: Marker,
    facing: f64,
    hyperspace: bool,
    superweapon_place: Option<Marker>,
}

impl World {
    /// Places a side (`side`): its fleet split under its faction's cap (a linked battle's attacker by what it is
    /// fought for), the flagship's riders aboard and the rest lined up and made, a super on the map's place for one,
    /// each made jumping in where the side does but a tactical superweapon; the flagship the best of those made where
    /// the side had one to lead, marked where a company rides or could ride aboard, and given the riders' bonuses as
    /// each company's ship is given the rest; and those left over waiting as reinforcements.
    fn place_side(
        &mut self,
        database: &Database,
        battle: &CampaignBattle,
        side: &CampaignSide,
        setting: &Setting,
        book: &mut CampaignBook,
    ) {
        let Some(owner) = self.side_owner(side.team) else { return };
        let cap = self.player(owner).and_then(|player| database.factions.at(player.faction));
        let cap = cap.map_or(0.0, |faction| crate::unit_type::number_or(&faction, "Space_Tactical_Unit_Cap", 0.0));
        let roster: Vec<Fielded> = side.units.iter().map(|unit| fielded(database, unit)).collect();
        let linked = battle.linked.as_ref().filter(|_| std::ptr::eq(side, &battle.attacker));
        let (field, waiting) = split_for_cap(database, &roster, cap, linked);
        let kind = |unit: usize| database.types.at(roster[unit].kind);
        let company = |unit: usize| roster[unit].company.and_then(|company| database.types.at(company));
        let score = |unit: usize| {
            if roster[unit].company.is_some() {
                0.0
            } else {
                kind(unit).map_or(0.0, |kind| flagship_score::<()>(database, &kind, None, None))
            }
        };
        let lead = best_of(field.iter().map(|&unit| score(unit))).is_some();
        let aboard: Vec<usize> = if lead {
            field
                .iter()
                .copied()
                .filter(|&unit| company(unit).is_some_and(|company| rides_flagship(database, &company)))
                .collect()
        } else {
            Vec::new()
        };
        let placed: Vec<usize> = field.iter().copied().filter(|unit| !aboard.contains(unit)).collect();
        let placed_kinds: Vec<usize> = placed.iter().map(|&unit| roster[unit].kind).collect();
        let [x, y] = [setting.at.x, setting.at.y];
        let mut made: Vec<Made> = Vec::new();
        for (at, unit_x, unit_y) in arrange(database, &placed_kinds, [x, y], setting.facing) {
            let unit = placed[at];
            let Some(made_kind) = kind(unit) else { continue };
            let Some(id) = self.spawn(database, &made_kind, owner, [unit_x, unit_y, setting.facing]) else {
                book.absent.push(side.units[unit].gid.clone());
                continue;
            };
            if let (Some(place), Some(at)) = (setting.superweapon_place, self.place_of(id)) {
                let is_super = database
                    .types
                    .at(self.units[at].kind)
                    .is_some_and(|kind| kind.own_categories().iter().any(|category| category == "SUPER"));
                if is_super {
                    let unit = &mut self.units[at];
                    (unit.x, unit.y, unit.z) = (place.x, place.y, place.z);
                    unit.heading = place.heading.unwrap_or(f64::NAN);
                }
            }
            made.push(Made { unit, id });
            if setting.hyperspace && self.superweapon_at(id).is_none() {
                self.start_hyperspace(database, id);
            }
            book.entity.insert(side.units[unit].gid.clone(), id);
            self.take_unit_name(database, Some(id), side.units[unit].unit_name.as_deref());
        }
        let flagship = if lead { self.pick_flagship(database, &roster, &made) } else { None };
        let any_rider = |unit: usize| {
            company(unit).is_some_and(|company| {
                company.list("Company_Units").iter().any(|name| flagship_rider(database.object_type(name).as_ref()))
            })
        };
        if let Some(flagship) = flagship
            && (!aboard.is_empty() || made.iter().any(|made| any_rider(made.unit)))
        {
            self.flagships.insert(flagship);
        }
        for made in made.iter().filter(|made| roster[made.unit].company.is_some()) {
            let Some(company) = company(made.unit) else { continue };
            match flagship {
                None => self.carry_bonuses(database, &company, owner, made.id, &[], &|_| true),
                Some(flagship) => {
                    self.carry_bonuses(database, &company, owner, made.id, &[], &|kind| !flagship_rider(Some(kind)));
                    self.carry_bonuses(database, &company, owner, flagship, &[], &|kind| flagship_rider(Some(kind)));
                }
            }
        }
        for &unit in &aboard {
            let host = flagship
                .or_else(|| kind(unit).and_then(|kind| self.spawn(database, &kind, owner, [x, y, setting.facing])));
            let Some(host) = host else {
                book.absent.push(side.units[unit].gid.clone());
                continue;
            };
            let Some(company) = company(unit) else { continue };
            self.carry_bonuses(database, &company, owner, host, &[], &|_| true);
            if let Some(flagship) = flagship {
                let riders = company.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
                let riders: Vec<usize> =
                    riders.filter(|kind| flagship_rider(Some(kind))).map(|kind| kind.place()).collect();
                self.flagship_riders.entry(flagship).or_default().extend(riders);
            } else if setting.hyperspace && self.superweapon_at(host).is_none() {
                self.start_hyperspace(database, host);
            }
            book.entity.insert(side.units[unit].gid.clone(), host);
            self.take_unit_name(database, Some(host), side.units[unit].unit_name.as_deref());
        }
        for &unit in &waiting {
            let fielded = roster[unit];
            if let Some(player) = self.player_mut(owner) {
                player.reinforcements.push(fielded.kind);
            }
            if let Some(company) = fielded.company {
                self.carry_on_arrival(owner, fielded.kind, company);
            }
            let gid = side.units[unit].gid.clone();
            book.waiting.push(Waiting { gid, kind: fielded.kind, company: fielded.company, team: side.team });
        }
    }

    /// The best to lead of what a side made (`pickFlagship`): by its type, its modifiers and its player's adjustment,
    /// but a company's ship.
    fn pick_flagship(&self, database: &Database, roster: &[Fielded], made: &[Made]) -> Option<u32> {
        let score = |made: &Made| {
            let kind = database.types.at(roster[made.unit].kind).filter(|_| roster[made.unit].company.is_none());
            let Some(kind) = kind else { return 0.0 };
            let unit = self.unit(made.id);
            let player = unit.map(|unit| unit.player).or_else(|| self.squad(made.id).map(|squad| squad.player));
            let adjust = player.and_then(|player| self.player(player)).and_then(|player| player.adjust);
            flagship_score(database, &kind, unit.map(|unit| &unit.combat_mods), adjust)
        };
        best_of(made.iter().map(score)).map(|at| made[at].id)
    }

    /// Gives what was made for a named ship of the galaxy that name (`takeUnitName`): a unit, or a squadron and its
    /// fighters, the names they were dealt going back to the deal.
    pub(crate) fn take_unit_name(&mut self, database: &Database, made: Option<u32>, name: Option<&str>) {
        let (Some(id), Some(name)) = (made, name.filter(|name| !name.is_empty())) else { return };
        let mut ids = vec![id];
        if let Some(squad) = self.squad(id) {
            ids.extend(&squad.fighters);
        }
        let type_name = |kind: usize| database.types.at(kind).map(|kind| kind.name().to_owned());
        let named = |id: u32| match (self.unit(id), self.squad(id)) {
            (Some(unit), _) => Some(game::Named { type_name: type_name(unit.kind), name: unit.unit_name.clone() }),
            (None, Some(squad)) => {
                Some(game::Named { type_name: type_name(squad.kind), name: squad.unit_name.clone() })
            }
            (None, None) => None,
        };
        let (ids, mut parts): (Vec<u32>, Vec<game::Named>) =
            ids.into_iter().filter_map(|id| Some((id, named(id)?))).unzip();
        match &mut self.names {
            Some(names) => names.take_name(&mut parts, name),
            None => parts.iter_mut().for_each(|part| part.name = Some(name.to_owned())),
        }
        for (id, part) in ids.into_iter().zip(parts) {
            if let Some(place) = self.place_of(id) {
                self.units[place].unit_name = part.name;
            } else if let Some(place) = self.squad_place(id) {
                self.squads[place].unit_name = part.name;
            }
        }
    }
}

impl CampaignBook {
    /// Keeps what a team called down or built, as the battle tells it came (`called`), with its type.
    pub fn note_built(&mut self, world: &World, event: &crate::events::Event) {
        let crate::events::Event::Built { player, unit: Some(unit), unit_kind: Some(kind), .. } = event else { return };
        if let Some(team) = world.player(*player).map(|player| player.team) {
            self.called.entry(team).or_default().push((*unit, *kind));
        }
    }
}
