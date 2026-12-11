// Choosing a foe and the damage units track, by the reference's own `LandWorld` (`land.js`): random databases read by
// its `loadGameData` and priority sets by its `loadPrioritySets`, of types ranked, excluded, barred from categories,
// anti-air by mask or name, tracking damage by either list of behaviours, of odd cones and stickiness; two to four
// sides on teams or not, the fog on or not; squads, some the map's own, and units of every side, some dead, flying,
// cloaked, inside, retreating, untargetable, kept out, kept from opportunity, confused, armed, turreted, rooted or set
// up, of odd health, places and hit radii, a priority set or stickiness given to some. Then up to eight steps, each
// time passing or not, units moving and dying, the teams looking about, sides calmed and the computer held, and up to
// twelve asks of: `foesNear`, `edgeMost`, `enemy`, `targetEnemy`, `barred`, `healthShare`, `canFireNow`, `beats`,
// `pickFoe`, `nearestFoe` with guns or none, `trackDamage`, `attackedBy`, `timeToKill`, `sticky` and `rethink`. After
// each, every answer, each unit's damage track, rethink time and anti-air, and the random stream's draws.
import { register } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
process.env.THREE_URL = url('../vendor/three/build/three.module.js');
register(new URL('./three.mjs', import.meta.url).href);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const { db, loadGameData } = await import(url('gamedata.js'));
const land = await import(url('game/land.js'));
const { loadPrioritySets, namedSet } = await import(url('game/priorities.js'));
const { seedSim, simRandomDraws } = await import(url('game/simrandom.js'));

const TYPES = ['T0', 'T1', 'T2', 'Anti_Air_T3', 'T4', 'T5'];
const SETS = ['S0', 'S1', 'S2'];
const CATEGORIES = ['Infantry', 'Vehicle', 'Air', 'Structure', 'AntiAir'];
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');
const typesFile = () => '<Units>' + TYPES.map(name => `<GroundInfantry Name="${name}">` +
  maybe('Targeting_Priority_Set', ['S0', 's1', ' S2 ', 'Missing'], 0.8) +
  maybe('Attack_Category_Restrictions', ['Infantry', 'Vehicle, Air', 'structure|infantry', 'X', ' '], 0.3) +
  maybe('CategoryMask', ['Infantry', 'Vehicle', 'Air', 'Structure', 'AntiAir | Vehicle', 'Infantry | Anti Air', 'antiair'], 0.85) +
  maybe('Property_Flags', ['Big | Slow', 'slow', 'Fast']) +
  maybe('LandBehavior', ['DAMAGE_TRACKING', 'Unit_AI, Damage_Tracking', 'HIDE_WHEN_FOGGED', 'DAMAGE_TRACKING_X', 'TEAM']) +
  maybe('Behavior', ['TEAM', 'damage_tracking', 'SELECTABLE']) +
  maybe('Turret_Rotate_Extent_Degrees', ['360', '90', '0', '180', '45.5', 'x', '200']) +
  maybe('Targeting_Stickiness_Time_Threshold', ['0', '5', '100', 'x', '-1', '1e9']) +
  '</GroundInfantry>').join('') + '</Units>';
const words = (pool, most) => Array.from({ length: random.whole(1, most) }, () => random.pick(pool)).join(random.pick([', ', ' ', '|']));
const prioritiesFile = () => '<Priority_Sets>' + SETS.map(name => `<Priority_Set Name="${random.pick([name, name.toLowerCase()])}">` +
  (random.chance(0.9)
    ? `<Attack_Priorities>${Array.from({ length: random.whole(1, 5) }, () =>
      `${random.pick([...TYPES, ...CATEGORIES, 'Big', 'slow'])}, ${random.pick(['1', '2', '0', '-0', '5.5', '1e30', 'x', '3'])}`).join(', ')}</Attack_Priorities>`
    : '') +
  maybe('Unit_Exclusions', [TYPES[0], TYPES[4], 'T1 T2'], 0.2) + (random.chance(0.2) ? `<Category_Exclusions>${words(CATEGORIES, 2)}</Category_Exclusions>` : '') +
  maybe('Property_Exclusions', ['Fast', 'BIG'], 0.2) + '</Priority_Set>').join('') + '</Priority_Sets>';
const constantsFile = () => '<GameConstants>' + maybe('Health_Low_Percent_Threshold', ['0.33', '0.5', '0', 'x', '1', '0.9']) +
  maybe('AI_SpaceThreatDecayStep', ['0.05', '0.5', '0', 'x', '2']) + '</GameConstants>';
