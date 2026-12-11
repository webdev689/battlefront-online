// A campaign's space battle, for the space world's comparison (`campaignbattle.js`): the tags its types read; a battle
// the galaxy hands the world, of the case's teams that have players, with the map's markers, now and then linked, with
// upgrades carried, a station, orbital structures and the planet's special weapons; set out as the battle's page sets
// it out (`main.js`: `placeCampaignBattle`, the two sides weighed for an overrun, `placeCampaignSpecialWeapons` with a
// side added for the planet's owner where the world lacks one, the free upgrades given again, `called` emptied), and
// what is built after noted as the page notes it; the battle then played as its thread plays it (`spacecampaign.js`'s
// `spaceRetreat`, `startCinematicRetreat` and `stepCinematicJumps`), with retreats asked among the case's steps; what
// the answer keeps: the book, the flagships and their riders, the retreat's way and place, each team's `sideBeaten`,
// what the battle told, who won, each unit's part in a retreat, the cinematic's jumps, and `battleResult` for a
// winner; and the tally. Every value is drawn from the stream `useCampaignRandom` gives.

import { encode } from '../common.mjs';
import { SUPERWEAPONS } from './world-tsw.mjs';

let random;
export const useCampaignRandom = given => {
  random = given;
};

const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'No', 'false', '0', '', 'oui'];
const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
// The markers a map sets out, by their names in the ways a file writes them, and one no battle reads.
const MARKERS = ['Space Station Position', 'Space_Station_Position', 'Defending Forces Position',
  'DEFENDING_FORCES_POSITION', 'Attacker Entry Position', 'attacker entry  position', 'Attacker_Entry_Position',
  'Death Star Position', 'Orbital Special Structure Position', 'Orbital_Special__Structure_Position', 'Other Marker'];
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const some = (chance, tag, text) => (random.chance(chance) ? `<${tag}>${text()}</${tag}>` : '');
const list = (names, low, high) =>
  Array.from({ length: random.whole(low, high) }, () => cased(random.pick(names))).join(random.pick([', ', ',', ' ']));
const maybe = (chance, make) => (random.chance(chance) ? make() : undefined);
const word = () => random.pick(WORDS);

// A ship's tags the battle reads: riding a flagship, counting for victory, a whole team respawning; and its retreat's:
// jumping out, its sounds, a named hero, the blast a station blows itself up with and its height, and abilities that
// stop a retreat or lessen its losses.
export const shipTags = () =>
  some(0.3, 'Attach_To_Flagship_During_Space_Battle', word) + some(0.25, 'Victory_Relevant', word) +
  some(0.15, 'Space_Victory_Relevant', word) + some(0.15, 'Respawn_Whole_Team_When_Killed', word) +
  some(0.6, 'Hyperspace', () => random.pick(['Yes', 'yes', 'True', ...WORDS])) +
  some(0.3, 'SFXEvent_Retreat_Engines_Jump', () => random.pick(['Jump', ' Jump ', ''])) +
  some(0.2, 'SFXEvent_Retreat_Start', () => random.pick(['Start', ''])) +
  some(0.2, 'SFXEvent_Retreat_Cancel', () => random.pick(['Cancel', ''])) +
  some(0.08, 'Is_Named_Hero', word) +
  some(0.3, 'Retreat_Self_Destruct_Explosion', () => random.pick(['Shot0', ' Shot1 ', 'Missing', ''])) +
  some(0.2, 'Ranged_Target_Z_Adjust', () => random.pick(['20', '0', '-10', 'x'])) +
  (random.chance(0.15) ? `<Abilities SubObjectList="Yes">${retreatAbilities()}</Abilities>` : '');
const retreatAbilities = () =>
  (random.chance(0.3) ? `<Retreat_Prevention_Ability>${some(0.5, 'Initially_Enabled', word)}` +
    '</Retreat_Prevention_Ability>' : '') +
  (random.chance(0.7) ? '<Retreat_Protection_Ability>' +
    some(0.9, 'Retreat_Loss_Mitigation', () => random.pick(['0.5', '0.25', '1', '-1', 'x'])) +
    some(0.6, 'Stacking_Category', () => random.pick(['0', '1', '2'])) + '</Retreat_Protection_Ability>' : '');

