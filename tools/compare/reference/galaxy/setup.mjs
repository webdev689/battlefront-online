// A space battle's record (`galactic.js`'s own `battleSetup`, read from its source, its `campaign`'s sides, units,
// station, orbital structures, upgrades, planet's owner and superweapons), in the random galaxies of `world.mjs` with
// units named and leading or not, the AI's pathfinders on or off, companies whose members ride the flagship or fly as
// ships of their own, a Hutt corruption upgrade and ground structures firing into space; battles at each planet
// between factions named every way and none. The story, the snapshot, the view and the players are stood in.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, options, write } from '../common.mjs';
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
const invasion = await load('game/invasion.js');
const deps = {
  db, aiPathfinder: (await load('game/fleetmanagement.js')).aiPathfinder, shipOwner: (await load('game/galacticowner.js')).shipOwner,
  spaceBattleType: invasion.spaceBattleType, carriedCompany: invasion.carriedCompany, companySpaceForm: invasion.companySpaceForm,
  unitNameField: (await load('game/unitnames.js')).unitNameField, ridesFlagship: (await load('game/campaignbattle.js')).ridesFlagship,
  battleUpgrades: (await load('game/planetabilities.js')).battleUpgrades, campaignPowers: (await load('game/battlepowers.js')).campaignPowers,
  tacticalMapLoad: () => {}, takeStoryMap: () => null, snapshotGalaxy: () => ({})
};
const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const found = source.match(/\n {2}battleSetup\(\) \{\n([\s\S]*?)\n {2}\}\n/);
const battleSetup = new Function(...Object.keys(deps), `return function () {\n${found[1]}\n}`)(...Object.values(deps));
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live } = world(random, db, simRandomState);

const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const membersOf = () => maybe('Company_Units', ['Trooper_Man, Trooper_Man', 'Trooper_Man, Hero_Man', 'Hero_Man', 'Nobody'], 0.7);
const unitsOf = () =>
  unitsFile()
    .replace('<GroundCompany Name="Troopers">', `<GroundCompany Name="Troopers">${membersOf()}`)
    .replace('<GroundCompany Name="Tanks">', `<GroundCompany Name="Tanks">${membersOf()}`)
    .replace('<GroundStructure Name="Turret">', `<GroundStructure Name="Turret">${maybe('Is_Special_Weapon_In_Space', ['yes', 'no'], 0.6)}` +
      maybe('Special_Weapon_Index', ['0', '2', '-1', 'x'], 0.7))
    .replace('</Units>', `<GroundInfantry Name="Trooper_Man">${maybe('Attach_To_Flagship_During_Space_Battle', ['yes', 'no'], 0.7)}` +
      `${maybe('Unique_Space_Unit', ['Cruiser', 'Ghost', ''], 0.3)}${maybe('Space_Model_Name', ['m.alo'], 0.2)}</GroundInfantry>` +
      `<GroundInfantry Name="Hero_Man">${element('Is_Named_Hero', 'yes')}${maybe('Attach_To_Flagship_During_Space_Battle', ['yes'], 0.7)}` +
      `${maybe('Unique_Space_Unit', ['Transport', 'Cruiser'], 0.4)}</GroundInfantry></Units>`);
const constantsOf = () => constantsFile().replace('</GameConstants>',
  `${maybe('Preferred_Pathfinder_Types', ['Transport, Cruiser', 'cruiser', 'Troopers, Ghost, Fighter', 'Hero_Man'], 0.8)}</GameConstants>`);
const factionsOf = () => factionsFile().replace('<Faction Name="Hutts">',
  `<Faction Name="Hutts">${maybe('Automatic_Planetary_Corruption_Upgrade_Type', ['Guard, Turret, Cruiser, Guard'], 0.7)}`);

const unitName = () => random.pick([null, null, '', 'Red Five', 'Home One']);
const unitOut = u => [u.gid, u.type, u.unitName ?? null, u.company ?? null, u.pathfinder ?? null];
const cases = [];
const tally = { battles: 0, units: 0, companies: 0, leads: 0, named: 0, stations: 0, orbital: 0, weapons: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsOf(),
    'Data/XML/Factions.xml': factionsOf(), 'Data/XML/Units.xml': unitsOf(), 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  held.aiPathfinders = random.chance(0.7);
  for (const f of held.fleets) for (const u of f.units) Object.assign(u, { name: unitName(), pathfinder: random.chance(0.1) });
  for (const p of held.planets) p.orbitalNames = p.orbital.map(unitName);
  const g = live(held);
  g.humans = held.humans.map(f => f.toUpperCase());
  g.aiPathfinders = held.aiPathfinders;
  g.campaign = { name: 'Main' };
  held.fleets.forEach((f, fi) => f.units.forEach((u, ui) => {
    const record = g.fleets[fi].units[ui];
    if (u.name !== null) record.unitName = u.name;
    if (u.pathfinder) record.pathfinder = true;
  }));
  held.planets.forEach((p, pi) => p.orbitalNames.forEach((n, i) => n !== null && (g.planets[pi].orbitalStructures[i].unitName = n)));
  const game = { galaxy: g, net: random.chance(0.3), me: random.pick(FACTIONS), story: null, skirmishRules: false,
    viewSnap: () => ({}), battlePlayers: () => [], autoResolveFor: () => null, galacticPerceptions: () => ({}), globalValues: () => ({}),
    tacticalTreasury: () => ({}), techLevels: () => ({}), blackMarketOwned: () => ({}) };
  const battles = [];
  for (let n = random.whole(1, 4); n > 0; n--) {
    const p = random.whole(0, PLANETS - 1);
    const here = g.fleets.filter(f => f.planet === p && !f.leg);
    const side = () => (here.length && random.chance(0.6) ? random.pick(here).owner : random.chance(0.3) ? g.planets[p].owner : random.pick([...FACTIONS, 'empire', null]));
    game.battle = { p, attacker: side(), defender: side(), mode: 'space', humans: [] };
    const c = battleSetup.call(game).campaign;
    const sideOf = s => [s.team, s.units.map(unitOut), s.station ?? null, s.orbital ? s.orbital.map(unitOut) : null];
    battles.push({ p, attacker: game.battle.attacker, defender: game.battle.defender,
      answer: [c.planet, c.planetType, c.upgrades, c.sides, c.planetOwner ?? null, c.planetWeapons, sideOf(c.attacker), sideOf(c.defender)] });
    tally.battles++;
    for (const s of [c.attacker, c.defender]) {
      tally.units += s.units.length;
      tally.companies += s.units.filter(u => u.company).length;
      tally.leads += s.units.filter(u => u.pathfinder).length;
      tally.named += s.units.filter(u => u.unitName).length;
    }
    tally.stations += c.defender.station ? 1 : 0;
    tally.orbital += c.defender.orbital.length;
    tally.weapons += c.planetWeapons.length;
  }
  cases.push({ texts, galaxy: held, battles });
}
write(given, cases, tally);
