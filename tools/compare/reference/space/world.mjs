// A space battle's world through the reference's own `World`, `Team`, `Player`, `spawn`, `damage` and `kill`
// (`sim.js`), on random databases read by its `loadGameData` and random setups set up as its battle thread's `setUp`
// (`spacebattleworker.js`) does, its steps that need no model, map or save copied here: teams, then players, then the
// map's objects, then each team's main station. Then steps: units, squadrons and companies hit, killed and made, time
// passing, the map's objects coming back, bounties bought, bonus sources offered, the step's turn for bonuses, story
// powers switched, upgrades taking effect, projectiles' mods running out, units told to launch what they keep and,
// where units play abilities, their own turns and their abilities and squadrons' used, units and squadrons ordered
// (`setOrder`, with orders queued after) and ordered in groups (`orders.js`), held from fire and calmed, sight worked
// out, units shown by their firing and the unit grid looked through; after each step every unit with statuses written
// with them and the mods they set, and after each turn and look about every unit's sight, scan and place; and every
// unit with its combat modifiers, abilities, statuses, sight, scan, movement, firing, squadron and what it keeps, every
// squadron, player and team written with the world's events, what abilities left on the world, the holders of bonuses,
// what the grid found, the shots in flight and the random stream's draws; after each turn, what each unit's hardpoints
// and weapon fired and the shots in flight.
// A turn is the reference's step (`update`), its lines copied here so that the tally can count within it: time passing,
// the map's objects due coming back, hardpoints repaired, interdictors cleared, the unit grid filed, the scans due
// gathered (`ScanAhead`), what waits and is due run, the reveals ended dropped, the units in ships' way filed for the
// path finder, run as its lockstep mode runs it (`deterministic`), abilities waiting and used by themselves, the units'
// turns (`updateSome`), the fighters' decisions, flight and firing (`moveFighters`), each live squadron's turn
// (`updateSquad`), bonuses and projectiles' mods running out, the losing sides paid, the shots in flight stepped
// (`updateProjectiles`), sight worked out every quarter second, an overrun checked and the dead dropped
// (`world-step.mjs`), with group orders' wings joined (`mergeWings`) and the forces sent at a target looked at again
// (`recheckForces`), special weapons' turns (`superweapon.js`) and tactical superweapons' (`tacticalsuperweapon.js`,
// in a campaign's battle that has them, `world-tsw.mjs`). Special weapons are placed where the map's objects have them
// fire from, in a skirmish and now and then outside one, and fired at units and squadrons. The map's asteroid fields,
// nebulae and ion storms are set down, and more over units in play, one that asteroids harm sent off across its own
// (`world-fields.mjs`). A case also has a station's hardpoint worn and repaired, and the two sides a campaign battle
// weighs for an overrun. Buzz droids whose spec names a type are made as swarms, each unit's swarm written with it
// (`world-swarms.mjs`). Players send commands (`commands.js`), what each answers kept (`world-commands.mjs`). The
// world's effects and sounds go nowhere.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, useLibm, writer } from '../common.mjs';
import { SPECIAL_WEAPONS, constantsFile, factionFile, hardpointFile, priorityFile, setupOf, specialFile, unitFile,
  useRandom } from './world-files.mjs';
import { placeSpecials, specialOf, takeSpecials, tallySpecials } from './world-special.mjs';
import { installTsw, takeTsw, tallyTsw, tswFile, tswOf, useTswRandom } from './world-tsw.mjs';
import { fieldFile, fieldsOf, inFields, placeFields, takeField, tallyFields, useFieldRandom }
  from './world-fields.mjs';
import { countSwarms, swarmOf, takeSwarm, tallySwarms, useSwarmRandom } from './world-swarms.mjs';
import { ENDLESS, endCrowds, endIdleCells, endSpawnLoops, endWideSweeps, endedBy } from './world-endless.mjs';
import { keeping, mendAimedHardpoints, squadOf, takeSquads, tallySquadTurns, tallySquads } from './world-squads.mjs';
import { arrivalsOf, countArrivals, mendArrivalLists, takeArrivals, tallyArrivals } from './world-arrive.mjs';
import { PAD_FAILS, RAISE_FAILS, buildsOf, countBuilds, takeBuilds, tallyBuilds } from './world-build.mjs';
import { forceOf, takeGroups, tallyGroups, wingOf } from './world-groups.mjs';
import { beaconsOf, takeCommand, tallyCommands } from './world-commands.mjs';
import { CampaignLeftOut, campaignBattleOf, campaignOf, campaignSteps, openCampaignBattle, takeCampaign, tallyCampaign,
  useCampaignRandom } from './world-campaign.mjs';
import { KEPT_DEAD, KEPT_TARGET, countSteps, endBonuses, endDead, mendMixedSight, stepOf, takeClose, takeRepair,
  tallySteps, useAutomatic } from './world-step.mjs';

const given = options();
const random = new Random(given.seed);
useRandom(random);
useTswRandom(random);
useFieldRandom(random);
useSwarmRandom(random);
useCampaignRandom(random);
useLibm(given.libm);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
// The case's files, by the reference's own key for a path, as windows-1252's bytes; none for any other path.
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const sim = await load('game/sim.js');
const { seedSim, simRandomDraws, simRandomState } = await load('game/simrandom.js');
const { setTacticalRules } = await load('game/tacticalrules.js');
const { MOD } = await load('game/combatmods.js');
const { setBattlePower } = await load('game/battlepowers.js');
const { ScanAhead, UNIT_CELL, UNIT_PAD } = await load('game/scanjobs.js');
const orders = await load('game/orders.js');
const superweapon = await load('game/superweapon.js');
const campaign = await load('game/campaignbattle.js');
const planetAbilities = await load('game/planetabilities.js');
const spaceCampaign = await load('game/spacecampaign.js');
const { TacticalVictory } = await load('game/tacticalvictory.js');
const tacticalSuperweapon = await load('game/tacticalsuperweapon.js');
const { aiUseAbilities } = await load('game/abilities.js');
const { execute } = await load('game/commands.js');
const { loadPrioritySets } = await load('game/priorities.js');
const { pathAt } = await load('game/projflight.js');
const { SHOT_PLAIN } = await load('game/shots.js');
const THREE = await load('../vendor/three/build/three.module.js');
// Effects and sounds: whatever is asked of them, they do nothing.
const nowhere = new Proxy({}, { get: () => () => undefined });

