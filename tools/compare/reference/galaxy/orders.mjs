// Players' orders as the room runs them, through `galactic.js`'s own `execute` and the methods it calls, and
// `galacticnet.js`'s own `runCommand`, on the stand-in game of `turn.mjs`, in the random galaxies of `world.mjs` with
// queues, stamped with ids: each kind of order from seats of each faction and none, naming fleets and units by id, by
// place, as none, and gone; sides dragged in the overview; a battle under way, the campaign over, the story's
// controls locked, and votes on battles waiting in games of several humans; heroes' panels offered (`offerPanel`) and
// picked from, by corruption, slicing, hacking, sabotage and the black market; the story's orders; dialogs held and
// read; and seats leaving, the computer taking over (`takeOver`).
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';
import { world } from './world.mjs';
import { turnGame } from './turn.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
Object.assign(globalThis, { innerWidth: 1024, innerHeight: 768 });
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const { orders, recordRef } = await import(url('game/galacticnet.js'));
const { offerPanel } = await import(url('game/panelside.js'));
const { locateRecord } = await import(url('game/galacticsell.js'));
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live, name, dump } = world(random, db, simRandomState);
const { make, stampIds, onOrbit, onLanded } = await turnGame(given);
const flush = () => new Promise(done => setImmediate(done));

const calls = [];
const request = r => (r ? [r.p, r.attacker ?? null, r.defender ?? null, r.mode] : null);
const item = q => [name(q.type), q.owner ?? null, encode(q.cost)];
const state = (game, pb) => {
  const g = game.galaxy;
  return {
    galaxy: dump(g, game.battles), waiting: request(pb.request), battle: request(game.battle),
    fleets: g.fleets.map(f => [f.nid ?? null, f.slot ?? null, f.raid ?? null, f.landOn ?? null, f.destinationSlot ?? null,
      f.units.map(u => [u.nid ?? null, !!u.pathfinder, u.pendingAbility ?? null, u.markerId ?? null])]),
    planets: g.planets.map(p => [p.garrison.map(u => u.markerId ?? null), p.production.space.map(item), p.production.ground.map(item)]),
    caps: [encode(g.landPopCap ?? null), encode(g.spacePopCap ?? null)],
    players: g.players.map(p => [(p.unlockedTypes || []).slice(), (p.blackMarket || []).slice(), encode(p.tech ?? 0), p.ai ?? null]),
    worlds: g.planets.map(p => [p.currentCorruption ?? null, p.corruptionPending ?? null, encode(p.sabotageCount ?? 0), !!p.destroyed,
      (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, encode(e.dueFrame)])]),
    offers: [...(game.panelOffers || new Map())].map(([r, o]) => [r.nid ?? null, o.kind, o.planet.index, o.owner ?? null]),
    holds: [...(game.holds || new Map())].map(([id, seats]) => [id, [...seats]]),
    humans: g.humans ? [...g.humans] : null,
    left: game.setup.players.map(p => !!p.left)
  };
};
const answer = r => (r.why ? ['why', r.why] : r.ok && r.type ? ['type', name(r.type)] : r.ok ? 'done' : null);

const someOf = (list, chance = 0.6) => list.filter(() => random.chance(chance));
const allUnits = g => [
  ...g.fleets.flatMap((f, fi) => f.units.map((u, ui) => [u, ['f', fi, ui]])),
  ...g.planets.flatMap(p => [['g', p.garrison], ['s', p.groundStructures], ['o', p.orbitalStructures]].flatMap(([w, l]) => l.map((u, i) => [u, [w, p.index, i]])))
];
const recRef = (g, entry) => {
  if (!entry) return random.pick([['n', 9999], ['f', 9, 0], ['g', 0, 9], ['n', -3]]);
  const [u, place] = entry;
  return random.chance(0.5) && Number.isInteger(u.nid) ? ['n', u.nid] : place;
};
const someRec = g => {
  const units = allUnits(g);
  return recRef(g, units.length && random.chance(0.9) ? random.pick(units) : null);
};
const fleetRef = (g, fi) => {
  const pick = random.next();
  if (fi === undefined || pick < 0.05) return random.pick([-1, 9, ['n', 9999], null]);
  return pick < 0.5 && Number.isInteger(g.fleets[fi]?.nid) ? ['n', g.fleets[fi].nid] : fi;
};
const recsOf = (g, units) => {
  if (random.chance(0.3)) return null;
  const all = allUnits(g);
  const chosen = units.map(u => all.find(([v]) => v === u)).filter(() => random.chance(0.7));
  if (random.chance(0.15)) chosen.push(random.chance(0.5) && all.length ? random.pick(all) : null);
  return chosen.map(entry => recRef(g, entry));
};
const slotOf = () => (random.chance(0.75) ? random.whole(0, 3) : undefined);
const planetOf = () => (random.chance(0.92) ? random.whole(0, PLANETS - 1) : random.pick([5, -1]));
const fleetAt = g => (g.fleets.length ? random.whole(0, g.fleets.length - 1) : undefined);