// A faction's tags for its space retreats: the countdown, its line, its sounds, the flight, pursuit and damage.
const SOUNDED = ['Begin', 'Enemy_Begin', 'Cancel', 'Not_Allowed', 'Not_Allowed_Reason_1', 'Not_Allowed_Reason_2',
  'Not_Allowed_Reason_3'];
export const factionTags = () =>
  some(0.6, 'Space_Retreat_Countdown_Seconds', () => random.pick(['0', '0.5', '1', '3', '10', 'x', '-1'])) +
  some(0.4, 'Space_Retreat_Countdown_Text_ID', () => random.pick(['TEXT_RETREAT', ''])) +
  some(0.4, 'Space_Retreat_Countdown_Color_RGBA', () => random.pick(['255,0,0,255', ''])) +
  SOUNDED.map(name => some(0.4, `Space_Retreat_${name}_SFXEvent`, () => random.pick([name, ` ${name} `, '']))).join('') +
  some(0.5, 'Space_Retreat_Unit_Increment_Wait_Frames', () => random.pick(['1', '3', '0', '10', 'x'])) +
  some(0.5, 'Space_Retreat_Flight_Move_Increment', () => random.pick(['500', '100', '0', 'x'])) +
  some(0.4, 'Space_Retreat_Pursue_Max_Speed_Mod_Factor', () => random.pick(['0.5', '2', '0', 'x'])) +
  some(0.4, 'Space_Retreat_Units_Damaged_Mod_Factor', () => random.pick(['0.5', '2', '0', 'x'])) +
  some(0.5, 'SFXEvent_Exit_Into_Hyperspace', () => random.pick(['Exit', ' Exit ', '']));

// An upgrade's: whose it is and its line.
export const upgradeTags = upgrades =>
  some(0.7, 'Affiliation', () => list([...FACTIONS, 'Nobody'], 1, 2)) +
  some(0.25, 'Previous_Upgrade_Level_Type', () => cased(random.pick([...upgrades, 'Missing', ' ']))) +
  some(0.5, 'Next_Upgrade_Level_Type', () => cased(random.pick([...upgrades, 'Missing', ' '])));

// A company's: crossing space as a company; a hero's riding a flagship; and a rider's, who rides one more often than
// not, now and then a unique unit or with a model of its own.
export const companyTags = () => some(0.6, 'Behavior', () => cased('DUMMY_GROUND_COMPANY'));
export const heroTags = () => some(0.5, 'Attach_To_Flagship_During_Space_Battle', word);
export const riderTags = ships =>
  some(0.9, 'Attach_To_Flagship_During_Space_Battle', () => random.pick(['Yes', 'yes', 'True', ...WORDS])) +
  some(0.1, 'Unique_Space_Unit', () => cased(random.pick([...ships, 'Missing']))) +
  some(0.1, 'Space_Model_Name', () => 'Rider.alo');
// The units of the company that escorts a flagship: riders, now and then another.
export const escortUnits = others =>
  Array.from({ length: random.whole(1, 3) }, () => cased(random.chance(0.85) ? 'Rider0' : random.pick(others)))
    .join(', ');

// The game's constant for keeping a squadron.
export const constantTags = () =>
  some(0.4, 'Squadron_Refill_Threshold', () => random.pick(['0.5', '0.25', '1', '0', '0.75', 'x', '2'])) +
  some(0.8, 'Space_Retreat_Allowed_Countdown_Seconds', () => random.pick(['0', '0', '1', '5', '30', 'x'])) +
  some(0.6, 'Space_Retreat_Attrition_Factor', () => random.pick(['0.1', '0.5', '0', '1', '2', 'x']));