// The steps of `setUp` that need no model, map or save, then the case's steps: the units they made, what uses
// answered, and after each step the units with statuses.
async function setUp(m) {
  sim.resetEntityIds();
  seedSim(m.seed);
  const map = { playMin: m.playMin, playMax: m.playMax, objects: [] };
  const w = new sim.World({ scene: new THREE.Scene(), fx: nowhere, audio: nowhere, map });
  w.modelOpts = { headless: true };
  w.artReady = () => true;
  endIdleCells(w);
  endSpawnLoops(w, tally);
  endWideSweeps(w, tally);
  endCrowds(w, tally);
  mendAimedHardpoints(w);
  countArrivals(w);
  countBuilds(w);
  countSteps(w);
  mendMixedSight(w);
  const events = [];
  w.onEvent = (name, e) => events.push({ name, unit: id(e.unit ?? e.entity ?? e.pad), killer: id(e.killer),
    team: id(e.team), winner: id(e.winner), level: e.level === undefined ? null : encode(e.level),
    player: id(e.player ?? e.beacon?.owner), by: id(e.by), replaced: id(e.replaced), station: id(e.station),
    old: id(e.old), type: e.type ? e.type.name : e.beacon ? e.beacon.type.name : 'null', on: e.on ?? null,
    weapon: e.weapon ? w.specialWeapons.indexOf(e.weapon) : null, target: id(e.target) });
  await w.paths.deterministic();
  countSwarms(w);
  // The number of the world's first shot: the reference counts shots across worlds.
  const addShot = w.addShot.bind(w);
  w.addShot = made => {
    w.firstShot ??= made.id;
    return addShot(made);
  };
  // How often shots are launched, strike, end and stun, blasts and shots at points are set off, and something is set
  // to wait, for the tally.
  w.counts = { launched: 0, struck: 0, ended: 0, blasts: 0, atPoints: 0, stunned: 0, timers: 0, jumps: 0,
    arrivalFires: 0 };
  for (const [name, key] of [['addShot', 'launched'], ['shotStruck', 'struck'], ['shotEnded', 'ended'],
    ['areaDamage', 'blasts'], ['launchPoint', 'atPoints'], ['ionStun', 'stunned'], ['delayed', 'timers'],
    ['startHyperspace', 'jumps'], ['arrivalFire', 'arrivalFires']]) {
    const counted = w[name].bind(w);
    w[name] = (...given) => {
      w.counts[key]++;
      return counted(...given);
    };
  }
  w.fog = !!m.fog;
  w.fogLifted = m.fogLifted;
  w.autofire = m.autofire;
  w.skirmish = !!m.skirmish;
  w.campaign = !!m.campaign;
  w.tacticalRules = setTacticalRules(m.rules || { campaign: w.campaign });
  const teams = m.teams.map((tm, i) => {
    const t = w.addTeam(new sim.Team(i, tm.faction));
    t.mapSide = !!tm.mapSide;
    // A heading not a number is none, as the port reads one: a unit called in there faces 0 (`arrive`).
    t.spawnPoints.push(...tm.spawnPoints.map(s => (Number.isNaN(s.heading) ? { ...s, heading: undefined } : s)));
    return t;
  });
  for (const p of m.players) {
    const pl = w.addPlayer(new sim.Player(p.id, teams[p.team], { human: p.human, credits: p.credits, popCap: p.popCap,
      color: new THREE.Color(p.color), difficulty: p.difficulty, name: p.name }));
    if (p.adjust) pl.adjust = { ...p.adjust, build: { space: p.adjust.buildSpace } };
    if (p.aiPlayerType) pl.aiPlayerType = p.aiPlayerType;
    if (p.campaignTech !== undefined) pl.campaignTech = p.campaignTech;
    if (Number.isFinite(p.creditCap)) pl.creditCap = p.creditCap;
    if (p.autofire !== undefined) pl.autofire = p.autofire;
    if (p.spawn) pl.spawn = p.spawn;
    if (p.upgrades) for (const u of p.upgrades) pl.upgrades.add(u);
  }
  placeSpecials(w, m, db, superweapon);
  placeFields(w, m, db);
  const byId = id => (id < 0 ? w.neutral : w.players.find(p => p.id === id));
  for (const x of m.mapObjects) {
    const ty = db.type(x.type),
      owner = byId(x.player);
    if (!ty || !owner) continue;
    const u = w.spawn(ty, owner, x.x, x.y, x.heading);
    if (!u || u.isSquad) continue;
    u.z = x.z || 0;
    u.roll = x.roll;
    u.pitch = x.pitch;
    u.mapIndex = x.mapIndex;
  }
  m.teams.forEach((tm, i) => {
    if (tm.station !== null) {
      const u = w.units.find(u => u.mapIndex === tm.station);
      if (u) teams[i].station = teams[i].firstStation = u;
    }
  });
  w.recountPop();
  // The two sides a campaign battle weighs for an overrun, as its battle thread sets them.
  if (m.overrunSides) w.overrunSides = m.overrunSides.map(i => w.teams[i]).filter(Boolean);
  installTsw(w, m, db, tacticalSuperweapon);
  events.length = 0;
  // A campaign's battle set out as its page sets it out, its events kept.
  const opened = openCampaignBattle(w, m, db, { campaign, superweapon, planetAbilities, Team: sim.Team,
    Player: sim.Player, spaceCampaign, TacticalVictory });
  const made = [],
    deploys = [],
    uses = [],
    held = [],
    looks = [],
    scans = [],
    fires = [],
    calls = [],
    asked = [],
    moved = [];
  m.afterwards.forEach((step, index) => {
    if (!takeCampaign(w, step, opened, turn)) made.push(...take(w, step, byId, uses, looks, deploys, calls, asked, moved));
    for (const u of w.units)
      if (u.statuses.length)
        held.push({ step: index, unit: u.id, statuses: u.statuses.map(status), abilityMods: abilityMods(u) });
    if (step.turn !== undefined || step.sight || step.scan !== undefined) scans.push({ step: index, units: w.units.map(scanned) });
    if (step.turn !== undefined)
      fires.push({ step: index, units: w.units.map(firing), shots: w.projectiles.length,
        flying: w.projectiles.map(flying(w)), timers: w.timers.length });
  });
  return { w, made, deploys, events, uses, held, looks, scans, fires, calls, asked, moved, opened };
}

// Whether ships pass through a unit (`sim.js`'s `flownThrough`, copied): a field, or a structure that is no obstacle.
const isFieldType = t => t.bool('Is_Asteroid_Field') || t.bool('Is_Nebula') || t.bool('Is_Ion_Storm');
const flownThrough = u =>
  (u.isField ??= isFieldType(u.type) || (u.isStructure && !u.type.behaviors().has('SPACE_OBSTACLE')));

