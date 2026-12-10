// Stealth and relations through the reference's own `galacticfog.js` (its `effects`, made public, and
// `strategicStealth`) and `galacticrelation.js`, on random databases read by its `loadGameData`: unit types with stealth
// companies, stealth and spy abilities written every way, and members in chains, loops and deeper than followed;
// factions neutral, enemies and allies of each other named in any case; units asked about by owners whose abilities
// stories have switched or not; relations a story sets; and fleets and stations met at planets.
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
const overrides = await import(url('game/abilityoverride.js'));
// The fog's effects made public, and the relations reading this copy of the fog, so both share one cache.
const absolute = file => [`from '${file.startsWith('../') ? file : './' + file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file)}'`];
const [fog, relations] = await loadChanged(given, 'galaxy-stealth', [
  ['public/js/game/galacticfog.js', [absolute('../gamedata.js'), absolute('galacticeconomy.js'), absolute('galacticspy.js'),
    absolute('planetstats.js'), absolute('abilityoverride.js'), ['function effects(type', 'export function effects(type']]],
  ['public/js/game/galacticrelation.js', [absolute('../gamedata.js')]]
]);

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const YES = ['yes', 'Yes', 'TRUE', '1', ' yes ', 'no', 'No', 'false', '0', '', 'oui', 'yess'];
const STYLES = ['Galactic_Automatic', 'galactic_automatic', ' Galactic_Automatic ', 'Space_Automatic', ''];
const SEES = ['See_Base_Levels', 'See_Credit_Income', 'See_Credit_Income_Breakdown', 'See_Num_Fleets',
  'See_Most_Powerful_Ship', 'See_Fleet_Contents', 'See_Num_Ground_Companies', 'See_Ground_Company_Contents',
  'See_Special_Structures', 'See_Political_Control', 'See_Political_Control_Breakdown', 'See_Current_Production',
  'See_Minor_Stealth_Heroes', 'See_Major_Stealth_Heroes', 'See_Force_Sensitive_Heroes', 'See_Super_Weapons'];
const TYPES = 7;
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const words = list => list.join(random.pick([', ', ' ', '|', ',']));
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');

function ability() {
  if (random.chance(0.5)) {
    const tag = random.pick(['Galactic_Stealth_Ability', 'galactic_stealth_ability', 'Galactic_Stealth_Abilities']);
    const named = random.chance(0.6) ? ` Name="${random.pick(['Cloak', 'cloak', 'Hide'])}"` : '';
    return `<${tag}${named}>${maybe('Initially_Enabled', YES)}</${tag}>`;
  }
  const tag = random.pick(['System_Spy_Ability', 'SYSTEM_SPY_ABILITY', 'Other_Ability']);
  const sees = SEES.filter(() => random.chance(0.2)).map(see => element(see, random.pick(YES))).join('');
  return `<${tag}>${maybe('Initially_Enabled', YES)}${maybe('Activation_Style', STYLES, 0.9)}` +
    `${maybe('Duration_In_Secs', ['-1', '-0', '0', '30', 'abc', '-5'], 0.8)}${sees}</${tag}>`;
}

function unitsFile() {
  const parts = [];
  for (let index = 0; index < TYPES; index++) {
    const members = (tag) => {
      if (!random.chance(0.4)) return '';
      const names = Array.from({ length: random.whole(1, 3) }, () => random.chance(0.85) ? cased(`T${random.whole(0, TYPES - 1)}`) : 'Missing');
      return element(tag, words(names));
    };
    const abilities = Array.from({ length: random.whole(0, 3) }, ability).join('');
    parts.push(`<SpaceUnit Name="T${index}">${maybe('Is_Stealth_Company', YES, 0.2)}` +
      `${maybe('Galactic_Influence_Range', ['0', '2', '7.5', 'x'], 0.5)}${members('Company_Units')}${members('Squadron_Units')}` +
      `${random.chance(0.8) ? element('Abilities', abilities) : ''}</SpaceUnit>`);
  }
  // A chain deeper than members are followed.
  for (let index = 0; index < 11; index++)
    parts.push(`<SpaceUnit Name="C${index}">${index < 10 ? element('Squadron_Units', `C${index + 1}`) : ''}` +
      `${index === 10 ? element('Is_Stealth_Company', 'yes') : ''}</SpaceUnit>`);
  return `<Units>${parts.join('')}</Units>`;
}