// A battle the galaxy hands the world: each side a team with players, its fleet of the case's types and companies
// (some unknown, which the page drops), named by the galaxy, now and then named or leading; the defender's station and
// orbital structures; a linked battle's hero; the upgrades each faction carries; the planet's owner and its weapons;
// the map's markers, one where the defender stands always among them; and the team named the winner.
// A station is of the case's ships that do not fly as squadrons (`grounded`), more often than not.
export function campaignBattleOf(setup, share, ships, upgrades, flown, specials, grounded) {
  const manned = setup.teams.map((_, team) => team).filter(team => setup.players.some(p => p.team === team));
  if (!manned.length || !random.chance(share)) return undefined;
  const companies = flown.filter(name => name.startsWith('Company')),
    types = [...ships, ...ships, ...flown, 'Hero0', ...SUPERWEAPONS, 'Missing'];
  const unit = (side, index) => ({
    gid: `${side}:${index}`,
    type: cased(random.pick(types)),
    company: maybe(0.25, () => cased(random.pick([...companies, 'Missing', '']))),
    unitName: maybe(0.2, () => random.pick(['Ace', 'Red Five', ''])),
    pathfinder: random.chance(0.1)
  });
  const fleet = side => Array.from({ length: random.whole(0, 9) }, (_, index) => unit(side, index));
  const orbital = index =>
    random.chance(0.2) ? cased(random.pick(ships))
      : { type: cased(random.pick([...ships, 'Missing'])), gid: maybe(0.8, () => random.pick([`o:${index}`, ''])),
        unitName: maybe(0.2, () => 'Outpost') };
  const factions = [...new Set([...setup.teams.map(t => t.faction), ...FACTIONS])];
  const degrees = () => random.pick([0, 90, -45, 180, 30.5, 270, random.number(-360, 360)]);
  const marker = () => ({
    type: random.pick(MARKERS),
    pos: [random.number(-3000, 3000), random.number(-3000, 3000), ...(random.chance(0.7) ? [random.pick([0, 50, -20])] : [])],
    rot: [degrees(), degrees(), degrees()]
  });
  return {
    planet: maybe(0.8, () => random.whole(0, 5)),
    attacker: { team: random.pick(manned), units: fleet(0) },
    defender: {
      team: random.pick(manned),
      units: fleet(1),
      station: maybe(0.6, () => {
        const kept = ships.filter(grounded);
        return cased(kept.length && random.chance(0.9) ? random.pick(kept) : random.pick([...ships, '']));
      }),
      orbital: Array.from({ length: random.pick([0, 0, 1, 2, 3]) }, (_, index) => orbital(index))
    },
    linked: maybe(0.25, () => ({ hero: cased(random.pick([...types, ...companies])), pathfinder: random.chance(),
      cinematic: random.pick([0, 1, 2]) })),
    upgrades: maybe(0.7, () => Object.fromEntries(factions.filter(() => random.chance(0.6)).map(faction =>
      [faction, { space: Array.from({ length: random.whole(0, 4) }, () => cased(random.pick([...upgrades, 'Missing']))) }]))),
    planetOwner: maybe(0.5, () => random.pick([...factions, 'Nobody'])),
    planetWeapons: Array.from({ length: random.pick([0, 0, 1, 2]) }, () => cased(random.pick([...specials, 'Missing']))),
    // Always a defending marker, now and then after others: with none the defender stands at the map's very centre,
    // where the port's mend of `canFire` (`bible/Systems/Space.md`) has fighters fire on what the reference's cannot.
    map: [...Array.from({ length: random.whole(0, 3) }, marker), { ...marker(), type: 'Defending Forces Position' },
      ...Array.from({ length: random.whole(0, 7) }, marker)],
    winner: random.pick(manned),
    // The factions the galaxy names as its sides, alone allowed to retreat; skirmish rules now and then; and the
    // player on the page, whose sounds alone are heard.
    sides: maybe(0.5, () => [cased(random.pick(factions)), cased(random.pick(factions))]),
    skirmishRules: random.chance(0.05),
    human: maybe(0.8, () => random.pick(setup.players.map(p => p.id)))
  };
}