// The unit grid as `updateBegin` files it, its lines copied.
function fileUnits(w) {
  const units = w.units;
  const ug = w.unitGrid || (w.unitGrid = new Map());
  for (const l of ug.values()) l.length = 0;
  let hitReach = 0;
  const cells = w.unitGridCells;
  cells.minX = cells.minY = Infinity;
  cells.maxX = cells.maxY = -Infinity;
  for (let i = 0; i < units.length; i++) {
    const o = units[i];
    o.gridAt = i;
    if (o.dead) continue;
    if (o.hitRadius > hitReach) hitReach = o.hitRadius;
    const cellX = Math.floor(o.x / 1024),
      cellY = Math.floor(o.y / 1024);
    if (cellX < cells.minX) cells.minX = cellX;
    if (cellX > cells.maxX) cells.maxX = cellX;
    if (cellY < cells.minY) cells.minY = cellY;
    if (cellY > cells.maxY) cells.maxY = cellY;
    const k = cellX * 65536 + cellY;
    let l = ug.get(k);
    if (!l) ug.set(k, (l = []));
    l.push(o);
  }
  w.unitGridN = units.length;
  w.unitGridHitReach = hitReach;
}

// Whether fighters steer round a type (`sim.js`'s `inLookTree`, copied).
const LOOK_LAYERS = new Set(['CAPITAL', 'FRIGATE', 'CORVETTE', 'STATICOBJECT', 'SUPERCAPITAL']);
const inLookTree = t =>
  (t._look ??= !isFieldType(t) && t.str('Space_Layer').toUpperCase().split(/[|,\s]+/).some(k => LOOK_LAYERS.has(k)));
const PROBE_CELL = 1024,
  PROBE_PAD = 80;

// The units fighters steer round, filed as `updateBegin` files them, its lines copied.
function fileObstacles(w) {
  w.obstacles = w.units.filter(o => !o.dead && !o.hyper && inLookTree(o.type));
  const grid = w.obstacleGrid || (w.obstacleGrid = new Map());
  for (const l of grid.values()) l.length = 0;
  for (const o of w.obstacles) {
    const c = w.cullOf(o),
      r = Math.max(o.radius || 0, o.hitRadius || 0, o.collR || 0,
        c ? Math.hypot(c[0] - o.x, c[1] - o.y) + Math.hypot(c[3], c[4]) : 0) + PROBE_PAD;
    if (r <= PROBE_PAD) continue;
    const x0 = Math.floor((o.x - r) / PROBE_CELL),
      x1 = Math.floor((o.x + r) / PROBE_CELL),
      y0 = Math.floor((o.y - r) / PROBE_CELL),
      y1 = Math.floor((o.y + r) / PROBE_CELL);
    for (let ix = x0; ix <= x1; ix++)
      for (let iy = y0; iy <= y1; iy++) {
        const k = ix * 65536 + iy;
        let l = grid.get(k);
        if (!l) grid.set(k, (l = []));
        l.push(o);
      }
  }
}

// The last two places a unit had before its moves (`sim.js`'s `shiftHistory`, copied).
function shiftHistory(u) {
  u.l2x = u.l1x;
  u.l2y = u.l1y;
  u.l2z = u.l1z;
  u.l1x = u.x;
  u.l1y = u.y;
  u.l1z = u.z;
}

// A turn of the units, with what `updateBegin` and `updateEnd` do about it that is ported.
function turn(w, dt) {
  w.stepDt = dt;
  w.stepAt = 0;
  w.time += dt;
  w.launches = 0;
  if (w.respawns.length) w.respawnDue();
  if (w.repairs && w.repairs.size) w.tickRepairs(dt);
  w.interdictors.length = 0;
  fileObstacles(w);
  fileUnits(w);
  (w.ahead ||= mendArrivalLists(new ScanAhead(), UNIT_CELL, UNIT_PAD)).prepare(w.units, dt);
  if (w.timers.length) {
    const due = w.timers.filter(t => t.at <= w.time);
    if (due.length) {
      w.timers = w.timers.filter(t => t.at > w.time);
      for (const t of due) t.fn();
    }
  }
  if (w.reveals.length)
    w.reveals = w.reveals.filter(r => r.until > w.time && !(r.by && (r.by.state === 'over' || r.by.env !== r.env)));
  w.solid.length = 0;
  for (const u of w.units) if (!u.dead && !u.isFighter && !u.hyper && !(u.isPad && !u.isStation) && !flownThrough(u))
    w.solid.push(u);
  w.paths.sync();
  useAutomatic(w, dt, aiUseAbilities);
  w.updateSome(Infinity);
  // `moveFighters`.
  w.fighterDecisions.run(dt);
  for (const u of w.units) if (u.isFighter && !u.dead && !u.hyper && u.l1x !== undefined) shiftHistory(u);
  tally.decidedWhole += w.fighterDecisions.kernelSquads.length;
  const flown = w.fighterMoves.run(dt);
  tally.flown += flown.length;
  tally.tailing += flown.filter(u => u.fstate.partner).length;
  tally.looping += flown.filter(u => u.fstate.loop !== undefined).length;
  for (const u of flown) {
    if (u.dead || u.suspended) continue;
    if (u.fstate.fireAt) tally.fightersSet += 1;
    const shots = w.projectiles.length,
      pulsing = u.hardpoints.filter(hp => hp.pulsesLeft > 0).length;
    w.fireFighterWeapons(u, dt);
    tally[u.weapon ? 'fighterShots' : 'fighterHardpointShots'] += w.projectiles.length - shots;
    tally.fighterVolleys += Math.max(0, u.hardpoints.filter(hp => hp.pulsesLeft > 0).length - pulsing);
  }
  w.ahead.clear();
  if (w.wings.length) orders.mergeWings(w);
  if (w.forces.length) orders.recheckForces(w);
  const before = w.squads.map(s => s.fighters.length);
  for (const s of w.squads) if (!s.dead) w.updateSquad(s, dt);
  tally.replenished += before.reduce((sum, count, index) => sum + w.squads[index].fighters.length - count, 0);
  tallySquadTurns(tally, w);
  endBonuses(w, dt);
  w.updateProjectiles(dt);
  if ((w.fogTimer -= dt) <= 0) {
    w.fogTimer = 0.25;
    w.updateVisibility();
  }
  endDead(w, dt);
  w.paths.flush();
}

// What the unit grid finds about a point: the units near it, the nearest that passes a test (from a unit, where the
// step names one), those about it and a second point that pass, and the enemy a homing shot there would seek.
function look(w, step, at) {
  const accept = { all: () => true, team: u => u.player.team === w.teams[step.team], odd: u => u.id % 2 === 1,
    armed: u => !!u.hasWeapons }[step.accept];
  const point = { x: step.x, y: step.y },
    from = (step.from !== undefined && at(step.from)) || point,
    second = step.second ? { x: step.second.x, y: step.second.y } : null,
    team = step.team === undefined ? null : w.teams[step.team] ?? null;
  return { near: w.near(point, step.range, []).map(id), nearest: id(w.nearestUnit(from, accept)),
    around: w.unitsAround(point, step.range, second, second ? step.second.range : 0, accept, []).map(id),
    seek: id(w.seekTarget({ x: step.x, y: step.y, z: step.z, scan: step.seek, team })) };
}

