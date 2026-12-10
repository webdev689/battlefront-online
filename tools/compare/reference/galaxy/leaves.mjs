// The galaxy's leaves through the reference's own `planetstats.js`, `galacticspeed.js`, `galacticowner.js` and
// `abilityoverride.js`, on random databases read by its `loadGameData`: planets' values with and without a campaign's
// overrides, game speeds, units given to factions in fleets and on planets, and story switches of abilities read by
// owners and types named in any case.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const stats = await load('game/planetstats.js');
const speed = await load('game/galacticspeed.js');
const owner = await load('game/galacticowner.js');
const overrides = await load('game/abilityoverride.js');

const ODD = ['0', '-0', '1e3', '.5', '5.', '+7', '1e400', 'NaN', '', 'abc', '12abc', '0x1A', ' 4 ', '3 5'];
const STATS = ['Planet_Credit_Value', 'Political_Control', 'Max_Space_Base', 'Special_Structures_Land'];
const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const WORDS = ['yes', 'Yes', 'no', 'NO', 'false', 'False', '0', '1', '', ' no ', 'nope', 'off'];
const TYPES = ['Kuat', 'Ship', 'ship', 'SHIP', 'Other', ''];
const ABILITIES = ['Cloak', 'cloak', 'Spy', 'Hide', ''];
const numberText = () => (random.chance(0.6) ? String(random.whole(-5, 40)) : random.pick(ODD));
const cased = text => random.pick([text, text.toLowerCase(), text.toUpperCase()]);
const faction = () => random.pick([null, '', ...FACTIONS, ...FACTIONS.map(cased), 'Nobody']);

function unitsFile() {
  const parts = [];
  for (let index = 0; index < 3; index++) {
    const values = STATS.filter(() => random.chance(0.7)).map(tag => `<${tag}>${numberText()}</${tag}>`);
    parts.push(`<Planet Name="Planet${index}">${values.join('')}</Planet>`);
  }
  for (const name of ['Kuat', 'Ship']) {
    const abilities = Array.from({ length: random.whole(0, 3) }, () => {
      const named = random.pick(ABILITIES);
      const attribute = random.chance(0.5) ? ` Name="${named}"` : '';
      const element = random.chance(0.5) ? `<Name>${random.pick(ABILITIES)}</Name>` : '';
      const enabled = random.chance(0.7) ? `<Initially_Enabled>${random.pick(WORDS)}</Initially_Enabled>` : '';
      return `<Galactic_Stealth_Ability${attribute}>${element}${enabled}</Galactic_Stealth_Ability>`;
    });
    parts.push(`<SpaceUnit Name="${name}"><Abilities>${abilities.join('')}</Abilities></SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

const override = () => random.pick([undefined, undefined, 0, -0, 3, 2.5, NaN, -1]);
const cases = [];
const tally = { planets: 0, units: 0, switches: 0, reads: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': `<Factions>${FACTIONS.map(name => `<Faction Name="${name}"/>`).join('')}</Factions>`,
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();

  const planets = [0, 1, 2].map(index => {
    const planet = { type: db.type(`Planet${index}`) };
    const set = (field, value) => value !== undefined && (planet[field] = value);
    set('statCreditValue', override());
    set('statPolitical', override());
    set('statMaxStarbase', override());
    set('structureSlots', override());
    return planet;
  });
  const fallbacks = [undefined, 0, 7, -2];
  const planetAnswers = planets.map(planet => {
    const fallback = random.pick(fallbacks);
    return [stats.planetCreditValue(planet), stats.planetPolitics(planet), stats.planetMaxStarbase(planet, fallback),
      stats.planetMaxGroundSlots(planet, fallback), encode(fallback)].map(encode);
  });
  tally.planets += planets.length;

  const speeds = Array.from({ length: 4 }, () => random.pick([NaN, -1, 0, 0.5, 1, 1.25, 1.75, 2, 5, random.number(0, 3)]));
  const speedAnswers = { multipliers: [0, 1, 2, 3, 4, 5].map(index => encode(speed.strategicMultiplier(index))),
    nearest: speeds.map(speed.strategicIndexOf) };

  // Fleets and planets' units, then units given to factions one after another.
  const unitOf = () => ({ type: db.type('Ship'), ...(random.chance(0.3) ? { owner: faction() } : {}) });
  const galaxy = { fleets: Array.from({ length: random.whole(1, 3) }, () => ({ owner: faction(),
    units: Array.from({ length: random.whole(1, 3) }, unitOf) })), planets: [{ garrison: [unitOf()] }] };
  const start = { fleets: galaxy.fleets.map(f => ({ owner: f.owner, units: f.units.map(u => u.owner ?? null) })),
    garrison: galaxy.planets[0].garrison[0].owner ?? null };
  const changes = [];
  for (let step = random.whole(1, 5); step > 0; step--) {
    const inFleet = random.chance(0.8);
    const fleet = random.whole(0, galaxy.fleets.length - 1);
    const where = inFleet ? { fleet, unit: random.whole(0, galaxy.fleets[fleet].units.length - 1) } : { planet: 0 };
    const record = inFleet ? galaxy.fleets[where.fleet].units[where.unit] : galaxy.planets[0].garrison[0];
    const to = faction();
    const found = owner.changeGalacticOwner({ galaxy }, record, to);
    changes.push({ where, to, found: found ? galaxy.fleets.indexOf(found) : null, owner: record.owner ?? null,
      ships: galaxy.fleets.map(f => f.units.map(u => owner.shipOwner(u, f) ?? null)) });
    tally.units++;
  }

  // Players, story switches and reads.
  const players = FACTIONS.filter(() => random.chance(0.7)).map(name => ({ faction: random.chance(0.8) ? name : cased(name) }));
  const g = { players };
  overrides.overrideState.any = false;
  const steps = [];
  for (let step = random.whole(1, 8); step > 0; step--) {
    if (random.chance(0.4)) {
      const player = random.chance(0.85) && players.length ? random.whole(0, players.length - 1) : null;
      const type = cased(random.pick(TYPES)),
        ability = cased(random.pick(ABILITIES)),
        disabled = random.chance(0.5);
      const changed = overrides.setAbilityOverride(player === null ? null : players[player], type, ability, disabled);
      steps.push({ set: { player, type, ability, disabled, changed } });
      tally.switches++;
    } else {
      const type = random.pick(['Kuat', 'Ship']),
        named = random.pick([db.type(type).name, db.type(type).name, db.type(type).name, cased(type), '']),
        list = db.type(type).sub('Abilities').flatMap(n => n.children);
      if (!list.length) continue;
      const ability = random.whole(0, list.length - 1),
        who = faction();
      steps.push({ read: { owner: who, type, named, ability, enabled: overrides.abilityEnabled(g, who, named, list[ability]) } });
      tally.reads++;
    }
  }
  cases.push({ texts, planets: planets.map(planet => ({ statCreditValue: encode(planet.statCreditValue),
    statPolitical: encode(planet.statPolitical), statMaxStarbase: encode(planet.statMaxStarbase),
    structureSlots: encode(planet.structureSlots), given: ['statCreditValue', 'statPolitical', 'statMaxStarbase',
      'structureSlots'].map(field => field in planet) })), planetAnswers, speeds: speeds.map(encode), speedAnswers,
  start, changes, players: players.map(p => p.faction), steps,
  overridden: overrides.overrideState.any });
}

write(given, cases, tally);