function side(g) {
  const fi = fleetAt(g), f = g.fleets[fi];
  const kind = random.chance(0.5) ? 'fleet' : 'ground';
  const planet = f && f.planet >= 0 && random.chance(0.8) ? f.planet : planetOf();
  const units = kind === 'ground' ? g.planets[planet]?.garrison ?? [] : f?.units ?? [];
  return { kind, planet, fleet: kind === 'fleet' || random.chance(0.3) ? fleetRef(g, fi) : null, recs: recsOf(g, units), slot: slotOf(), pf: random.chance(0.3) };
}

// A panel offered a hero with an id (the room names units by them): mostly at its planet, for its holder.
function offer(game) {
  const g = game.galaxy, units = allUnits(g).filter(([u]) => Number.isInteger(u.nid));
  if (!units.length) return null;
  const [record] = random.pick(units), at = locateRecord(g, record);
  const planet = g.planets[at && at.planet >= 0 && random.chance(0.85) ? at.planet : random.whole(0, PLANETS - 1)];
  const owner = random.chance(0.85) ? at?.owner ?? null : random.pick([...FACTIONS, 'empire']);
  const kind = random.pick(['corruption', 'slice', 'hack', 'sabotage', 'market']);
  let rows = [], extra = {};
  if (kind === 'slice') {
    rows = someOf(['Cruiser', 'Troopers', 'Ghost'], 0.7).map(t => ({ type: db.type(t), cost: random.pick([0, 100, 5000]), chance: random.pick([0, 0.5, 1]) }));
    extra = { rows, respawn: random.pick([0, 10]), only: rows.length === 1 };
  } else if (kind === 'sabotage') {
    rows = [...planet.groundStructures, ...planet.orbitalStructures].filter(u => Number.isInteger(u.nid) && random.chance(0.8))
      .map(structure => ({ structure, price: random.pick([0, 100, 5000, -1]) }));
    extra = { rows };
  } else if (kind === 'market') {
    rows = someOf(['Item_A', 'Item_B'], 0.8).map(name => ({ item: { name }, price: random.pick([0, 100, 5000]) }));
    extra = { rows, respawn: random.pick([0, 10]) };
  }
  offerPanel(game, kind, { record, owner }, planet, extra);
  const described = rows.map(r => kind === 'slice' ? [r.type.name, r.cost, r.chance] : kind === 'sabotage' ? [r.structure.nid, r.price] : [r.item.name, r.price]);
  return { rec: recordRef(g, record), kind, planet: planet.index, owner, rows: described, respawn: extra.respawn ?? 0, only: !!extra.only };
}

function panel(game) {
  const g = game.galaxy, offers = [...(game.panelOffers || new Map())];
  const [record, o] = offers.length && random.chance(0.85) ? random.pick(offers) : [null, null];
  hint = o?.owner;
  const kind = o && random.chance(0.85) ? o.kind : random.pick(['corruption', 'slice', 'hack', 'sabotage', 'market', 'other']);
  const cmd = { c: 'panel', rec: record && random.chance(0.9) ? recordRef(g, record) : someRec(g), p: o && random.chance(0.85) ? o.planet.index : planetOf(), kind };
  const row = kind === o?.kind && o.rows?.length && random.chance(0.85) ? random.pick(o.rows) : null;
  const cased = name => (random.chance(0.2) ? name.toUpperCase() : name);
  if (kind === 'corruption') cmd.slot = random.pick([1, 1, 2, 3, null]);
  if (kind === 'slice') cmd.type = row ? cased(row.type.name) : random.pick(['Nope', undefined]);
  if (kind === 'sabotage') cmd.s = row ? recordRef(g, row.structure) : someRec(g);
  if (kind === 'market') cmd.item = row ? cased(row.item.name) : 'Nope';
  return cmd;
}