// An order as a step gives it, its target a unit by its place, or now and then a squadron by its place where there is
// that one.
const orderMade = (w, at) => given => {
  const o = { kind: given.kind };
  if (given.point) Object.assign(o, given.point);
  if (given.target !== undefined) o.target = at(given.target);
  if (given.targetSquad !== undefined && w.squads[given.targetSquad]) o.target = w.squads[given.targetSquad];
  for (const key of ['face', 'startAt', 'pace', 'reach', 'meetAt', 'hunt', 'through', 'group'])
    if (given[key] !== undefined) o[key] = given[key];
  if (given.offset) o.offset = { ...given.offset };
  return o;
};

// A step once the world is set up: the number of a unit it made, if it makes one. What a use answers is kept.
function take(w, step, byId, uses, looks, deploys, calls, asked, moved) {
  const at = index => (index === undefined ? null : w.units[index] ?? null);
  if (takeGroups(w, step, orders, moved) || takeCommand(w, step, execute, superweapon)) return [];
  if (takeSquads(w, step, orderMade(w, at), deploys)) return [];
  if (takeArrivals(w, step, byId, db, calls)) return [];
  if (takeBuilds(w, step, byId, db, asked)) return [];
  if (takeRepair(w, step, byId, uses) || takeClose(w, step, uses) || takeSpecials(w, step, byId, uses)) return [];
  if (takeTsw(w, step, byId) || takeField(w, step, db, orders) || takeSwarm(w, step, uses)) return [];
  if (step.kill !== undefined) {
    if (w.units[step.kill]) w.units[step.kill].dead = true;
  } else if (step.hit !== undefined) {
    const target = at(step.hit);
    const hp = step.hp && at(step.hp[0]) ? at(step.hp[0]).hardpoints[step.hp[1]] ?? null : null;
    const opts = { damageType: step.damageType, hp, attacker: step.attacker === undefined ? null : byId(step.attacker),
      from: at(step.from), proj: step.proj === undefined ? null : db.type(step.proj), shields: step.shields,
      hull: step.hull, script: step.script };
    if (target) w.damage(target, step.amount, opts);
  } else if (step.die !== undefined) {
    if (at(step.die)) w.kill(at(step.die), step.attacker === undefined ? null : byId(step.attacker));
  } else if (step.time !== undefined) w.time += step.time;
  else if (step.respawn) w.respawnDue();
  else if (step.bounty !== undefined) {
    const p = byId(step.bounty);
    for (const ab of db.type(step.type).sub('Abilities'))
      for (const a of ab.children)
        if (p && p.id >= 0 && a.tag.toLowerCase() === 'bounty_on_faction_ability')
          w.bounty.add(p, a, step.type.toUpperCase(), w.players.filter(q => q.id >= 0 && q.team === p.team));
  } else if (step.flags !== undefined) {
    const u = at(step.flags);
    if (u) Object.assign(u, { invulnerable: step.invulnerable, limbo: step.limbo, cannotDie: step.cannotDie });
  } else if (step.bountyOff !== undefined) w.bounty.enabled = !step.bountyOff;
  else if (step.offer !== undefined) w.bonusSource(db.type(step.offer), byId(step.owner), at(step.host), step.alias,
    step.carried);
  else if (step.tick) w.tickBonuses();
  else if (step.turn !== undefined) {
    for (let count = 0; count < step.times; count++) turn(w, step.turn);
  } else if (step.order !== undefined) {
    const u = at(step.order),
      made = orderMade(w, at);
    if (u) u.setOrder(made(step), step.keep);
    if (u && step.queue) u.queue = step.queue.map(made);
  } else if (step.opportunity !== undefined) {
    if (at(step.opportunity)) at(step.opportunity).noOpportunity = step.held;
  } else if (step.holdFire !== undefined) {
    if (at(step.holdFire)) at(step.holdFire).holdFire = step.held;
  } else if (step.calm !== undefined) {
    const t = w.teams[step.calm];
    w.calmTeams ||= new Set();
    if (t && step.held) w.calmTeams.add(t);
    else if (t) w.calmTeams.delete(t);
  } else if (step.sight) w.updateVisibility();
  else if (step.scan !== undefined) {
    if (at(step.scan)) w.scan(at(step.scan));
  }
  else if (step.fired !== undefined) {
    if (at(step.fired) && at(step.target)) w.firedOn(at(step.fired), at(step.target));
  } else if (step.look !== undefined) looks.push(look(w, step, at));
  else if (step.use !== undefined) {
    const able = w.units.filter(o => o.abilities.length),
      t = step.target,
      squad = step.squad === undefined ? null : w.squads[step.squad] ?? null,
      u = squad ?? (step.able ? able[step.use % able.length] ?? null : at(step.use)),
      kind = step.kind ?? u?.abilities[step.able ? step.which % u.abilities.length : step.which]?.def.kind ?? 'NOPE';
    const enemies = () => w.units.filter(o => !o.dead && o.player.id >= 0 && o.player.team !== u.player.team);
    const aimed = u?.abilities.find(a => a.def.kind === kind)?.def.target;
    const fit = () => (aimed === 'unit' ? enemies()[t.fit] ?? null : aimed === 'point'
      ? enemies()[t.fit] ?? { x: t.x, y: t.y } : null);
    const target = !t || !u ? null : t.fit !== undefined ? fit() : t.enemy !== undefined ? enemies()[t.enemy] ?? null
      : t.unit !== undefined ? at(t.unit) : t.squad !== undefined ? w.squads[t.squad] ?? null : { x: t.x, y: t.y };
    if (u) uses.push(w.useAbility(u, kind, step.on, target, !!step.approach) ?? null);
  } else if (step.expire) w.projectileMods.tick(w.time, (u, pm) => {
    if (u.cmods && u.cmods.drop(pm)) u.applyBonuses();
  });
  else if (step.upgrade !== undefined) {
    if (byId(step.player)) w.applyUpgrade(byId(step.player), db.type(step.upgrade));
  }
  else if (step.power !== undefined) {
    const ty = db.type(step.type);
    if (setBattlePower(w, step.power, ty.name, step.ability, step.disabled) || step.always) w.refreshBonuses(ty);
  } else {
    const owner = byId(step.player);
    const opts = { hyperspace: !!step.jump },
      u = owner ? w.spawn(db.type(step.type), owner, step.x, step.y, step.heading, opts) : null;
    return [u ? u.id : null];
  }
  return [];
}

