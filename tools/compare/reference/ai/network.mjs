// The AI's network of routes through the reference's own `galacticnetwork.js`, on random databases read by its
// `loadGameData` and trade routes by `galaxy.js`'s `loadCampaignData` (made to read each case's files afresh): planets
// placed near and far, raised by their types, in the background, destroyed, restricted and revealed; trade routes of
// every speed, named twice; enemies' fleets and stations of every power; then steps of time passing, fleets moving and
// dying and planets restricted, between which sides ask for their networks, rows and paths, kept for 3 seconds as
// the reference keeps them. Types have no members, so the picture of forces may be made at every step.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'ai-network-galaxy', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);
// The memo of factions' relations is kept by owner's name for the page's life; each case's database starts it afresh.
const from = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [forces, network] = await loadChanged(given, 'ai-network', [
  ['public/js/game/galacticforces.js', [from('../gamedata.js'), from('./galaxy.js'), from('./galacticowner.js'),
    ['export function strategicCategories', 'export const forgetRelations = () => relationMemo.clear();\nexport function strategicCategories']]],
  ['public/js/game/galacticnetwork.js', [from('../gamedata.js')]]
]);

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const OWNERS = [null, '', 'Empire', 'Empire', 'Rebel', 'Rebel', 'REBEL', 'Hutts'];
const POWERS = ['0', '50', '99', '100', '250', '1000', '12345', '1e6', '3e9', '-500', 'NaN', 'x', '1e40'];
const PLANETS = 6;
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);

const unitsFile = () => `<Units>${Array.from({ length: 4 }, (_, at) =>
  `<SpaceUnit Name="S${at}">${element('Behavior', 'DUMMY_STARSHIP')}${maybe('AI_Combat_Power', POWERS, 0.9)}</SpaceUnit>`).join('')}${
  Array.from({ length: 3 }, (_, at) => `<Planet Name="P${at}">${maybe('Layer_Z_Adjust', ['0', '5', '-30', '200', 'x', '9000'], 0.5)}</Planet>`).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => {
  const lists = ['Allies', 'Enemies'].filter(() => random.chance(0.8)).map(tag => element(tag, cased(random.pick(FACTIONS))));
  return `<Faction Name="${name}">${lists.join('')}</Faction>`;
}).join('')}</Factions>`;
const routesFile = () => `<Routes>${[0, 1, 2].map(i => `<TradeRoute Name="R${i}">${maybe('HS_Speed_Factor', ['1', '2', '0', '0.5', '4', 'x', '0.01'], 0.8)}</TradeRoute>`).join('')}</Routes>`;
const constantsFile = () => `<GameConstants>${maybe('MaximumFleetMovementDistance', ['100', '60', '45', '45', '200', '0', 'x'], 0.7)}</GameConstants>`;

const shipOf = () => ({ type: db.type(`S${random.whole(0, 3)}`), dead: random.chance(0.1) });
const cases = [];
const tally = { steps: 0, matrices: 0, rows: 0, paths: 0, found: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(), 'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(),
    'Data/XML/TradeRouteFiles.xml': '<Files><File>Routes.xml</File></Files>', 'Data/XML/Routes.xml': routesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const campaign = await galaxyFile.loadCampaignData();
  forces.forgetRelations();

  const count = random.chance(0.1) ? random.whole(1, 2) : random.whole(3, PLANETS);
  const planets = Array.from({ length: count }, (_, index) => ({ index, type: db.type(`P${random.whole(0, 2)}`),
    pos: random.chance(0.5) ? [30 * random.whole(0, 4), 30 * random.whole(0, 4), 0] : [random.whole(0, 110), random.whole(0, 110), random.chance(0.7) ? 0 : random.whole(-20, 20)],
    
    background: random.chance(0.05), destroyed: random.chance(0.05), restricted: random.chance(0.08), revealed: random.chance(0.7),
    owner: random.pick(OWNERS), station: random.chance(0.3) ? db.type(`S${random.whole(0, 3)}`) : null,
    stationOwner: random.chance(0.3) ? random.pick(OWNERS) : undefined, garrison: [], groundStructures: [], orbitalStructures: [] }));
  const routes = Array.from({ length: random.whole(0, count) }, () => {
    const a = random.whole(0, count - 1), b = random.whole(0, count - 1);
    return { name: `R${random.whole(0, 2)}`, a, b };
  });
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ owner: random.pick(OWNERS), planet: random.whole(-1, count - 1),
    leg: null, units: Array.from({ length: random.whole(1, 3) }, shipOf) }));
  const humans = random.chance(0.2) ? ['EMPIRE'] : null;
  const autoReveal = random.pick([undefined, true, false, false]);
  const galaxy = { planets, routes: routes.map(r => ({ type: campaign.routes.get(r.name), a: r.a, b: r.b })), fleets, players: [],
    time: 0, humans, autoReveal };
  const controllers = new Map(FACTIONS.filter(() => random.chance(0.8)).map(f => [f.toUpperCase(), { player: { faction: cased(f) } }]));
  const ai = { game: { galaxy }, forces: () => new forces.GalacticForces({ galaxy }), controllers };
  const net = new network.GalacticNetwork(ai);
  const held = { planets: planets.map(p => ({ type: p.type.name, pos: p.pos, background: p.background, destroyed: p.destroyed,
    restricted: p.restricted, revealed: p.revealed, owner: p.owner, station: p.station?.name ?? null, stationOwner: p.stationOwner ?? null })),
  routes, fleets: fleets.map(f => ({ owner: f.owner, planet: f.planet, units: f.units.map(u => [u.type.name, u.dead]) })),
  humans: !!humans, autoReveal: autoReveal ?? null, controllers: [...controllers.values()].map(c => c.player.faction) };

  const steps = [];
  for (let step = random.whole(1, 12); step > 0; step--) {
    const change = {};
    galaxy.time += change.time = random.pick([0, 0.5, 1, 2.9, 3, 3.1, 5]);
    if (fleets.length && random.chance(0.5)) {
      const fleet = random.whole(0, fleets.length - 1);
      change.fleet = [fleet, random.whole(-1, count - 1), random.chance(0.2)];
      fleets[fleet].planet = change.fleet[1];
      if (change.fleet[2]) for (const u of fleets[fleet].units) u.dead = true;
    }
    if (random.chance(0.2)) {
      change.restricted = random.whole(0, count - 1);
      planets[change.restricted].restricted = !planets[change.restricted].restricted;
    }
    const ask = {};
    if (random.chance(0.4) && controllers.size) {
      const controller = random.pick([...controllers.values()]);
      const m = net.matrix(controller);
      const row = random.whole(0, count);
      const r = m.row(row);
      Object.assign(ask, { matrix: controller.player.faction, row, answer: [encode(m.time), [...m.use], [...m.weight], [...m.dist],
        [...r.cost], [...r.prev]] });
      tally.matrices++;
    } else {
      const owner = random.chance(0.8) ? cased(random.pick(FACTIONS)) : random.pick(OWNERS), a = random.chance(0.95) ? random.whole(0, count - 1) : null, b = random.chance(0.95) ? random.whole(0, count - 1) : null;
      const path = net.path(owner, a === null ? null : planets[a], b === null ? null : planets[b]).map(p => p.index);
      Object.assign(ask, { path: owner, from: a, to: b, answer: path });
      tally.paths++;
      if (path.length > 2) tally.found++;
    }
    steps.push({ change, ask });
    tally.steps++;
  }
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