function factionsFile() {
  const parts = FACTIONS.map(name => {
    const others = () => words(FACTIONS.filter(() => random.chance(0.5)).map(cased).concat(random.chance(0.1) ? ['Nobody'] : []));
    return `<Faction Name="${name}">${maybe('Is_Neutral', YES, 0.15)}${random.chance(0.8) ? element('Enemies', others()) : ''}` +
      `${random.chance(0.4) ? element('Allies', others()) : ''}</Faction>`;
  });
  return `<Factions>${parts.join('')}</Factions>`;
}

const owner = () => random.pick([null, '', ...FACTIONS, ...FACTIONS.map(cased), ' Empire ', 'Nobody']);
const typeName = () => random.chance(0.85) ? `T${random.whole(0, TYPES - 1)}` : `C${random.whole(0, 10)}`;
const unitOf = () => ({ type: typeName(), carries: random.chance(0.2) ? typeName() : null,
  stealth: random.chance(0.1) ? random.chance(0.5) : null, dead: random.chance(0.2) });
const live = held => ({ type: db.type(held.type), ...(held.carries ? { carries: db.type(held.carries) } : {}),
  ...(held.stealth === null ? {} : { stealth: held.stealth }), dead: held.dead });

const cases = [];
const tally = { asked: 0, stealthed: 0, relations: 0, enemies: 0, conflicts: 0, met: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();

  const players = FACTIONS.filter(() => random.chance(0.8)).map(faction => ({ faction }));
  const planets = Array.from({ length: random.whole(1, 3) }, () => ({ owner: owner(), stationOwner: random.chance(0.5) ? owner() : null,
    station: random.chance(0.6), spaceLevel: random.pick([0, 1, 3, NaN, -1]) }));
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ owner: owner(), planet: random.whole(-1, planets.length - 1),
    leg: random.chance(0.2), units: Array.from({ length: random.whole(0, 3) }, unitOf) }));
  const galaxy = { players, diplomacy: undefined, fleets: fleets.map(f => ({ owner: f.owner, planet: f.planet, leg: f.leg ? {} : null,
    units: f.units.map(live) })), planets: planets.map(p => ({ ...p, station: p.station ? db.type('T0') : null })) };
  overrides.overrideState.any = false;
  fog.useGalaxy(galaxy);
  relations.setDiplomacy(null);
  const steps = [];
  for (let step = random.whole(1, 12); step > 0; step--) {
    const pick = random.next();
    if (pick < 0.15) {
      const player = random.whole(0, players.length);
      const set = { player: player < players.length ? player : null, type: cased(typeName()), ability: random.pick(['Cloak', 'cloak', 'Hide', '']),
        disabled: random.chance(0.5) };
      overrides.setAbilityOverride(players[set.player] ?? null, set.type, set.ability, set.disabled);
      steps.push({ switch: set });
    } else if (pick < 0.45) {
      const unit = unitOf(), who = random.chance(0.8) ? owner() : undefined;
      const stealthed = fog.strategicStealth(live(unit), who);
      steps.push({ stealth: { unit, owner: who === undefined ? null : who, defaulted: who === undefined, stealthed } });
      tally.asked++;
      tally.stealthed += stealthed ? 1 : 0;
    } else if (pick < 0.55) {
      const set = { a: owner(), b: owner(), relation: random.whole(0, 1) };
      relations.setRelation(galaxy, set.a, set.b, set.relation);
      steps.push({ relate: set });
    } else if (pick < 0.8) {
      const a = owner(), b = owner();
      const answer = relations.relation(a, b);
      steps.push({ relation: { a, b, relation: answer ?? null, enemy: relations.enemy(a, b), set: relations.diplomacy(a, b) ?? null } });
      tally.relations++;
      tally.enemies += answer === 1 ? 1 : 0;
    } else {
      const planet = random.whole(0, planets.length - 1), who = owner(),
        fleet = fleets.length && random.chance(0.5) ? random.whole(0, fleets.length - 1) : null;
      const met = relations.conflictAt(galaxy, planet, who, fleet === null ? null : galaxy.fleets[fleet]);
      steps.push({ conflict: { planet, owner: who, fleet, met,
        hidden: galaxy.fleets.map(f => relations.hidden(f)) } });
      tally.conflicts++;
      tally.met += met ? 1 : 0;
    }
  }
  const effects = Array.from({ length: TYPES }, (_, index) => `T${index}`).concat(['C0', 'C10', 'C5'])
    .map(name => { const e = fog.effects(db.type(name)); return { name, stealth: e.stealth, company: e.company,
      cloaks: e.cloaks.length, members: e.members.map(t => t.name), spies: e.spies.map(s => [s.mask, s.range]) }; });
  cases.push({ texts, players: players.map(p => p.faction), planets: planets.map(p => ({ ...p, spaceLevel: encode(p.spaceLevel) })), fleets, steps, effects });
}

write(given, cases, tally);
