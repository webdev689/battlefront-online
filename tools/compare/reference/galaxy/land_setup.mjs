// A land battle's record (`galactic.js`'s own `landBattleSetup`, read from its source, its `campaign`'s owners in orbit,
// bombing run, sides, upgrades, the attacker's companies sent and leading, and the defender's garrison, structures,
// structures left on the map and technology), in the random galaxies of `world.mjs` with units named, leading and at
// markers, fleets empty and in a jump at their planet, bombers in fleets and in what they spawn, players' technology
// of every kind and factions spelled every way; battles at each planet between factions named every way and none,
// raids, the companies sent held, named by ids or neither, the local team by who the turn acts as in a game of one
// human or of several. The story, the snapshot, the view and the players are stood in.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';
import { world } from './world.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
Object.assign(globalThis, { innerWidth: 1024, innerHeight: 768 });
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const load = file => import(url(file));
const { db, loadGameData } = await load('gamedata.js');
const { setDiplomacy } = await load('game/galacticrelation.js');
const { overrideState } = await load('game/abilityoverride.js');
const { simRandomState } = await load('game/simrandom.js');
const { GalacticBattles } = await load('game/galacticbattles.js');
const { isHumanFaction } = await load('game/galaxy.js');
const deps = {
  invasionForces: (await load('game/invasion.js')).invasionForces,
  orbitBombingRun: (await load('game/galacticautoresolve.js')).orbitBombingRun,
  unitNameField: (await load('game/unitnames.js')).unitNameField,
  battleUpgrades: (await load('game/planetabilities.js')).battleUpgrades, campaignPowers: (await load('game/battlepowers.js')).campaignPowers,
  tacticalMapLoad: () => {}, takeStoryMap: () => null, snapshotGalaxy: () => ({})
};
const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const found = source.match(/\n {2}landBattleSetup\(\) \{\n([\s\S]*?)\n {2}\}\n/);
const landBattleSetup = new Function(...Object.keys(deps), `return function () {\n${found[1]}\n}`)(...Object.values(deps));
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live } = world(random, db, simRandomState);

const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
// bombers among the pilots and fighters, which cruisers carry and spawn
const unitsOf = () =>
  unitsFile()
    .replace('<SpaceUnit Name="Bomber_Pilot">', `<SpaceUnit Name="Bomber_Pilot">${maybe('Ship_Class', ['Bomber', 'bomber', 'Fighter'], 0.8)}`)
    .replace('<SpaceUnit Name="Fighter">', `<SpaceUnit Name="Fighter">${maybe('Ship_Class', ['Bomber'], 0.3)}${maybe('Land_Bomber_Type', [' Fighter ', 'Nothing'], 0.5)}`);