function story(game, kind = random.pick(['select', 'zoom', 'ui', 'dialog', 'choice'])) {
  const p = random.pick([undefined, null, 0, 1, 2, 2, 3, -1, 2 ** 32 + 1]);
  if (kind === 'select') return { c: 'select', p };
  if (kind === 'zoom') return { c: 'zoom', p, out: random.chance(0.5) };
  if (kind === 'ui') return { c: 'ui', name: random.pick(['Button_A', '', undefined]), native: random.chance(0.3) };
  const held = [...(game.holds || new Map())];
  if (kind === 'dialog' && held.length && random.chance(0.7)) {
    const [id, waiting] = random.pick(held);
    hint = waiting.size ? game.setup.players[random.pick([...waiting])].faction : hint;
    return { c: 'dialog', id };
  }
  if (kind === 'dialog') return { c: 'dialog', id: random.pick([0, 1, 2, 'x']) };
  return { c: 'choice', id: random.whole(0, 3), index: random.pick([-1, 0, 1]), gui: random.pick(['Gui_A', undefined, 5]) };
}

let hint = null;
function command(game, pb) {
  const g = game.galaxy, fi = fleetAt(g), f = g.fleets[fi];
  let p = f && f.planet >= 0 && random.chance(0.7) ? f.planet : planetOf();
  hint = random.chance(0.5) ? f?.owner : g.planets[p]?.owner;
  if (game.panelOffers?.size && random.chance(0.4)) return panel(game);
  if (game.holds?.size && random.chance(0.4)) return story(game, 'dialog');
  if (pb.request?.voters && random.chance(0.5)) return { c: 'battle', id: pb.request.id, choice: random.pick(['fight', 'resolve', 'resolve', 'run']) };
  if (f?.units.length && f.planet >= 0 && random.chance(0.1)) {
    const mates = g.fleets.map((o, i) => i).filter(i => i !== fi && g.fleets[i].planet === f.planet && !g.fleets[i].leg && g.fleets[i].owner === f.owner);
    hint = f.owner;
    const lead = { kind: 'fleet', planet: f.planet, fleet: fi, recs: [['f', fi, random.whole(0, f.units.length - 1)]], slot: random.whole(0, 2), pf: false };
    return { c: 'drop', s: lead, t: { kind: 'fleet', planet: f.planet, fleet: mates.length ? random.pick(mates) : null, recs: null, slot: random.whole(0, 2), pf: true } };
  }
  const kind = random.pick(['move', 'move', 'transfer', 'transfer', 'embark', 'embark', 'land', 'drop', 'drop', 'drop', 'build', 'cancel',
    'slot', 'marker', 'layoutEmbark', 'layoutLand', 'sell', 'battle', 'left', 'popcaps', 'panel', 'panel', 'panel', 'story', 'story']);
  switch (kind) {
    case 'move': {
      const to = planetOf();
      const made = f && random.chance(0.5) && g.planets[to] ? orders.move(g, f, to, slotOf() ?? null, { raid: random.chance(0.3), ability: random.pick(f.units) }) : null;
      if (made) return made;
      const path = random.pick([undefined, [to], [1, to], [7]]);
      return { c: 'move', f: fleetRef(g, fi), to, slot: slotOf(), raid: random.chance(0.3), ability: random.chance(0.5) ? someRec(g) : null, path };
    }
    case 'transfer':
      return { c: 'transfer', f: fleetRef(g, fi), slot: slotOf(), recs: recsOf(g, f?.units ?? []), tf: random.chance(0.3) ? fleetRef(g, fleetAt(g)) : -1 };
    case 'embark': {
      const fresh = random.chance(0.4), to = planetOf();
      return { c: 'embark', p, recs: recsOf(g, g.planets[p]?.garrison ?? []), tf: random.chance(0.4) ? fleetRef(g, fleetAt(g)) : -1, slot: slotOf(), fresh,
        to, path: random.chance(0.7) ? [to] : undefined, landOn: random.chance(0.5) };
    }
    case 'land':
      return { c: 'land', f: fleetRef(g, fi), p, recs: recsOf(g, f?.units ?? []), raid: random.chance(0.3) };
    case 'drop': {
      const s = side(g), t = side(g);
      const here = g.fleets.map((o, i) => i).filter(i => g.fleets[i].planet === s.planet);
      if (random.chance(0.7)) t.planet = s.planet;
      if (here.length && random.chance(0.6)) t.fleet = fleetRef(g, random.pick(here));
      if (random.chance(0.3)) t.fleet = null;
      const lone = s.kind === 'fleet' && typeof s.fleet === 'number' ? g.fleets[s.fleet] : null;
      if (lone?.units.length && random.chance(0.5)) s.recs = [['f', s.fleet, random.whole(0, lone.units.length - 1)]];
      if (random.chance(0.3)) t.kind = 'fleet';
      const from = typeof s.fleet === 'number' ? g.fleets[s.fleet] : g.fleets.find(o => s.fleet && o.nid === s.fleet[1]);
      hint = s.kind === 'fleet' ? from?.owner : g.planets[s.planet]?.owner;
      return { c: 'drop', s: random.chance(0.97) ? s : null, t };
    }
    case 'build':
      return { c: 'build', p, type: random.pick(['Troopers', 'tanks', 'Cruiser', 'Station_1', 'Nope']) };
    case 'cancel': {
      const q = random.pick(['space', 'ground', 'space', 'ground', 'other']), list = g.planets[p]?.production[q] ?? [];
      const i = list.length && random.chance(0.8) ? random.whole(0, list.length - 1) : random.whole(0, 2);
      hint = list[i]?.owner ?? hint;
      const named = list[i]?.type.name;
      return { c: 'cancel', p, q, i, type: named && random.chance(0.85) ? (random.chance(0.7) ? named : named.toUpperCase()) : random.pick(['Troopers', 'TROOPERS']) };
    }
    case 'slot':
      return { c: 'slot', rec: someRec(g), p };
    case 'marker': {
      const here = (g.planets[p]?.garrison ?? []).map((u, i) => ['g', p, i]);
      hint = g.planets[p]?.owner;
      return { c: 'marker', rec: here.length && random.chance(0.7) ? random.pick(here) : someRec(g), p, id: random.whole(0, 9) };
    }
    case 'layoutEmbark': {
      const garrison = g.planets[p]?.garrison ?? [];
      return { c: 'layoutEmbark', p, rec: garrison.length && random.chance(0.8) ? ['g', p, random.whole(0, garrison.length - 1)] : someRec(g) };
    }
    case 'layoutLand': {
      if (random.chance(0.5) && f?.planet >= 0) {
        p = f.planet;
        hint = f.owner;
      }
      const other = fleetAt(g), carrier = g.fleets[other]?.units.findIndex(u => u.carries) ?? -1;
      const home = g.fleets.map((o, i) => i).filter(i => !g.fleets[i].leg && g.planets[g.fleets[i].planet]?.owner === g.fleets[i].owner);
      if (random.chance(0.3) && carrier >= 0 && home.length) {
        const at = random.pick(home);
        hint = g.fleets[at].owner;
        return { c: 'layoutLand', p: g.fleets[at].planet, f: fleetRef(g, at), unit: ['f', other, carrier], id: 1, marker: 'Defending_Forces_Position' };
      }
      const ids = (g.planets[p]?.garrison ?? []).map(u => u.markerId).filter(Number.isInteger);
      return { c: 'layoutLand', p, f: fleetRef(g, fi), unit: f?.units.length && random.chance(0.8) ? ['f', fi, random.whole(0, f.units.length - 1)] : someRec(g),
        id: ids.length && random.chance(0.5) ? random.pick(ids) : random.whole(0, 9), marker: random.pick(['Defending_Forces_Position', 'defending forces position', 'Other']) };
    }
    case 'sell':
      return { c: 'sell', rec: someRec(g) };
    case 'battle':
      return { c: 'battle', id: pb.request?.id ?? random.whole(0, 3), choice: random.pick(['fight', 'resolve', 'run']) };
    case 'left':
      return { c: 'left' };
    case 'panel':
      return panel(game);
    case 'story':
      return story(game);
    default:
      return { c: 'popcaps', land: random.pick([undefined, null, 40, 7.5, 2000]), space: random.pick([undefined, null, 500, 61, -5]) };
  }
}