// The battle's own steps, set among the case's: a player asks to retreat; the battle steps alone, or after the
// world's turn; time passes; a story's cinematic sends a player's ships out.
export function campaignSteps(setup) {
  const battle = setup.campaignBattle;
  if (!battle) return;
  const ids = [...setup.players.map(p => p.id), 42];
  const steps = setup.afterwards;
  // A request is often followed by time enough for its countdown and flight.
  const asked = () => [{ retreat: random.pick(ids) },
    ...(random.chance(0.7) ? [{ campaignStep: random.pick([0.5, 2]), times: random.whole(10, 60) }] : [])];
  for (let count = random.whole(0, 12); count > 0; count--) {
    const step = random.pick([
      asked,
      asked,
      () => ({ campaignStep: random.pick([1 / 30, 0.1, 0.5, 2]), times: random.whole(1, 40) }),
      () => ({ campaignTurn: random.pick([1 / 30, 0.1]), times: random.whole(1, 12) }),
      () => ({ time: random.pick([1, 10, 31]) }),
      () => ({ cinematic: random.pick(ids), seconds: random.pick([0, 0.5, 2, -1, NaN]) })
    ])();
    steps.splice(random.whole(0, steps.length), 0, ...[step].flat());
  }
}

// Thrown for a battle the galaxy never hands the world, the case left out: one the reference throws on setting it
// out, one whose station is of a type that flies as a squadron (a team's station is a unit in the port), and one
// whose planet's owner is added under a number a player has (the reference adds a second player of that number).
export class CampaignLeftOut {
  constructor(reason) {
    this.reason = reason;
  }
}

// The page's steps that set the battle out, as `main.js` takes them, and what is built after noted.
export function openCampaignBattle(w, m, db, { campaign, superweapon, planetAbilities, Team, Player, spaceCampaign,
  TacticalVictory }) {
  try {
    const opened = open(w, m, db, campaign, superweapon, planetAbilities, Team, Player);
    if (opened) {
      opened.game = play(w, m.campaignBattle, opened.cb, spaceCampaign, TacticalVictory);
      opened.spaceCampaign = spaceCampaign;
    }
    return opened;
  } catch (error) {
    if (error instanceof TypeError) throw new CampaignLeftOut('threw');
    throw error;
  }
}

function open(w, m, db, campaign, superweapon, planetAbilities, Team, Player) {
  const given = m.campaignBattle;
  if (!given) return null;
  const sides = [given.attacker, given.defender];
  const cb = { ...given, attacker: { ...given.attacker }, defender: { ...given.defender } };
  for (const [at, side] of sides.entries()) {
    const known = side.units.map(u => ({ ...u, type: db.type(u.type) })).filter(u => u.type);
    (at ? cb.defender : cb.attacker).units = known;
  }
  const map = { objects: given.map.map(o => ({ type: { name: o.type }, pos: o.pos, rot: o.rot })) };
  const book = campaign.placeCampaignBattle(w, map, w.teams.slice(), cb);
  if (book.station?.isSquad) throw new CampaignLeftOut('flying station');
  w.overrunSides = [w.teams[cb.attacker.team], w.teams[cb.defender.team]];
  // The map's objects the weapons fire from, as the case names them (`placeSpecials`): the markers are none of them.
  const sources = (m.sources || []).map(o => ({ type: db.type(o.type), pos: [o.x, o.y, o.z] }));
  superweapon.placeCampaignSpecialWeapons(w, sources, cb, faction => {
    if (!db.faction(faction)) return null;
    if (w.players.some(p => p.id === w.players.length)) throw new CampaignLeftOut('owner number taken');
    const t = w.addTeam(new Team(w.teams.length, db.faction(faction).name));
    t.mapSide = true;
    return w.addPlayer(new Player(w.players.length, t, { credits: 0, name: db.faction(faction).name }));
  });
  for (const p of w.players)
    if (p.id >= 0)
      planetAbilities.giveFreeUpgrades(cb.upgrades?.[p.factionName]?.space, p.factionName,
        t => p.upgrades.has(t.name.toUpperCase()), t => w.applyUpgrade(p, t));
  book.called = new Map();
  const told = w.onEvent;
  w.onEvent = (kind, data) => {
    told(kind, data);
    if (kind !== 'built' || !data.entity) return;
    const team = data.player.team.id;
    if (!book.called.has(team)) book.called.set(team, []);
    book.called.get(team).push(data.entity);
  };
  return { book, cb };
}