const numbers = object => Object.fromEntries(Object.entries(object).map(([key, value]) => [key, encode(value)]));
const encoded = list => list.map(encode);
const strays = map => [...map].map(([category, distance]) => [category, encode(distance)]);
const hardpoint = (h, all) => ({
  definition: h.def.name, kind: h.kind, mesh: h.mesh, route: h.route ? all.indexOf(h.route) : null,
  projectile: h.proj ? h.proj.name : null, damageType: h.damageType, modes: h.modes,
  delays: h.delays ? numbers(h.delays) : null, inaccuracy: strays(h.inaccuracy), restrict: [...h.restrict],
  flags: [h.alive, h.targetable, h.destroyable, !!h.forward, h.randomBetweenBones],
  numbers: encoded([h.maxHealth, h.health, h.range, h.minRange, h.coneWidth, h.coneHalf, h.coneUp, h.turret,
    h.rechargeMin, h.rechargeMax, h.pulses, h.pulseDelay, h.projDamage, h.cooldown, h.pulsesLeft, h.pulseTimer,
    h.fireIndex, h.facing])
});
const weapon = g => g && {
  projectile: g.proj.name, damageType: g.damageType, inaccuracy: g.inaccuracy.map(strays), fixed: g.fixed,
  numbers: encoded([g.pulses, g.pulseDelay, g.recharge, g.energy, g.cooldown, g.pulsesLeft, g.pulseTimer, g.range,
    g.damage, g.muzzleIndex])
};
// What an ability is set on: a unit by its number, or a point.
const aim = t => (!t ? null : t.type ? { unit: t.id } : encoded([t.x, t.y]));
const ability = a => ({ flags: [a.active, a.auto, a.pend],
  numbers: encoded([a.timer, a.cooldown, a.acc, a.span ?? NaN]),
  data: a.data && { target: aim(a.data.target), fired: !!a.data.fired, t: encode(a.data.t ?? NaN) } });
const status = s => ({ kind: s.kind, source: !s.source ? null : s.source instanceof sim.Team ? { team: s.source.id }
  : { unit: s.source.id }, owner: id(s.owner), flags: [!!s.sparks, !!s.mark],
  numbers: encoded([s.dur, s.until, s.speed ?? 1, s.damageTaken ?? 1, s.damageDealt ?? 1, s.weaponDelay ?? 1,
    s.shieldRegen ?? 1, s.shieldDps ?? 0, s.dps ?? 0]) });
// The mods a unit's abilities and statuses set.
const abilityMods = u => [u.mods.diminish, ...encoded([u.mods.weaponDelay, u.mods.shieldRegen, u.mods.shieldInterval,
  u.mods.energyRegen, u.mods.energyInterval, u.mods.speed, u.mods.damageTaken, u.mods.damageDealt])];
const heal = h => ({
  single: h.single, categories: h.cats, types: h.types, excluded: h.excluded,
  numbers: encoded([h.range, h.percent, h.amount, h.interval, h.timer])
});
const incomeMod = m => ({ stack: m.stack, source: m.source, numbers: encoded([m.mult, m.add]) });
// A unit the map did not place has no pitch, which the reference reads as 0 wherever it reads one; the port's is 0.
const unit = u => ({
  id: u.id, type: u.type.name, player: u.player.id, unitName: u.unitName, sizeClass: u.sizeClass, armor: u.armor,
  shieldArmor: u.shieldArmor, layer: u.layer, mapIndex: u.mapIndex ?? null,
  flags: [u.dead, u.revealsFiring, u.isFighter, u.isMobile, u.isPad, u.isStation, u.isStructure, u.attackMoveStops,
    u.asteroidDamage, u.underConstruction, u.selectable, u.targetableUnit, u.hpDriven, u.hpDies, u.hasWeapons,
    !!u.modsIncome],
  numbers: encoded([u.x, u.y, u.z, u.heading, u.roll, u.pitch ?? 0, u.speed, u.scale, u.maxSpeed, u.minSpeed,
    u.turnRate, u.bankAngle, u.rollRate, u.accel, u.maxShield, u.shield, u.shieldRate, u.attackRange, u.pop,
    u.baseHealth, u.maxHealth, u.health, u.scanTimer, u.radius, u.hitRadius, u.height, u.revealRange, u.visualRadius,
    u.ringSize, u.ringZ, u.selectScale, u.maxRange, u.engageRange, u.spawnTimer, u.spawnDelay ?? NaN]),
  energy: u.energy && numbers(u.energy),
  hardpoints: u.hardpoints.map(h => hardpoint(h, u.hardpoints)),
  weapons: u.weapons ? u.weapons.map(weapon) : null,
  weaponIndex: u.weaponIndex, weapon: u.weapons ? u.weapons.indexOf(u.weapon) : null,
  income: u.income && {
    skirmish: u.income.skirmish,
    numbers: encoded([u.income.value, u.income.interval, u.income.timer, u.income.rate ?? NaN])
  },
  heals: (u.heals || []).map(heal),
  buildList: u.buildList.map(t => t.name),
  ...keeping(u),
  capture: u.capture && { by: id(u.capture.by),
    numbers: encoded([u.capture.radius, u.capture.time, u.capture.progress]) },
  padOwner: id(u.padOwner),
  turn: encoded([u.shieldTick, u.flyTimer ?? NaN]),
  abilities: u.abilities.map(ability), passives: (u.passives || []).map(ability), bonus: numbers(u.bonus),
  statuses: u.statuses.map(status), cloaked: u.cloaked, target: id(u.target), jammedAt: encode(u.jammedAt),
  abilityMods: abilityMods(u),
  mods: [u.cmods ? u.cmods.size : 0, ...Object.values(MOD).map(kind => encode(u.cmods ? u.cmods.sum(kind) : 0))],
  scripted: [!!u.invulnerable, !!u.limbo, !!u.cannotDie],
  // What hits left, unset until a hit sets them; a loss rate unset is read as none.
  hurt: encoded([u.shieldDownTimer, u.lastNormalHit < 0 ? NaN : u.lastNormalHit, u.lossRate ?? 0, u.lossAt ?? 0, u.hurtByNext ?? NaN,
    u.lastHitTime, u.stationLevel ?? NaN]),
  hurtBy: [...(u.hurtBy || [])].map(([from, r]) => [from.id, ...encoded([r.v, r.at, r.tracked])]),
  sight: { seenBy: u.seenBy, everSeenBy: u.everSeenBy,
    lastSeen: (u.lastSeen || []).map(s => [s.team.id, ...encoded([s.cell, s.at])]),
    spotted: (u.spotted || []).map(s => [s.team.id, ...encoded([s.cx, s.cy, s.n, s.until])]) },
  scan: { order: u.order.kind === 'attack' ? id(u.order.target) : null, enemies: u.enemies.map(id),
    pickAt: encode(u.pickAt ?? NaN), held: !!u.noOpportunity },
  moving: moving(u),
  fire: fire(u),
  fields: inFields(u),
  swarm: swarmOf(u)
});
// A hardpoint of a unit, by the unit's number and its place.
const hpOf = h => (h ? [h.unit.id, h.unit.hardpoints.indexOf(h)] : null);
// How a unit fires: where it stood as the last two steps began, its own weapon's aim, whether it holds its fire, the
// hardpoint its attack aims at, and each hardpoint's target, the hardpoint of it, its rules, when it next looks for a
// target and the unit a player set it on, and where it sits.
const fire = u => ({
  history: u.l1x === undefined ? null : encoded([u.l1x, u.l1y, u.l1z, u.l2x ?? NaN, u.l2y ?? NaN, u.l2z ?? NaN]),
  aim: encode(u.aim ?? NaN), holdFire: !!u.holdFire, orderHp: hpOf(u.orderHp), targetHp: hpOf(u.targetHp),
  hardpoints: u.hardpoints.map(h => ({ target: id(h.target), targetHp: hpOf(h.targetHp),
    rules: h.rules ? [h.rules.manual, h.rules.idle, h.rules.busy] : null, lookAt: encode(h.lookAt ?? NaN),
    manual: id(h.manual), local: encoded([h.local.x, h.local.y, h.local.z]) }))
});
// Each hardpoint's target and wait, and its own weapon's, after a turn.
const firing = u => [u.id, u.hardpoints.map(h => [id(h.target), ...encoded([h.cooldown, h.pulsesLeft, h.pulseTimer])]),
  u.weapon ? encoded([u.weapon.cooldown, u.weapon.pulsesLeft, u.weapon.pulseTimer]) : null];
