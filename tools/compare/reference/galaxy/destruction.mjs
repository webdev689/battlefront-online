// Planet destruction and the abilities a hero uses on the ground through the reference's own `planetdestruction.js`
// (its random stream seeded for each case; victory by its `GalacticVictory`), on random databases read by its
// `loadGameData`: heroes, companies and squadrons holding planet destruction, political bonus and sabotage, spy,
// removal, neutralizing, sabotage, black market and hack abilities, styled every way, enabled or not; planets counting
// for victory or not, vigilant, corrupted, held politically and turning, with leaders in their garrisons; fleets in
// orbit and in jumps, alive and dead; factions allied and playable with leaders; campaigns playing to a superweapon
// killing a leader; then random steps: which types destroy planets, where they may, planets destroyed, and every
// ground-activated ability a hero holds (the political ones only so, as the reference keeps them to itself), by fleets' and garrisons' heroes, filtered, disabled and
// barred, carried or not; with victory's winner and the galaxy after each. The story is left out, as the comparison
// does not hold one; the black market's items, which the reference loads once, are the same for every case.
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
const pd = await import(url('game/planetdestruction.js'));
const { GalacticVictory } = await import(url('game/galacticvictory.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const market = await import(url('game/blackmarket.js'));
// The black market's items, which the reference loads once: the same for every case.
const ITEMS = '<BlackMarketItems><Item Name="Gun"><Faction>Underworld</Faction><Base_Cost_Credits>100</Base_Cost_Credits></Item>' +
  '<Item Name="Cloak"><Faction>Empire</Faction><Tech_Level>3</Tech_Level><Base_Cost_Credits>300</Base_Cost_Credits></Item></BlackMarketItems>';

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Neutral'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const YES = ['yes', 'Yes', '1', 'no', ' yes '];
const STYLES = ['Ground_Activated', 'ground_activated', 'Galactic_Automatic', ''];
const ability = tag => `<${tag}>${maybe('Activation_Style', STYLES, 0.4)}${maybe('Initially_Enabled', ['yes', 'no'], 0.15)}` +
  `${maybe('Causes_Despawn', YES, 0.5)}${maybe('Min_Respawn_Time', ['10', '0'], 0.5)}${maybe('Max_Respawn_Time', ['20'], 0.5)}` +
  `${maybe('Political_Change', ['2', '0.5', '-1'], 0.5)}${maybe('Change_Duration_In_Seconds', ['30', '-1'], 0.4)}` +
  `${maybe('See_Num_Fleets', ['yes'], 0.5)}${maybe('Can_Reduce_Ground_Base_Level', ['yes'], 0.5)}` +
  `${maybe('Removal_Cost_Multiplier', ['1', '0.5'], 0.4)}${maybe('Min_Credit_Siphon_Percentage', ['0.1'], 0.6)}` +
  `${maybe('Max_Credit_Siphon_Percentage', ['0.3'], 0.6)}${maybe('Credit_Siphon_Fiscal_Cycles', ['2', '0'], 0.6)}</${tag}>`;
const TAGS = ['Planet_Destruction_Ability', 'Political_Control_Bonus_Ability', 'Sabotage_Political_Control_Ability', 'System_Spy_Ability',
  'Remove_Corruption_Ability', 'Neutralize_Hero_Ability', 'Galactic_Sabotage_Ability', 'Black_Market_Ability', 'Hack_Super_Weapon_Ability',
  'Siphon_Credits_Ability', 'Slicer_Ability', 'Other_Ability'];
const abilities = () => `<Abilities>${TAGS.filter(() => random.chance(0.35)).map(ability).join('')}</Abilities>`;
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Main">${maybe('Human_Victory_Conditions', ['Galactic_Super_Weapon_Kills_Enemy_Leader', 'Galactic_Super_Weapon_Kills_Enemy_Leader', 'Galactic_Percentage_Control'], 0.9)}` +
  `${maybe('AI_Victory_Conditions', ['Galactic_Super_Weapon_Kills_Enemy_Leader'], 0.8)}</SpaceUnit>` +
  `<SpaceUnit Name="Destroyer">${abilities()}</SpaceUnit><SpaceUnit Name="Hero">${maybe('Is_Generic_Hero', ['yes', 'no'], 0.5)}${abilities()}</SpaceUnit>` +
  `<SpaceUnit Name="Ship"/><SpaceUnit Name="Boss"/><SpaceUnit Name="Secret"><Build_Initially_Locked>yes</Build_Initially_Locked>` +
  `<Build_Can_Be_Unlocked_By_Slicer>yes</Build_Can_Be_Unlocked_By_Slicer><Tech_Level>1</Tech_Level><Affiliation>Rebel, Empire, Underworld</Affiliation></SpaceUnit>` +
  `<GroundCompany Name="Team">${element('Company_Units', random.pick(['Hero, Destroyer', 'Hero', 'Missing', 'Ship']))}</GroundCompany>` +
  `<Squadron Name="Wing">${element('Squadron_Units', random.pick(['Destroyer', 'Hero, Ship']))}</Squadron>` +
  `<GroundCompany Name="BossCo">${element('Company_Units', random.pick(['Boss', 'boss, Ship', 'Ship']))}</GroundCompany>` +
  `<Planet Name="World">${maybe('Behavior', ['PLANET', 'OTHER'], 0.9)}${maybe('Planet_Vigilance', ['yes', 'no'], 0.3)}` +
  `${maybe('Planet_Corruption_Removal_Base_Cost', ['100', '0'], 0.5)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Is_Playable', ['yes', 'no'], name === 'Neutral' ? 0.1 : 0.85)}${name === 'Neutral' ? element('Is_Neutral', 'yes') : ''}` +
  `${maybe('Faction_Leader', ['Boss', ' boss ', 'Ship'], 0.6)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', null]);
const named = () => random.pick([...FACTIONS.slice(0, 3), 'rebel']);
const unit = types => ({ type: random.pick(types), owner: random.chance(0.6) ? null : owner(), dead: random.chance(0.1), carried: random.chance(0.15) });
function galaxyOf() {
  return {
    planets: [0, 1, 2].map(index => ({ owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(), politicalTargetOwner: random.chance(0.85) ? null : owner(),
      background: random.chance(0.05), destroyed: random.chance(0.05), corruption: random.pick([null, -1, 2, 6]), restricted: random.chance(0.15),
      garrison: Array.from({ length: random.whole(0, 3) }, () => unit(['Hero', 'Team', 'BossCo', 'BossCo', 'Destroyer'])),
      ground: Array.from({ length: random.whole(0, 1) }, () => unit(['Ship'])) })),
    fleets: Array.from({ length: random.whole(0, 5) }, () => ({ owner: owner(), planet: random.whole(0, 2), leg: random.chance(0.1),
      units: Array.from({ length: random.whole(1, 3) }, () => unit(['Hero', 'Team', 'Wing', 'Destroyer', 'Ship'])) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 1000, 100000]) })),
    active: random.pick(['Rebel', 'Empire']), sabotageOff: random.chance(0.1), time: random.pick([0, 5]), seed: random.whole(0, 2 ** 32 - 1)
  };
}
const without = (field, value) => (value === null ? {} : { [field]: value });
function live(held) {
  const u = x => ({ ...(x.carried ? { type: db.type('Ship'), carries: db.type(x.type) } : { type: db.type(x.type) }), ...without('owner', x.owner), dead: x.dead });
  return {
    planets: held.planets.map((p, index) => ({ index, name: 'P' + index, type: db.type('World'), ...without('owner', p.owner), ...without('politicalOwner', p.politicalOwner),
      ...without('politicalTargetOwner', p.politicalTargetOwner), background: p.background, destroyed: p.destroyed, pos: [index, 0, 0],
      ...without('currentCorruption', p.corruption), sabotageRestricted: p.restricted, garrison: p.garrison.map(u), groundStructures: p.ground.map(u),
      orbitalStructures: [], production: { space: [], ground: [] } })),
    fleets: held.fleets.map(f => ({ ...without('owner', f.owner), planet: f.planet, ...(f.leg ? { leg: {} } : {}), units: f.units.map(u) })),
    players: held.players.map(p => ({ ...p, tech: 2, maxTech: 5, unlockedTypes: [] })), active: held.active, sabotageOff: held.sabotageOff, time: held.time, campaign: db.type('Main')
  };
}
const name = t => t?.name ?? null;
const dump = (g, v) => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.owner ?? null, !!p.destroyed, p.garrison.map(x => name(x.type)), encode(p.groundLevel ?? null), p.currentCorruption ?? null,
    p.corruptionKind || null, (p.politicalEffects || []).map(e => [e.group, encode(e.value), encode(e.until), e.source]),
    (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, encode(e.dueFrame)]), (p.visibilityModifiers || []).map(m => [m.owner ?? null, m.source, m.mask])]),
  credits: g.players.map(p => encode(p.credits)), market: g.players.map(p => p.blackMarket || []),
  unlocked: g.players.map(p => p.unlockedTypes || []), winner: v.winner ? [v.winner.type, v.winner.player, v.winner.frames] : null, random: simRandomState() }));
// A hero to act: a unit in a fleet, or one of a garrison, by its place.
function actorOf(g) {
  const places = [...g.fleets.flatMap((f, fi) => f.units.map((u, ui) => ['fleet', fi, ui])), ...g.planets.flatMap((p, pi) => p.garrison.map((u, ui) => ['garrison', pi, ui]))];
  if (!places.length) return null;
  const place = random.pick(places);
  const record = place[0] === 'fleet' ? g.fleets[place[1]].units[place[2]] : g.planets[place[1]].garrison[place[2]];
  const planet = place[0] === 'fleet' ? (g.fleets[place[1]].leg ? null : g.fleets[place[1]].planet) : place[1];
  const who = random.chance(0.85) ? named() : owner();
  return { place, planet, owner: who, actor: { type: record.type, owner: who, record, dead: record.dead, ...(planet === null ? {} : { planet: g.planets[planet] }) } };
}

function step(g, v) {
  const pick = random.next();
  if (pick < 0.1) { const t = random.pick(['Destroyer', 'Hero', 'Team', 'Wing', 'Ship']); return { op: 'has', type: t, answer: pd.hasPlanetDestruction(db.type(t)) }; }
  const a = actorOf(g);
  if (!a) return { op: 'none' };
  const p = a.planet ?? random.whole(0, 2), pl = g.planets[p];
  const ignore = random.chance(0.15);
  if (ignore) a.actor.record.checkContestedSpace = false;
  const side = random.pick(['ai', 'ai', 'local', 'remote']);
  const game = { galaxy: g, me: side === 'local' ? a.owner : 'Nobody', isHuman: () => side !== 'ai', panelOffers: new Map(), victory: v };
  const base = { place: a.place, owner: a.owner, ignore, side };
  let out;
  if (pick < 0.25) out = { op: 'allowed', p, ...base, answer: pd.planetDestructionAllowed(game, a.actor, pl) };
  else if (pick < 0.4) {
    const ab = db.type('Destroyer').sub('Abilities').flatMap(n => n.children)[0] ?? null;
    out = { op: 'destroy', p, ...base, answer: pd.activatePlanetDestruction(game, a.actor, pl, ab), after: dump(g, v) };
  } else {
    const filter = random.pick([null, null, 'Team', 'Hero', 'team', 'Ship']);
    const answers = [];
    game.abilitiesDisabled = random.chance(0.05);
    const neutralize = () => { const r = random.chance(0.5); answers.push(r); return r; };
    if (a.planet === null) delete a.actor.planet;
    out = { op: 'ground', ...base, filter, disabled: game.abilitiesDisabled, answer: pd.groundActivated(game, a.actor, filter, neutralize), neutralized: answers, after: dump(g, v) };
  }
  if (ignore) delete a.actor.record.checkContestedSpace;
  return out;
}

const cases = [];
const tally = { steps: 0, destroyed: 0, ground: 0, won: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${maybe('Default_Hero_Respawn_Time', ['30'], 0.6)}` +
      `${maybe('Hack_Super_Weapon_Required_Type', ['Ship', 'Destroyer'], 0.7)}${maybe('Hack_Super_Weapon_Cost', ['100'], 0.5)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries({ ...texts, 'Data/XML/BlackMarketItems.xml': ITEMS })) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  if (!made) await market.loadBlackMarket();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const v = new GalacticVictory({ galaxy: g });
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, v)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.destroyed += steps.filter(s => s.op === 'destroy' && s.answer).length;
  tally.ground += steps.filter(s => s.op === 'ground' && s.answer).length;
  tally.won += v.winner ? 1 : 0;
  cases.push({ texts, items: ITEMS, galaxy: JSON.parse(JSON.stringify(held, (k, x) => (typeof x === 'number' ? encode(x) : x))), steps });
}
write(given, cases, tally);