const id = entity => (entity ? entity.id : null);
const encoded = values => values.map(encode);

// The battle as its thread plays it (`spacecampaignworker.js`'s `campaignBattle`), its page told nothing but kept:
// sounds the player on the page hears, the retreat's camera and line as the coordinator holds it, and the story's
// events. Victory never offers a retry.
function play(w, given, cb, spaceCampaign, TacticalVictory) {
  const told = [];
  const game = {
    world: w,
    setup: { net: true, campaign: { ...cb, sides: given.sides, skirmishRules: given.skirmishRules } },
    human: w.players.find(p => p.id === given.human) || null,
    tacticalVictory: new TacticalVictory(),
    tacticalStory: { generic: name => told.push(['generic', name]) },
    audio: { play: (sound, x, y) => told.push(x === undefined ? ['heard', sound] : ['sound', sound, ...encoded([x, y])]) },
    retreatCameraStart: (station, flyers, way, marker) => told.push(['camera', id(station), flyers,
      way && encoded([way.x, way.y, way.z]), marker && encoded([marker.x, marker.y, marker.z])]),
    retreatCameraFrame: frame => told.push(['frame', frame]),
    retreatCameraEnd: () => told.push(['end']),
    retreatLine: () => {
      const active = game.retreat.active;
      told.push(['line', active && [active.text, active.color, encode(active.left)]]);
    },
    told
  };
  game.retreat = spaceCampaign.spaceRetreat(game, game.setup.campaign);
  return game;
}

// A step of the battle's own: what a retreat asked answers is kept.
export function takeCampaign(w, step, opened, turn) {
  try {
    return takeStep(w, step, opened, turn);
  } catch (error) {
    // A battle of one team against itself, which the galaxy never fights, has no enemy to win when a side goes.
    const cb = opened?.cb;
    if (error instanceof TypeError && cb && cb.attacker.team === cb.defender.team) throw new CampaignLeftOut('one team');
    throw error;
  }
}

function takeStep(w, step, opened, turn) {
  const game = opened?.game;
  if (step.retreat !== undefined) {
    const player = w.players.find(p => p.id === step.retreat);
    if (game && player) game.told.push(['asked', game.retreat.request(player)]);
  } else if (step.campaignStep !== undefined || step.campaignTurn !== undefined) {
    for (let count = 0; count < step.times; count++) {
      if (step.campaignTurn !== undefined) turn(w, step.campaignTurn);
      if (!game) continue;
      game.retreat.step(step.campaignStep ?? step.campaignTurn);
      opened.spaceCampaign.stepCinematicJumps(game, step.campaignStep ?? step.campaignTurn);
    }
  } else if (step.cinematic !== undefined) {
    if (game) opened.spaceCampaign.startCinematicRetreat(game, step.cinematic, step.seconds);
  } else return false;
  return true;
}