// A shot, its number counted from the world's first, as the port counts them: what its row in the store holds, what
// it was fired with, and its path where it has one, as its length and the points a third and two thirds along it.
const shotOf = (w, first) => p => {
  const s = w.shots,
    r = p.row,
    along = d => {
      const at = pathAt({ x: 0, y: 0, z: 0 }, p.path, d);
      return [at.x, at.y, at.z];
    };
  return { id: s.id[r] - first, def: p.def.name, cat: p.cat, target: id(p.target), targetHp: hpOf(p.targetHp),
    team: id(p.team), owner: id(p.owner), from: id(p.from), damageType: p.damageType,
    row: { kind: s.kind[r] === SHOT_PLAIN ? 'plain' : 'general', team: id(s.team[r]),
      flags: [!!s.dead[r], !!s.hidden[r], !!s.homingFlag[r]], numbers: encoded([s.x[r], s.y[r], s.z[r], s.vx[r],
      s.vy[r], s.vz[r], s.age[r], s.flown[r], s.speed[r], s.reach[r], s.life[r]]) },
    flags: [!!p.shields, !!p.hull, !!p.homing],
    numbers: encoded([p.ox, p.oy, p.oz, p.sx, p.sy, p.sz, p.aim?.x, p.aim?.y, p.aim?.z, p.fall, p.damage, p.mult,
      p.blastRange, p.blastDamage, p.turn, p.scan]),
    path: p.path ? encoded([p.path.total, ...along(p.path.total / 3), ...along((p.path.total * 2) / 3)]) : null };
};
// A shot in flight after a turn: its number as the reference counts it, where it is, its point where it flies to one,
// its target, its wait, whether it is shot down and whether it has hit.
const flying = w => p => {
  const s = w.shots,
    r = p.row;
  return [s.id[r], encoded([s.x[r], s.y[r], s.z[r], s.flown[r], s.age[r], p.wait ?? 0]), id(p.target), !!s.dead[r],
    !!p.hitDone];
};
// A unit's sight and scan after a turn or a look about.
const scanned = u => [u.id, u.seenBy, id(u.target), u.enemies.map(id), encode(u.pickAt ?? NaN),
  encoded([u.x, u.y, u.heading, u.speed])];
// An order as the port reads it: its kind, point, target, wing, guard, force and hardpoint, numbers unset as not
// numbers, offset, and whether it has come within reach, the hunt gave it, a dogfight gave it and its squadron stood
// as one that has arrived then.
const order = o => ({ kind: o.kind, point: o.x === undefined ? null : encoded([o.x, o.y]), target: id(o.target),
  wing: o.wing ? o.wing.id : null, guard: id(o.guard), force: o.force ? o.force.id : null, hp: hpOf(o.hp),
  numbers: encoded([o.face ?? NaN, o.startAt ?? NaN, o.pace ?? NaN, o.reach ?? 0, o.meetAt ?? NaN, o.checkX ?? NaN,
    o.checkY ?? NaN, o.checkAt ?? NaN, o.through ?? 0, o.group ?? 0]),
  offset: o.offset ? encoded([o.offset.x, o.offset.y]) : null,
  flags: [!!o.reached, !!o.hunt, !!o.auto, !!o.wasAlone] });
// How a unit moves: its order and those queued, its home, its turn where it stands, the speed it may go at, its
// guard, hunt and broadsides, where it stops (`slotAt`), and its route: the goal, how many points (-1 for none), the
// one steered for, and whether it was found under the order it is under.
const moving = u => ({ order: order(u.order), queue: (u.queue || []).map(order),
  slotAt: u.slotAt ? encoded([u.slotAt.x, u.slotAt.y]) : null,
  home: u.homeOf === undefined ? null : encoded([u.home.x, u.home.y]), homeIsOrder: u.homeOf === u.order,
  numbers: encoded([u.tip ?? NaN, u.cruise ?? NaN, u.huntTimer ?? 0]), going: !!u.going,
  guard: [id(u.guardFollow), u.guardAt ? encoded([u.guardAt.x, u.guardAt.y]) : null, id(u.guardOf)],
  sides: u.sides ? encoded(u.sides) : null,
  route: u.route ? { goal: encoded([u.route.gx, u.route.gy]), points: u.route.pts ? u.route.pts.length : -1,
    next: u.route.i, isOrder: u.route.order === u.order } : null });
const player = p => ({
  id: p.id, team: p.team.id, factionName: p.factionName, human: !!p.human, name: p.name, difficulty: p.difficulty,
  aiPlayerType: p.aiPlayerType, autofire: p.autofire ?? null, spawn: p.spawn ? encoded([p.spawn.x, p.spawn.y]) : null,
  adjust: p.adjust && (({ build, ...rest }) => numbers({ ...rest, buildSpace: build.space }))(p.adjust), stats: numbers(p.stats), techLevel: encode(p.techLevel),
  numbers: encoded([p.credits, p.pop, p.popCap, p.popCapFixed, p.popExtra ?? NaN, p.bounty, p.campaignTech ?? NaN,
    p.creditCap]), manual: encoded([p.manualStart, p.manualSpan]), left: !!p.left
});
// A holder of bonuses, with the live units it gave to, each once, in the order of their numbers.
const holder = h => ({
  type: h.type.name, owner: h.owner.id, host: id(h.host), hosts: h.hosts ? [...h.hosts].map(u => u.id) : null,
  alias: h.alias, carried: h.carried,
  given: h.hit ? [...new Set([...h.hit].filter(u => !u.dead).map(u => u.id))].sort((a, b) => a - b) : null
});
const team = t => ({
  id: t.id, factionName: t.factionName, players: t.players.map(p => p.id), station: t.station ? t.station.id : null,
  firstStation: t.firstStation ? t.firstStation.id : null, spawnPoints: t.spawnPoints.map(s => encoded([s.x, s.y, s.heading ?? NaN])),
  upgrades: [...t.upgrades], incomeMods: t.incomeMods.map(incomeMod), defeated: t.defeated, bit: t.bit,
  mapSide: t.mapSide
});
// The setup as the port reads it: its numbers as JSON keeps them, its absent values absent.
const present = object => Object.entries(object).filter(([, value]) => value !== undefined);
const kept = value =>
  typeof value === 'number' ? encode(value)
    : Array.isArray(value) ? value.map(kept)
      : value && typeof value === 'object' ? Object.fromEntries(present(value).map(([key, v]) => [key, kept(v)]))
        : value;