async function step(game, pb, seats) {
  calls.length = 0;
  const pick = random.next();
  const done = async (op, extra) => {
    await flush();
    return { op, ...extra, calls: calls.filter(c => c[0] !== 'changed'), after: state(game, pb) };
  };
  if (pick < 0.04) {
    game.battle = game.battle ? null : { p: random.whole(0, PLANETS - 1), attacker: random.pick(FACTIONS), defender: random.pick(FACTIONS), mode: 'space' };
    return done('battle', { battle: request(game.battle) });
  }
  if (pick < 0.06) {
    game.over = !game.over;
    return done('over', { on: game.over });
  }
  if (pick < 0.08) {
    game.controlsLocked = !game.controlsLocked;
    return done('locked', { on: game.controlsLocked });
  }
  if (pick < 0.24) {
    const made = offer(game);
    return done('offer', { offer: made });
  }
  if (pick < 0.3) {
    const hold = { id: random.pick([0, 1, 2, 3]), owner: random.pick([...FACTIONS, 'empire', null]) };
    game.holdForDialog({ id: hold.id }, hold.owner);
    return done('hold', { hold });
  }
  const cmd = JSON.parse(JSON.stringify(command(game, pb)));
  const owned = seats.indexOf(hint);
  const pid = owned >= 0 && random.chance(0.8) ? owned : random.whole(0, seats.length - 1);
  if (cmd.c === 'left') {
    const player = game.setup.players[pid];
    if (player.left) return done('order', { pid, cmd, answer: null });
    // the battle rooms, heard only as a seat leaves: the stand-in game fights its battles without them
    game.mpBattles = { left: (faction, at, taken) => calls.push(['left', faction, at, taken]) };
    calls.push(['takeover', game.takeOver(player, pid)]);
    delete game.mpBattles;
  }
  const r = game.execute(pid, cmd);
  return done('order', { pid, cmd, answer: answer(r) });
}