// What the answer keeps of a campaign's battle: the book, the flagships standing and the riders each was given, the
// retreat's way and place, whether hyperspace is held, each team's `sideBeaten`, and `battleResult` for the winner.
export function campaignOf(w, m, opened, campaign) {
  if (!opened) return null;
  const { book, cb } = opened;
  const result = campaign.battleResult(w, book, cb, m.campaignBattle.winner);
  return {
    entity: [...book.entity].map(([gid, e]) => [gid, e.id]),
    waiting: book.waiting.map(u => [u.gid, u.type.name, u.companyType ? u.companyType.name : null, u.team]),
    absent: book.absent,
    station: id(book.station),
    orbital: [...book.orbital].map(([gid, e]) => [gid, id(e)]),
    called: [...book.called].map(([team, made]) => [team, made.map(e => [e.id, e.type.name])]),
    flagships: [...w.units, ...w.squads].filter(e => e.flagship).map(e => e.id),
    riders: [...(w.flagshipRiders || [])].map(([e, types]) => [e.id, types.map(t => t.name)]),
    retreat: w.retreatDir ? encoded([w.retreatDir.x, w.retreatDir.y, w.retreatDir.z]) : null,
    marker: w.retreatMarker ? encoded([w.retreatMarker.x, w.retreatMarker.y, w.retreatMarker.z]) : null,
    hold: !!w.holdHyperspace,
    beaten: w.teams.map(t => campaign.sideBeaten(w, t)),
    told: opened.game.told,
    won: opened.game.tacticalVictory.winner ? [opened.game.tacticalVictory.winner.team.id,
      opened.game.tacticalVictory.winner.type] : null,
    retreating: [...w.units, ...w.squads].map(e => [e.id, !!e.retreatFlight, !!e.retreated, !!e.holdFire,
      e.targetableUnit ?? null, e.retreatTarget ?? null, !!e.dead]),
    state: w.retreatState ? [w.retreatState.player.id, w.retreatState.phase, [...w.retreatState.list].map(id)] : null,
    done: opened.game.retreat.done,
    jumps: (opened.game.cinematicJumps || []).map(j => [j.e.id, encode(j.at), encode(j.left), !!j.started]),
    result: { ...result, stationLevel: result.stationLevel === undefined ? null : encode(result.stationLevel),
      linkedStation: result.linkedStation === undefined ? 'none'
        : result.linkedStation && [result.linkedStation.type, encode(result.linkedStation.level)] }
  };
}

// The tally: battles, ships placed, waiting, absent and aboard a flagship, flagships, stations and orbital structures
// made, ships called down after, those that live on, and the battles' special weapons.
export function tallyCampaign(tally, w, opened, answer) {
  if (!opened) return;
  const c = (tally.campaign ||= { battles: 0, placed: 0, waiting: 0, absent: 0, flagships: 0, riders: 0, stations: 0,
    orbital: 0, called: 0, alive: 0, linked: 0, beaten: 0 });
  c.battles++;
  c.placed += answer.entity.length;
  c.waiting += answer.waiting.length;
  c.absent += answer.absent.length;
  c.flagships += answer.flagships.length;
  c.riders += answer.riders.reduce((sum, [, types]) => sum + types.length, 0);
  c.stations += answer.station === null ? 0 : 1;
  c.orbital += answer.orbital.filter(([, made]) => made !== null).length;
  c.called += answer.called.reduce((sum, [, made]) => sum + made.length, 0);
  c.alive += answer.result.alive.length;
  c.linked += opened.cb.linked ? 1 : 0;
  c.beaten += answer.beaten.filter(Boolean).length;
  // The retreats: what each request answered, countdowns shown, flights, sides gone and won by, ships flown out,
  // retreated and lost, stations blown up, and the cinematic's jumps.
  const r = (tally.retreats ||= { asked: {}, lines: 0, flights: 0, gone: 0, won: 0, flying: 0, retreated: 0, lost: 0,
    sounds: 0, jumps: 0, jumping: 0 });
  for (const [kind, code] of answer.told) if (kind === 'asked') r.asked[code] = (r.asked[code] || 0) + 1;
  r.lines += answer.told.filter(([kind, line]) => kind === 'line' && line).length;
  r.flights += answer.told.filter(([kind]) => kind === 'camera').length;
  r.sounds += answer.told.filter(([kind]) => kind === 'sound' || kind === 'heard').length;
  r.gone += answer.done ? 1 : 0;
  r.won += answer.won ? 1 : 0;
  r.flying += answer.retreating.filter(row => row[1]).length;
  r.retreated += answer.retreating.filter(row => row[2]).length;
  r.lost += answer.done ? answer.retreating.filter(row => row[6] && !row[2]).length : 0;
  r.jumps += opened.game.cinematicJumps ? 1 : 0;
  r.jumping += answer.jumps.length;
}