const cases = writer(given);
const tally = { flown: 0, decidedWhole: 0, tailing: 0, looping: 0, fightersSet: 0, fighterShots: 0,
  fighterHardpointShots: 0, fighterVolleys: 0,
  units: 0, hardpoints: 0, weapons: 0, garrisons: 0, heals: 0, stations: 0, refused: 0, endless: 0,
  endedBy: { idleCells: 0, spawnLoops: 0, wideSweeps: 0, crowds: 0 }, mostSpawnedInATurn: 0, widestSweep: 0,
  mostUnits: 0, spawnedAfter: 0,
  events: 0, respawns: 0, dead: 0, hurt: 0, bounties: 0, holders: 0, groups: 0, given: 0, modded: 0, played: 0,
  turns: 0, healed: 0, captured: 0, neutralised: 0, earning: 0, teamIncomeMods: 0, flying: 0, uses: 0, used: 0,
  statuses: 0, held: 0, inPlay: 0, reveals: 0, interdictors: 0, interdicts: 0, jammed: 0,
  listing: 0, targeting: 0, seenByEnemies: 0, remembered: 0, spotted: 0, looks: 0, nearest: 0, sought: 0, ordered: 0,
  queued: 0, guarding: 0, hunting: 0, moved: 0, going: 0, routed: 0, facing: 0, shots: 0, homing: 0, rockets: 0,
  aimedAtHardpoints: 0, aiming: 0, pulsing: 0, launched: 0, struck: 0, ended: 0, blasts: 0, atPoints: 0, stunned: 0,
  timers: 0, squads: 0, deadSquads: 0, fighters: 0, carried: 0, launchedFromBays: 0, replenishing: 0, replenished: 0,
  stacked: 0, jumps: 0, arrivalFires: 0, groupOrders: 0, wings: 0, wingsLeft: 0, escorting: 0, following: 0,
  escortPlaces: 0, guardingAfter: 0, forces: 0, forcesLeft: 0, replans: 0, attackSlots: 0, aimedOrders: 0,
  deploys: 0, deployed: 0, kept: 0, specials: 0, sourced: 0, specialFired: 0, specialOnline: 0, specialPulsing: 0,
  specialRefused: {}, tsw: { battles: 0, superweapons: 0, targets: 0, closing: 0, inRange: 0, firing: 0, fired: 0,
    destroyed: 0, planets: 0, voices: 0, left: 0, done: 0, cutShort: 0, fallen: 0 } };
