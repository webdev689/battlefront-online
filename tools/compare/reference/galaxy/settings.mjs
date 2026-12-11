// A campaign's custom settings through the reference's own `campaignsettings.js`, on random databases read by its
// `loadGameData`: campaigns that support custom settings or not, with tech and credit limits and per-faction starting
// credits, tech levels and most tech levels written every way; factions with displayed tech adjustments; types locked
// for the slicer at tech levels; then random steps: limits, defaults, credit steps and the credits along the slider,
// tech ranges, shared setups applied and custom settings applied; with the galaxy after each. The campaign's tags are
// read off an object of the database, as the reference reads a campaign's.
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
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const settings = await import(url('game/campaignsettings.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const rows = (tag, values) => FACTIONS.filter(() => random.chance(0.5)).map(f =>
  element(tag, `${random.pick([f, f.toLowerCase(), ' ' + f + ' '])}${random.pick(values)}`)).join('');
const campaign = () => `${maybe('Supports_Custom_Settings', ['yes', 'no', 'x'], 0.5)}${maybe('Min_Custom_Tech_Level', ['1', '2', '0'], 0.5)}` +
  `${maybe('Max_Custom_Tech_Level', ['5', '4', '3.5'], 0.5)}${maybe('Min_Custom_Starting_Credits', ['0', '1000', '2500'], 0.5)}` +
  `${maybe('Max_Custom_Starting_Credits', ['10000', '50000', '7777', '500'], 0.5)}` +
  rows('Starting_Credits', [', 1000', ', 2500.5', '', ', x', ', 0x10', ', 1e3', ',  7 ']) +
  rows('Starting_Tech_Level', [', 1', ', 2', ', x', '']) + rows('Max_Tech_Level', [', 3', ', 5', ', x', '']);
const unitsFile = () => `<Units><SpaceUnit Name="Main">${campaign()}</SpaceUnit>` +
  Array.from({ length: 5 }, (_, i) => `<SpaceUnit Name="T${i}">${maybe('Build_Initially_Locked', ['yes', 'no'], 0.8)}` +
    `${maybe('Build_Can_Be_Unlocked_By_Slicer', ['yes', 'no'], 0.8)}${maybe('Tech_Level', ['0', '1', '2', '3', '4'], 0.8)}` +
    `${maybe('Affiliation', [FACTIONS.filter(() => random.chance(0.5)).join(', '), 'rebel'], 0.9)}</SpaceUnit>`).join('') + '</Units>';
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  `${maybe('Displayed_Tech_Level_Adjustment', ['1', '-1', '0', '2', 'x'], 0.4)}</Faction>`).join('')}</Factions>`;
const faction = () => random.pick([...FACTIONS, 'rebel', ' Empire ', 'Nobody']);
const opt = (values, chance = 0.6) => (random.chance(chance) ? random.pick(values) : undefined);

function step(g) {
  const pick = random.next(), campaign = db.type('Main');
  const limits = settings.campaignLimits(campaign);
  if (pick < 0.15) return { op: 'limits', answer: limits };
  if (pick < 0.3) { const f = faction(); return { op: 'defaults', faction: f, answer: settings.campaignDefaults(campaign, f) }; }
  if (pick < 0.45) {
    const position = random.pick([0, 1, 0.5, 0.33, random.next()]);
    return { op: 'credits', position, answer: [settings.creditSteps(limits), settings.creditsAt(limits, position)] };
  }
  if (pick < 0.55) { const f = faction(); return { op: 'tech', faction: f, answer: [settings.techAdjust(f), settings.techRange(limits, f)] }; }
  if (pick < 0.75) {
    const options = { groundAutoResolve: opt([true, false, 0, 1]), randomEvents: opt([true, false]),
      landPopCap: opt([0, 7, 12.5, 2000, -5, 'x', '25', NaN, 'Infinity']), spacePopCap: opt([0, 120, 74, 20000, 'y']) };
    const setup = random.chance(0.1) ? null : random.chance(0.1) ? {} : { options };
    settings.applyGroundAutoResolve(g, setup);
    return { op: 'setup', setup: setup && JSON.parse(JSON.stringify(setup, (k, v) => (typeof v === 'number' ? encode(v) : v))), after: dump(g) };
  }
  const human = faction(), base = settings.campaignDefaults(campaign, human);
  const chosen = { ...base, custom: random.chance(0.8), credits: random.pick([base.credits, 5000, 0]), tech: random.pick([base.tech, 1, 2, 3]),
    maxTech: random.pick([base.maxTech, 4, 5]), autoResolve: random.pick([0, 1, 2]) };
  settings.applyCampaignSettings(g, chosen, human);
  return { op: 'apply', human, settings: chosen, after: dump(g) };
}
const dump = g => JSON.parse(JSON.stringify({ groundAutoResolve: g.groundAutoResolve ?? null, randomEvents: g.randomEvents ?? null,
  landPopCap: g.landPopCap ?? 0, spacePopCap: g.spacePopCap ?? 0, campaignAutoResolve: g.campaignAutoResolve ?? null,
  players: g.players.map(p => [p.faction, p.credits, p.tech, p.maxTech, p.unlockedTypes || []]) }, (k, v) => (typeof v === 'number' ? encode(v) : v)));

const cases = [];
const tally = { steps: 0, applied: 0, unlocked: 0, setups: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const players = FACTIONS.filter(() => random.chance(0.8)).map(f => ({ faction: f, credits: 100, tech: 1, maxTech: 5, unlockedTypes: random.chance(0.3) ? ['T1'] : [] }));
  const g = { players: players.map(p => ({ ...p, unlockedTypes: [...p.unlockedTypes] })) };
  const steps = Array.from({ length: random.whole(1, 8) }, () => step(g));
  tally.steps += steps.length;
  tally.applied += steps.filter(s => s.op === 'apply' && s.settings.custom).length;
  tally.unlocked += g.players.filter(p => p.unlockedTypes.length).length;
  tally.setups += steps.filter(s => s.op === 'setup').length;
  cases.push({ texts, players, steps });
}
write(given, cases, tally);