const off = [onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
  onLanded((_, pl, u) => calls.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
const cases = [];
const tally = { orders: 0, answered: 0, changed: 0, offers: 0, picked: 0, story: 0, takeovers: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const units = unitsFile().replace('</Units>', '<SpaceUnit Name="Main"/></Units>')
    .replace('<Planet Name="Moon">', '<Planet Name="Moon"><Behavior>PLANET</Behavior>').replace('<Planet Name="NalHutta"/>', '<Planet Name="NalHutta"><Behavior>PLANET</Behavior></Planet>')
    .replace('<Planet Name="Moon">', '<Planet Name="Moon"><Land_Tactical_Map>m.ted</Land_Tactical_Map>')
    .replace('<Planet Name="Moon">', `<Planet Name="Moon"><Corruption_1_Type>Intimidation</Corruption_1_Type>${random.pick(['', '<Corruption_1_Credit_Cost>100</Corruption_1_Credit_Cost>', '<Corruption_1_Credit_Cost>5000</Corruption_1_Credit_Cost>'])}` +
      `<Corruption_2_Type>Piracy</Corruption_2_Type><Corruption_2_Required_Unit_Type>Troopers</Corruption_2_Required_Unit_Type><Corruption_2_Required_Unit_Count>1</Corruption_2_Required_Unit_Count>`)
    .replace('<SpaceUnit Name="Death_Star">', random.chance(0.7) ? '<SpaceUnit Name="Death_Star"><SpaceBehavior>Tactical_Super_Weapon</SpaceBehavior>' : '<SpaceUnit Name="Death_Star">')
    .replace(/<SpaceUnit Name="\w+">/g, open => (random.chance(0.9) ? open + '<Hyperspace>yes</Hyperspace>' : open));
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile().replace('</GameConstants>',
      (random.chance(0.8) ? '<Hack_Super_Weapon_Required_Type>Death_Star</Hack_Super_Weapon_Required_Type>' : '') + random.pick(['', '<Hack_Super_Weapon_Cost>500</Hack_Super_Weapon_Cost>']) + '</GameConstants>'),
    'Data/XML/Factions.xml': factionsFile().replace(/<Faction Name="(\w+)">/g, open => (random.chance(0.5) ? open + '<Basic_AI>Computer</Basic_AI>' : open)), 'Data/XML/Units.xml': units, 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  held.queues = held.planets.map(() => ['space', 'ground'].map(() => Array.from({ length: random.whole(0, 2) }, () =>
    [random.pick(['Troopers', 'Cruiser']), random.pick([...FACTIONS, 'empire']), random.pick([100, 250]), random.chance(0.3), random.pick([0, 40])])));
  const g = live(held);
  held.pathfinders = g.fleets.map(f => f.units.map(() => random.chance(0.2)));
  g.fleets.forEach((f, fi) => f.units.forEach((u, ui) => held.pathfinders[fi][ui] && (u.pathfinder = true)));
  g.planets.forEach((pl, i) => {
    const [space, ground] = held.queues[i].map(list => list.map(([type, owner, cost, payg, paid]) => ({ type: db.type(type), owner, cost, total: 10, left: 5, payg, paid })));
    pl.production = { space, ground };
  });
  held.humans = FACTIONS.filter(() => random.chance(0.4));
  g.humans = held.humans.map(f => f.toUpperCase());
  g.active = held.active = random.pick(FACTIONS);
  g.campaign = db.type('Main');
  g.landPopCap = g.spacePopCap = 0;
  g.players.forEach(p => (p.maxTech = 5));
  stampIds(g);
  seedSim(held.seed);
  const contrast = await auto.nativeAutoContrast(held.contrast.map(([n, l]) => [n, { types: new Map(), kinds: new Map(l.kinds) }]));
  const story = held.story ? {
    ...(held.bountyOn === null ? {} : { bountyOn: held.bountyOn }), deaths: fn => fn(), scoringCall: n => calls.push(['scoring', n]), battleContext: () => null,
    objectCache: null, reasonCache: new Map(), invasionBounced: () => false, objectWrappers: { get: rec => void calls.push(['sold', name(rec.type)]) },
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    captureBaseCleanup: (pl, a) => calls.push(['cleanup', pl.index, a ?? null]), planetCaptured: (pl, old) => calls.push(['captured', pl.index, old ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]),
    signal: (name, value) => calls.push(['signal', name, value]), generic: name => calls.push(name === 'start_hyperspace' ? ['hyperspace', side] : ['generic', name]), despawn() {}, eventTypes: new Map(),
    neutralizeAnswer: (faction, id, index, gui) => calls.push(['choice', faction, id, index, gui]) } : null;
  const seats = [...FACTIONS.filter(() => random.chance(0.8)), ...(random.chance(0.2) ? [''] : [])];
  if (!seats.length) seats.push(random.pick(FACTIONS));
  const players = seats.map(faction => ({ faction, human: held.humans.includes(faction), left: false }));
  const host = random.pick([0, 1, -1]);
  const setup = { net: held.net ? { lock: { hostPlayer: host } } : null, players, singlePlayerCampaign: false, options: {} };
  const { game, pb } = make({ g, story, contrast, calls, setup, autoResolveOption: random.chance(0.3) });
  let side = null;
  game.asStorySide = (pid, fn) => {
    side = pid;
    try {
      return fn();
    } finally {
      side = null;
    }
  };
  game.activateHeroSlot = (rec, pl, owner) => (story && calls.push(['activate', name(rec.type), pl.index, owner]), false);
  game.fadeEl = { style: {} };
  game.storyPartner = () => true;
  game.storyLocal = owner => owner;
  game.message = () => {};
  game.scriptClick = (pid, label, native) => calls.push(['ui', pid, label, native]);
  game.ai.reconcile = () => (calls.push(['reconcile']), Promise.resolve());
  const start = { autoResolveOption: game.autoResolveOption, seats, host };
  const steps = [];
  for (let n = random.whole(1, 12); n > 0; n--) steps.push(await step(game, pb, seats));
  tally.orders += steps.filter(s => s.op === 'order').length;
  tally.answered += steps.filter(s => s.answer).length;
  tally.changed += steps.filter(s => s.calls.length).length;
  tally.offers += steps.filter(s => s.offer).length;
  tally.picked += steps.filter(s => s.cmd?.c === 'panel' && s.answer === 'done').length;
  tally.story += steps.filter(s => s.calls.some(c => ['signal', 'generic', 'ui', 'choice'].includes(c[0]))).length;
  tally.takeovers += steps.filter(s => s.calls.some(c => c[0] === 'takeover')).length;
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, start, steps });
}
off.forEach(f => f());
write(given, cases, tally);