const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const TEAMS = [null, [0, 1], [0, 0, 1], [0, 1, 1, 0], [1, 0, 2]];
const KINDS = ['INFANTRY', 'VEHICLE', 'AIR', 'STRUCTURE'];

const cases = [];
const tally = { worlds: 0, steps: 0, asks: 0, picked: 0, tracked: 0, rethought: 0, switched: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': '<Factions>' + FACTIONS.map(name => `<Faction Name="${name}"/>`).join('') + '</Factions>',
    'Data/XML/Units.xml': typesFile(),
    'Data/XML/TargetingPrioritySetFiles.xml': '<Files><File>Priorities.xml</File></Files>',
    'Data/XML/Priorities.xml': prioritiesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  await loadPrioritySets();
  const seed = random.whole(0, 1e9);
  seedSim(seed);

  const teams = random.pick(TEAMS);
  const factions = FACTIONS.slice(0, teams ? teams.length : random.whole(2, 4));
  const size = random.whole(0, 6);
  const terrain = { size, heights: new Float32Array(size * size), layerIndex: new Uint8Array(size * size),
    layers: [{ texture: 'grass.dds', kind: 0 }], water: null, passability: null };
  const world = new land.LandWorld({ terrain }, null, { factions, teams });
  world.fowOn = random.chance(0.4);
  const sides = factions.length;
  const side = () => (random.chance(0.1) ? random.pick([-1, sides]) : random.whole(0, sides - 1));
  const spread = random.pick([60, 120, 200, 600, 3000]);
  const place = () => (random.chance(0.02) ? NaN : random.number(-spread / 4, spread));
  const squads = Array.from({ length: random.whole(0, 4) }, () => {
    const fields = { type: random.pick(TYPES), side: side(), native: random.chance(0.3), full: random.pick([0, 50, 400, NaN]) };
    const squad = new land.LandSquad(world, db.type(fields.type), fields.side, {});
    Object.assign(squad, { native: fields.native, full: fields.full });
    world.squads.push(squad);
    return { ...fields, full: encode(fields.full) };
  });
  const units = Array.from({ length: random.whole(2, 14) }, () => {
    const most = random.pick([100, 50, 0, NaN]);
    const fields = { x: place(), y: place(), side: side(), dead: random.chance(0.1), flies: random.chance(0.15),
      structure: random.chance(0.15), cloaked: random.chance(0.03), inside: random.chance(0.03), retreating: random.chance(0.03),
      untargetable: random.chance(0.03), limbo: random.chance(0.03), noOpportunity: random.chance(0.06),
      confuseUntil: random.pick([undefined, undefined, undefined, 0, 5, 100]), hitRadius: random.pick([0, 4, 20, 60, -1, NaN]),
      maxHealth: most, health: random.pick([most, most / 4, 0, -5, NaN, 30]), maxShield: random.pick([0, 20, NaN]),
      shield: random.pick([0, 10, NaN]), heading: random.pick([0, 1, -2, 3.1, NaN]), kind: random.pick(KINDS),
      speed: random.pick([0, 10]), turn: random.pick([0, 1]), rooted: random.chance(0.15), setup: random.chance(0.1),
      aimZ: 6, z: 0 };
    const extra = { armed: random.chance(0.6), turret: random.chance(0.35) ? [random.pick([0.5, 1, 3.2]), random.pick([0, 0.4, -1])] : null,
      ranks: random.chance(0.15) ? random.pick([100, 9999, 1e5]) : null, walking: random.chance(0.2),
      prioSet: random.chance(0.15) ? random.pick(['S0', 's2', 'Missing']) : null,
      stickiness: random.chance(0.3) ? random.pick([0, 3, -1, NaN, 1e9]) : null,
      squad: random.whole(-1, squads.length - 1), type: random.pick(TYPES) };
    const unit = land.landUnit({ type: db.type(extra.type), unitName: '', ...fields });
    if (extra.armed) unit.weapon = {};
    if (extra.turret) unit.turret = { extent: extra.turret[0], yaw: extra.turret[1] };
    if (extra.ranks !== null) unit.ranks = { VEHICLE: 9999, INFANTRY: 9999, AIR: extra.ranks, OTHER: 9999 };
    unit.path = extra.walking ? [{ x: 0, y: 0 }] : [];
    if (extra.prioSet) {
      const set = namedSet(extra.prioSet);
      if (set) unit.prioSet = set;
    }
    if (extra.stickiness !== null) unit.stickiness = extra.stickiness;
    if (extra.squad >= 0) {
      unit.squad = world.squads[extra.squad];
      unit.squad.members.push(unit);
    }
    // now and then a unit a column back and 4,096 rows on from the last, whose cell shares its key
    const last = world.units[world.units.length - 1];
    if (last && random.chance(0.1)) [fields.x, fields.y] = [unit.x, unit.y] = [last.x - 128, last.y + 4096 * 128];
    // and units at the last's place, or exactly a reach from it, for ties and edges
    else if (last && random.chance(0.15)) [fields.x, fields.y] = [unit.x, unit.y] = [last.x + random.pick([0, 0, 140, 300, 50]), last.y];
    world.units.push(unit);
    return { ...extra, ...fields, ...Object.fromEntries(['x', 'y', 'confuseUntil', 'hitRadius', 'maxHealth', 'health', 'maxShield',
      'shield', 'heading'].map(key => [key, encode(fields[key])])), stickiness: extra.stickiness === null ? null : encode(extra.stickiness) };
  });
  const count = world.units.length;
  const unitAt = () => random.whole(0, count - 1);
  const reach = () => (random.chance(0.15) ? random.pick([0, NaN, Infinity, 1600, 1400]) : random.pick([50, 140, 300, 90.5, 600]));
  const guns = Array.from({ length: random.whole(0, 2) }, () => {
    const holder = unitAt();
    return { holder, spare: CATEGORIES.map(c => c.toUpperCase()).filter(() => random.chance(0.25)), turret: random.chance(0.3),
      cone: random.pick([360, 90, 45, 180]) * (Math.PI / 180), facing: random.pick([0, 1, NaN, -2]),
      onHead: random.chance(0.6) };
  });
  const gunObjects = guns.map(gun => ({ ...gun, spare: new Set(gun.spare) }));
  // A gun on a turret is on a unit with one, as the reference has it.
  const gunAt = shooter => {
    const at = guns.length && random.chance(0.4) ? random.whole(0, guns.length - 1) : -1;
    return at >= 0 && guns[at].onHead && !world.units[shooter].turret ? -1 : at;
  };
  const gunFor = at => (at >= 0 ? gunObjects[at] : null);
  const listOf = () => Array.from({ length: random.whole(0, count + 2) }, unitAt);
  const id = unit => (unit ? world.units.indexOf(unit) : -1);

  const steps = [];
  for (let stepCount = random.whole(1, 8); stepCount > 0; stepCount--) {
    const step = { dt: random.pick([0, 0, 0.2, 0.5, 1, 3]), moves: [], deaths: [], flights: [], asks: [] };
    world.time += step.dt;
    for (const [at, unit] of world.units.entries()) {
      if (random.chance(0.2)) {
        unit.x += random.pick([0, 30, -130, 400]);
        unit.y += random.pick([0, 30, -130, 400]);
        step.moves.push([at, encode(unit.x), encode(unit.y)]);
      }
      if (random.chance(0.05)) {
        unit.dead = !unit.dead;
        step.deaths.push(at);
      }
      if (random.chance(0.04)) {
        unit.flies = !unit.flies;
        step.flights.push(at);
      }
    }
    step.calm = random.chance(0.15) ? [side()] : [];
    world.calmSides = new Set(step.calm);
    step.suspended = random.chance(0.1);
    world.aiSuspended = step.suspended;
    step.look = world.fowOn && random.chance(0.8);
    if (step.look) world.teamSight();
    for (let asks = random.whole(1, 12); asks > 0; asks--) {
      const kind = random.pick(['near', 'edge', 'enemy', 'share', 'fire', 'beats', 'pick', 'pick', 'nearest', 'nearest', 'track',
        'track', 'attacked', 'kill', 'sticky', 'sticky', 'rethink', 'rethink']);
      const ask = { kind };
      if (kind === 'near') {
        ask.at = [place(), place()];
        ask.reach = reach();
        ask.answer = world.foesNear(ask.at[0], ask.at[1], ask.reach).map(id);
        ask.at = encodeAll(ask.at);
        ask.reach = encode(ask.reach);
      } else if (kind === 'edge') {
        ask.answer = encode(world.edgeMost());
      } else if (kind === 'enemy') {
        const [a, b] = [unitAt(), unitAt()];
        Object.assign(ask, { units: [a, b] });
        const [u, e] = [world.units[a], world.units[b]];
        ask.answer = [world.enemy(u, e), world.targetEnemy(u, e), world.barred(u, e)];
      } else if (kind === 'share') {
        ask.units = [unitAt()];
        ask.answer = encode(world.healthShare(world.units[ask.units[0]]));
      } else if (kind === 'fire' || kind === 'beats') {
        ask.units = kind === 'fire' ? [unitAt(), unitAt()] : [unitAt(), unitAt(), unitAt()];
        ask.gun = gunAt(ask.units[0]);
        const [u, a, b] = ask.units.map(at => world.units[at]);
        ask.answer = kind === 'fire' ? world.canFireNow(u, a, gunFor(ask.gun)) : world.beats(u, a, b, gunFor(ask.gun));
      } else if (kind === 'pick') {
        Object.assign(ask, { units: [unitAt()], among: listOf(), skip: listOf().slice(0, 2), reach: reach(), auto: random.chance(0.5) });
        ask.gun = gunAt(ask.units[0]);
        const skip = random.chance(0.5) ? new Set(ask.skip.map(at => world.units[at])) : null;
        if (!skip) ask.skip = [];
        ask.answer = id(world.pickFoe(world.units[ask.units[0]], ask.among.map(at => world.units[at]), ask.reach, gunFor(ask.gun), skip, ask.auto));
        ask.reach = encode(ask.reach);
      } else if (kind === 'nearest') {
        Object.assign(ask, { units: [unitAt()], all: random.chance(0.7), among: listOf(), reach: reach() });
        ask.gun = gunAt(ask.units[0]);
        const among = ask.all ? world.units : ask.among.map(at => world.units[at]);
        ask.answer = id(world.nearestFoe(world.units[ask.units[0]], among, ask.reach, gunFor(ask.gun)));
        ask.reach = encode(ask.reach);
      } else if (kind === 'track') {
        ask.units = [unitAt(), random.chance(0.8) ? unitAt() : -1];
        ask.damage = random.pick([5, 40, 0, -3, NaN, 200, 1.5]);
        world.trackDamage(world.units[ask.units[0]], ask.damage, ask.units[1] >= 0 ? world.units[ask.units[1]] : null);
        ask.damage = encode(ask.damage);
        tally.tracked++;
      } else if (kind === 'attacked') {
        ask.units = [unitAt()];
        const bySquad = squads.length && random.chance(0.5);
        ask.by = bySquad ? ['squad', random.whole(0, squads.length - 1)] : ['unit', unitAt()];
        ask.answer = world.attackedBy(world.units[ask.units[0]], bySquad ? world.squads[ask.by[1]] : world.units[ask.by[1]]);
      } else if (kind === 'kill') {
        ask.units = [unitAt()];
        ask.answer = encode(world.timeToKill(world.units[ask.units[0]]));
      } else if (kind === 'sticky') {
        ask.units = [unitAt(), unitAt()];
        ask.answer = world.sticky(world.units[ask.units[0]], world.units[ask.units[1]]);
      } else {
        Object.assign(ask, { units: [unitAt(), unitAt()], reach: reach() });
        ask.gun = gunAt(ask.units[0]);
        const [u, t] = ask.units.map(at => world.units[at]);
        ask.answer = id(world.rethink(u, t, ask.reach, gunFor(ask.gun)));
        ask.reach = encode(ask.reach);
        tally.rethought++;
        if (ask.answer !== ask.units[1]) tally.switched++;
      }
      if ((kind === 'pick' || kind === 'nearest') && ask.answer >= 0) tally.picked++;
      step.asks.push(ask);
      tally.asks++;
    }
    step.units = world.units.map(unit => {
      const T = unit.dmgTrack;
      const track = T ? [...encodeAll([T.acc, T.rate, T.next]),
        [...T.by].map(([key, value]) => [key.members ? 'squad' : 'unit', key.members ? world.squads.indexOf(key) : world.units.indexOf(key), encode(value)])] : null;
      return { track, rethinkAt: encode(unit.rethinkAt), antiAir: unit.antiAir ?? null };
    });
    step.draws = simRandomDraws();
    tally.steps++;
    steps.push(step);
  }
  tally.worlds++;
  cases.push({ files: texts, seed, factions, teams, size, fog: world.fowOn, squads, units,
    guns: guns.map(gun => ({ ...gun, cone: encode(gun.cone), facing: encode(gun.facing) })), steps });
}

write(given, cases, tally);