const id = entity => (entity ? entity.id : null);
for (let made = 0; made < Number(given.count); made++) {
  const played = random.chance(0.6);
  // Now and then no projectiles at all, more often one or two, so that fighters have weapons to fire.
  const projectiles = Array.from({ length: random.pick([0, 1, 1, 2, 2]) }, (_, index) => `Shot${index}`);
  const hardpoints = hardpointFile(projectiles);
  const units = unitFile(projectiles, hardpoints.names, played);
  const texts = {
    'Data/XML/GameObjectFiles.xml':
      '<Files><File>Units.xml</File><File>Specials.xml</File><File>Tsw.xml</File><File>Fields.xml</File></Files>',
    'Data/XML/HardPointDataFiles.xml': '<Files><File>HardPoints.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionFile(),
    'Data/XML/Units.xml': units.text,
    'Data/XML/Specials.xml': specialFile(projectiles),
    'Data/XML/Tsw.xml': tswFile(),
    'Data/XML/Fields.xml': `<Units>${fieldFile()}</Units>`,
    'Data/XML/HardPoints.xml': hardpoints.text,
    'Data/XML/TargetingPrioritySetFiles.xml': '<Files><File>Priorities.xml</File></Files>',
    'Data/XML/Priorities.xml': priorityFile(units.ships)
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions, db.armorMod, db.sfx, db.music])
    table.clear();
  await loadGameData();
  await loadPrioritySets();
  const setup = setupOf(units.ships, units.upgrades, projectiles, played, units.flown);
  const grounded = name => {
    const t = db.type(name);
    return !!t && !sim.isSquadronType(t) && !t.behaviors().has('FIGHTER_LOCOMOTOR') && !t.bool('Create_Team');
  };
  setup.campaignBattle = campaignBattleOf(setup, Number(given.campaigns ?? 0.3), units.ships, units.upgrades,
    units.flown, SPECIAL_WEAPONS, grounded);
  campaignSteps(setup);
  let answer;
  try {
    const { w, made: after, deploys, events, uses, held, looks, scans, fires, calls, asked, moved, opened } =
      await setUp(setup);
    const first = (w.firstShot ?? 1) - 1;
    for (const fired of fires) for (const shot of fired.flying) shot[0] -= first;
    const respawns = w.respawns.map(r => ({ type: r.type.name, owner: r.owner.id, old: r.old.id, mapIndex: r.mapIndex,
      numbers: encoded([r.at, r.x, r.y, r.z, r.heading]) }));
    answer = { refused: false, made: after, units: w.units.map(unit), players: w.players.map(player),
      neutral: player(w.neutral), teams: w.teams.map(team), incomeModUnits: (w.incomeModUnits || []).map(u => u.id),
      events, respawns, mapGone: [...w.mapGone], winner: id(w.winner), time: encode(w.time),
      baseAlerts: [...(w.lastBaseAlert || [])].map(([t, time]) => [t.id, encode(time)]),
      holders: w.bonusHolders.map(holder), squads: w.squads.map(squadOf(order)), deploys, uses, held, looks, scans,
      fires, shots: w.projectiles.map(shotOf(w, first)),
      sight: { timer: encode(w.fogTimer), lifted: w.fogLifted, calm: [...(w.calmTeams || [])].map(id) },
      // A grid the dead dropped left stale, which the reference keeps unread, is none, as the port lets it go.
      grid: w.unitGrid && w.unitGridN <= w.units.length
        ? encoded([w.unitGridN, w.unitGridHitReach, w.unitGridCells.minX, w.unitGridCells.maxX,
        w.unitGridCells.minY, w.unitGridCells.maxY]) : null,
      reveals: w.reveals.map(r => ({ team: r.team.id, numbers: encoded([r.x, r.y, r.r, r.until]) })),
      interdictors: w.interdictors.map(i => ({ team: i.team.id, numbers: encoded([i.x, i.y]) })),
      arrivals: arrivalsOf(w, calls), builds: buildsOf(w, asked), step: stepOf(w), moved, wings: w.wings.map(wingOf),
      specials: w.specialWeapons.map(specialOf),
      specialSource: w.specialWeaponSource ? encoded([w.specialWeaponSource.x, w.specialWeaponSource.y,
        w.specialWeaponSource.z]) : null,
      commands: w.commandAnswers || [], beacons: beaconsOf(w),
      tsw: tswOf(w), fields: fieldsOf(w), wingSeq: w.wingSeq || 0, forces: w.forces.map(f => forceOf(hpOf, f)), forceSeq: w.forceSeq || 0, draws: simRandomDraws(),
      state: simRandomState() };
    answer.campaign = campaignOf(w, setup, opened, campaign);
    tallyCampaign(tally, w, opened, answer.campaign);
    tallySquads(tally, w, deploys);
    tallyArrivals(tally, w, calls);
    tallyBuilds(tally, w, asked);
    tallySteps(tally, w, events, uses);
    tallyGroups(tally, w, moved);
    tallySpecials(tally, w, events);
    tallyTsw(tally, w);
    tallyFields(tally, w, setup, uses);
    tallySwarms(tally, w);
    tallyCommands(tally, w, events);
    tally.events += events.length;
    tally.respawns += respawns.length;
    tally.dead += w.units.filter(u => u.dead).length;
    tally.hurt += w.units.filter(u => u.hurtBy && u.hurtBy.size).length;
    tally.bounties += w.players.filter(p => p.bounty).length;
    tally.holders += w.bonusHolders.length;
    tally.groups += w.bonusHolders.filter(h => h.hosts && h.hosts.size > 1).length;
    tally.given += w.bonusHolders.reduce((sum, h) => sum + (h.hit ? new Set(h.hit).size : 0), 0);
    tally.modded += w.units.filter(u => u.cmods && u.cmods.size).length;
    tally.played += played ? 1 : 0;
    tally.uses += uses.length;
    tally.used += uses.filter(answer => answer === null).length;
    tally.statuses += w.units.reduce((sum, u) => sum + u.statuses.length, 0);
    tally.held += held.reduce((sum, h) => sum + h.statuses.length, 0);
    tally.inPlay += w.units.reduce((sum, u) => sum + u.abilities.filter(a => a.active).length, 0);
    tally.reveals += w.reveals.length;
    tally.interdictors += w.interdictors.length;
    tally.interdicts += events.filter(e => e.name === 'interdict').length;
    tally.jammed += w.units.filter(u => u.jammedAt >= 0).length;
    for (const record of scans)
      for (const [, , target, enemies] of record.units) {
        tally.listing += enemies.length ? 1 : 0;
        tally.targeting += target === null ? 0 : 1;
      }
    tally.seenByEnemies += w.units.filter(u => u.seenBy & ~u.player.bit).length;
    tally.remembered += w.units.reduce((sum, u) => sum + (u.lastSeen ? u.lastSeen.length : 0), 0);
    tally.spotted += w.units.reduce((sum, u) => sum + (u.spotted ? u.spotted.length : 0), 0);
    tally.looks += looks.length;
    tally.nearest += looks.filter(found => found.nearest !== null).length;
    tally.sought += looks.filter(found => found.seek !== null).length;
    for (const u of w.units) {
      tally.ordered += u.order.kind === 'idle' ? 0 : 1;
      tally.queued += u.queue && u.queue.length ? 1 : 0;
      tally.guarding += u.order.kind === 'guard' ? 1 : 0;
      tally.hunting += u.order.hunt ? 1 : 0;
      tally.going += u.going ? 1 : 0;
      tally.routed += u.route && u.route.pts && u.route.pts.length ? 1 : 0;
      tally.facing += u.tip === undefined ? 0 : 1;
    }
    for (const record of scans) tally.moved += record.units.filter(row => row[5][3] !== 0).length;
    tally.turns += setup.afterwards.filter(step => step.turn !== undefined).length;
    tally.shots += w.projectiles.length;
    for (const [key, count] of Object.entries(w.counts)) tally[key] += count;
    tally.homing += w.projectiles.filter(p => p.homing).length;
    tally.rockets += w.projectiles.filter(p => p.path).length;
    tally.aimedAtHardpoints += w.projectiles.filter(p => p.targetHp).length;
    for (const u of w.units) {
      tally.aiming += u.hardpoints.filter(h => h.target).length;
      tally.pulsing += u.hardpoints.filter(h => h.pulsesLeft > 0).length;
      tally.pulsing += u.weapon && u.weapon.pulsesLeft > 0 ? 1 : 0;
    }
    for (const name of ['healed', 'captured', 'neutralised']) tally[name] += events.filter(e => e.name === name).length;
    tally.earning += w.units.filter(u => u.income && u.income.rate).length;
    tally.teamIncomeMods += w.teams.reduce((sum, t) => sum + t.incomeMods.length, 0);
    tally.flying += w.units.filter(u => u.flyTimer !== undefined).length;
    tally.units += w.units.length;
    tally.spawnedAfter += after.filter(id => id !== null).length;
    for (const u of w.units) {
      tally.hardpoints += u.hardpoints.length;
      tally.weapons += u.weapons ? u.weapons.length : 0;
      tally.garrisons += u.garrison.length;
      tally.heals += u.heals ? u.heals.length : 0;
    }
    tally.stations += w.teams.filter(t => t.station).length;
  } catch (error) {
    if (error === ENDLESS) {
      tally.endless++;
      tally.endedBy[endedBy]++;
      continue;
    }
    if (error === RAISE_FAILS) {
      tally.raisedToSquadrons = (tally.raisedToSquadrons || 0) + 1;
      continue;
    }
    if (error === PAD_FAILS) {
      tally.raisedNothing = (tally.raisedNothing || 0) + 1;
      continue;
    }
    if (error instanceof CampaignLeftOut) {
      const left = (tally.campaignLeftOut ||= {});
      left[error.reason] = (left[error.reason] || 0) + 1;
      continue;
    }
    if (error === KEPT_DEAD) {
      tally.keptDead = (tally.keptDead || 0) + 1;
      continue;
    }
    if (error === KEPT_TARGET) {
      tally.keptTarget = (tally.keptTarget || 0) + 1;
      continue;
    }
    // Where a faction is unknown: the port refuses the setup.
    answer = { refused: true };
    tally.refused++;
  }
  cases.push({ texts, setup: kept(setup), answer });
}

cases.end(tally);