const unitName = () => random.pick([null, null, '', 'Red Five', 'Home One']);
const marker = () => random.pick([null, null, -1, 0, 4, 12]);
const position = () => Array.from({ length: random.whole(2, 3) }, () => random.pick([0, 1.5, -20, 300.25]));
const cases = [];
const tally = { battles: 0, sent: 0, leads: 0, named: 0, garrison: 0, structures: 0, left: 0, bombing: 0, owners: 0, attackerSecond: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsOf(), 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  // fleets left empty, and fleets in a jump that still name their planet, which orbit's owners leave out
  for (const f of held.fleets) {
    if (random.chance(0.1)) f.units = [];
    if (f.leg && random.chance(0.5)) f.legAt = true;
  }
  for (const f of held.fleets) for (const u of f.units) Object.assign(u, { name: unitName(), pathfinder: random.chance(0.2) });
  for (const p of held.planets) {
    for (const u of [...p.garrison, ...p.ground]) Object.assign(u, { name: unitName(), marker: marker() });
    p.positions = p.tactical.map(position);
  }
  const techs = held.players.map(() => random.pick([0, 1, 3, -1, 2.5, -0, NaN]));
  for (const player of held.players) if (random.chance(0.15)) player.faction = player.faction.toUpperCase();
  held.players.forEach((player, i) => (player.tech = encode(techs[i])));
  const g = live(held);
  held.fleets.forEach((f, fi) => f.legAt && (g.fleets[fi].planet = f.planet));
  g.players.forEach((player, i) => (player.tech = techs[i]));
  g.humans = held.humans.map(f => f.toUpperCase());
  g.campaign = { name: 'Main' };
  held.fleets.forEach((f, fi) => f.units.forEach((u, ui) => {
    const record = g.fleets[fi].units[ui];
    if (u.name !== null) record.unitName = u.name;
    if (u.pathfinder) record.pathfinder = true;
  }));
  held.planets.forEach((p, pi) => {
    const pl = g.planets[pi];
    const named = (record, u) => {
      if (u.name !== null) record.unitName = u.name;
      if (u.marker !== null) record.markerId = u.marker;
    };
    p.garrison.forEach((u, i) => named(pl.garrison[i], u));
    p.ground.forEach((u, i) => named(pl.groundStructures[i], u));
    pl.tacticalStructures.forEach((s, i) => (s.position = p.positions[i]));
  });
  const net = random.chance(0.4),
    me = random.pick([...FACTIONS, 'empire', null]);
  const game = { galaxy: g, net, me, story: null, skirmishRules: false, setup: {},
    viewSnap: () => ({}), battlePlayers: () => [], autoResolveFor: () => null, galacticPerceptions: () => ({}), globalValues: () => ({}),
    tacticalTreasury: () => ({}), techLevels: () => ({}), blackMarketOwned: () => ({}) };
  game.battles = new GalacticBattles(game);
  const battles = [];
  for (let n = random.whole(1, 4); n > 0; n--) {
    const p = random.whole(0, PLANETS - 1);
    const here = g.fleets.filter(f => f.planet === p && !f.leg);
    const side = () => (here.length && random.chance(0.6) ? random.pick(here).owner : random.chance(0.3) ? g.planets[p].owner : random.pick([...FACTIONS, 'empire', null]));
    const attacker = side(),
      defender = side();
    // ids of units in orbit here and anywhere, some not companies the attacker could send
    const gids = g.fleets.flatMap((f, fi) => f.units.map((u, ui) => fi + ':' + ui)).filter(() => random.chance(0.6));
    const way = random.pick(['records', 'records', 'ids', 'none']);
    const records = way === 'records' ? gids : null,
      ids = way === 'ids' ? gids : null,
      leads = way === 'records' && random.chance(0.7) ? gids.filter(() => random.chance(0.4)) : null;
    const b = { p, attacker, defender, mode: 'land', raid: random.chance(0.3) };
    if (records) b.records = game.battles.landRecords(records);
    if (leads) b.leads = game.battles.landRecords(leads);
    if (ids) b.invasionIds = ids;
    if (net) b.humans = [attacker, defender].filter(f => isHumanFaction(g, f));
    game.battle = b;
    const c = landBattleSetup.call(game).campaign;
    const unitOut = u => [u.gid, u.type, u.markerId ?? null, u.unitName ?? null, u.pathfinder ?? null, u.lead ?? null];
    const run = c.bombingRun && [c.bombingRun.owner ?? null, c.bombingRun.type, c.bombingRun.count];
    battles.push({ p, attacker, defender, raid: b.raid, records, leads, ids,
      answer: [c.planet, c.planetType, c.orbitOwners.map(o => o ?? null), run, c.sides.map(s => s ?? null), c.upgrades,
        [c.attacker.side, c.attacker.raid, c.attacker.units.map(unitOut)],
        [c.defender.side, c.defender.units.map(unitOut), c.defender.tacticalStructures.map(s => [s.type, s.owner ?? null, s.position]),
          encode(c.defender.tech), c.defender.structures.map(unitOut)]] });
    tally.battles++;
    tally.sent += c.attacker.units.length;
    tally.leads += c.attacker.units.filter(u => u.lead).length;
    tally.named += [...c.attacker.units, ...c.defender.units, ...c.defender.structures].filter(u => u.unitName).length;
    tally.garrison += c.defender.units.length;
    tally.structures += c.defender.structures.length;
    tally.left += c.defender.tacticalStructures.length;
    tally.bombing += c.bombingRun ? 1 : 0;
    tally.owners += c.orbitOwners.length;
    tally.attackerSecond += c.attacker.side;
  }
  cases.push({ texts, galaxy: held, net, me, battles });
}
write(given, cases, tally);
