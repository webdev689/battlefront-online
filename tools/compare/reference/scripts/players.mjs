// Players as scripts hold them, through the reference's own `ScriptHost` (`scripts.js`) on its Fengari, over its space
// world (`sim.js`'s `World`) with random teams and players, on random databases read by its `loadGameData`, in
// campaigns and skirmishes, over the network and not. Game scoring's script finds players (`Find_Player`) by role and
// by faction in any case, padded and missing, and campaign factions with no player; asks each of their questions;
// gives them money; makes them allies and enemies, which moves players between teams; locks and unlocks types for
// them and asks types of them; and draws types for them to slice. What it finds is written with
// `_CustomScriptMessage`; at the end each player's team, credits and locked types, and the teams.
//
// Left out: whole numbers past 32 bits, which Fengari wraps; a script's reading of the reference's own fields of its
// objects; difficulties named as JavaScript's own properties (`constructor`).
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';
import { Random, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
new Function('window', readFileSync(join(given.reference, 'public/vendor/fengari/fengari-web.js'), 'utf8'))(globalThis);
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const { loadFengari } = await load('lua.js');
const sim = await load('game/sim.js');
const { ScriptHost } = await load('game/scripts.js');
const { seedSim, simRandomDraws } = await load('game/simrandom.js');
const { setTacticalRules } = await load('game/tacticalrules.js');
const THREE = await load('../vendor/three/build/three.module.js');
const fengari = await loadFengari();
console.warn = () => {};
const nowhere = new Proxy({}, { get: () => () => undefined });

const pick = list => random.pick(list);
const whole = (low, high) => random.whole(low, high);
const chance = probability => random.chance(probability);

const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const TYPES = 6;
const cased = text => pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'false', ''];

function factionsFile() {
  const named = [...FACTIONS, 'Neutral', 'Pirates'];
  return `<Factions>${named.map(name => `<Faction Name="${name}">${chance(0.3) ? element('Is_Neutral', pick(WORDS)) : ''}</Faction>`).join('')}</Factions>`;
}

function unitsFile() {
  const parts = [];
  for (let index = 0; index < TYPES; index++) {
    const values = [];
    const some = (probability, tag, make) => {
      if (chance(probability)) values.push(element(tag, make()));
    };
    some(0.8, 'Affiliation', () => FACTIONS.filter(() => chance(0.5)).map(cased).join(pick([', ', ' ', '|'])));
    some(0.7, 'Build_Initially_Locked', () => pick(WORDS));
    some(0.7, 'Build_Can_Be_Unlocked_By_Slicer', () => pick(WORDS));
    some(0.7, 'Tech_Level', () => pick(['0', '1', '2', '3', '5', '1.5', 'x']));
    some(0.7, 'Slice_Cost_Credits', () => pick(['100', '300', '1000', '0', '-5', 'x', '7']));
    parts.push(`<SpaceUnit Name="T${index}">${values.join('')}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

const log = what => `_CustomScriptMessage("log", ${what})`;
const NAMES = () => pick(['"LOCAL"', '"local"', '"NEUTRAL"', '"Hostile"', `"${cased(pick(FACTIONS))}"`, `"${cased(pick(FACTIONS))}"`,
  `" ${pick(FACTIONS)} "`, '"Pirates"', '"neutral"', '"Missing"', 'nil', '""', '0', 'players[1]']);
const QUESTIONS = ['Is_Valid', 'Get_Faction_Name', 'Get_Name', 'Get_ID', 'Is_Human', 'Is_Neutral', 'Get_Credits',
  'Get_Tech_Level', 'Get_Difficulty', 'Retreat', 'Select_Object', 'Release_Credits_For_Tactical', 'Get_Space_Station',
  'Enable_As_Actor', 'Disable_Bombing_Run', 'Missing_One'];
const someone = () => `players[${whole(1, 4)}]`;
const asked = (who, what) => `do local p = ${who} if p then ${what} end end`;

function statement() {
  return pick([
    () => `players[table.getn(players) + 1] = Find_Player(${NAMES()})`,
    () => `players[table.getn(players) + 1] = Find_Player(${NAMES()})`,
    () => log(`tostring((Find_Player(${NAMES()})))`),
    () => log(`Find_Player(${NAMES()}) == Find_Player(${NAMES()})`),
    () => asked(someone(), log(`p.${pick(QUESTIONS)}()`)),
    () => asked(someone(), log(`p.${pick(QUESTIONS)}()`)),
    () => asked(someone(), log(`count(p.${pick(QUESTIONS)}())`)),
    () => asked(someone(), log(`p.${pick(['Is_Enemy', 'Is_Ally'])}(${pick([someone(), 'nil', 'types[1]', '"Empire"'])})`)),
    () => asked(someone(), `p.Give_Money(${pick(['100', '-50', '"25"', 'nil', '0', '2.5', '"x"', '{}'])}) ${log('p.Get_Credits()')}`),
    () => asked(someone(), `p.${pick(['Make_Ally', 'Make_Enemy'])}(${pick([someone(), someone(), 'nil', 'types[1]'])})`),
    () => asked(someone(), log('tostring((p.Get_Enemy()))')),
    () => asked(someone(), `p.${pick(['Lock_Tech', 'Unlock_Tech'])}(${pick(['types[1]', 'types[2]', 'nil', someone()])})`),
    () => `do local t = types[${whole(1, 2)}] if t then ${log(`t.${pick(['Is_Build_Locked', 'Is_Affiliated_With'])}(${pick([someone(), 'nil'])})`)} end end`,
    () => asked(someone(), `local t = p.Give_Random_Sliceable_Tech() ${log('t and t.Get_Name()')} ${log('p.Get_Tech_Level()')}`),
    () => `types[table.getn(types) + 1] = Find_Object_Type("T${whole(0, TYPES - 1)}")`,
    () => log(`${pick(['Is_Campaign_Game', 'Is_Multiplayer_Mode'])}()`)
  ])();
}

function scoring() {
  const opening = ['players[1] = Find_Player("LOCAL")', `players[2] = Find_Player("${cased(pick(FACTIONS))}")`,
    `players[3] = Find_Player(${NAMES()})`, `types[1] = Find_Object_Type("T${whole(0, TYPES - 1)}")`];
  const body = [...opening, ...Array.from({ length: whole(10, 50) }, statement)].join('\n');
  // How many results a call gave: Fengari's Lua has `select`, 5.0's `arg.n`.
  const count = 'count = select and (loadstring or load)(\'return function(...) return select("#", ...) end\')() or ' +
    'function(...) return arg.n end';
  return `players = {}\ntypes = {}\n${count}\nfunction main()\n${body}\nend`;
}

const tally = { cases: 0, messages: 0, errors: 0, teams: 0 };
const cases = [];
for (let index = 0; index < Number(given.count); index++) {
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
  const seed = whole(1, 1e9);
  seedSim(seed);
  sim.resetEntityIds();
  const map = { playMin: { x: -1000, y: -1000 }, playMax: { x: 1000, y: 1000 }, objects: [] };
  const world = new sim.World({ scene: new THREE.Scene(), fx: nowhere, audio: nowhere, map });
  world.tacticalRules = setTacticalRules({});
  const teams = Array.from({ length: whole(1, 3) }, (_, at) => world.addTeam(new sim.Team(at, pick(FACTIONS))));
  const players = [];
  for (let id = 0, count = whole(1, 4); id < count; id++) {
    const made = { id, team: whole(0, teams.length - 1), human: chance(0.4), credits: pick([0, 500, 6000, 12.5]),
      difficulty: pick(['easy', 'medium', 'hard', 'other']), name: pick(['', 'Ace']),
      credit: chance(0.3) ? pick([0.5, 2]) : null, campaignTech: chance(0.4) ? pick([0, 1, 2, 4, 5]) : null };
    const player = world.addPlayer(new sim.Player(id, teams[made.team], { human: made.human, credits: made.credits,
      name: made.name, difficulty: made.difficulty, color: new THREE.Color(0, 0, 0) }));
    if (made.credit !== null) player.adjust = { health: 1, shield: 1, damage: 1, credit: made.credit, build: { space: 1 } };
    if (made.campaignTech !== null) player.campaignTech = made.campaignTech;
    players.push(made);
  }
  const setup = { mapFile: 'Space', campaign: chance(0.5) ? {} : undefined, net: chance(0.5) };
  const human = chance(0.7) ? world.players[whole(0, world.players.length - 1)] : undefined;
  const script = scoring();
  const path = 'DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA';
  const host = new ScriptHost({ world, human, setup }, fengari, [path]);
  for (const [key, file] of host.index) if (file === path) host.sources.set(key, script);
  await host.prime();
  for (let step = 0; step < 3; step++) {
    world.time += 1;
    host.update(1);
  }
  // The host loads each player's space brain without waiting (`loadSpaceBrain`); it must finish before the next
  // case's database is read, or it finds factions while none are read and the reference remembers them missing.
  await new Promise(resolve => setTimeout(resolve, 0));
  const messages = [...host.messages].map(([file, lines]) => [file, lines]);
  tally.cases++;
  tally.messages += messages.reduce((sum, [, lines]) => sum + lines.length, 0);
  tally.errors += host.errors.size;
  tally.teams += world.teams.length;
  cases.push({ seed, texts, teams: teams.map(team => team.factionName), players, campaign: !!setup.campaign,
    net: setup.net, human: human ? human.id : null, script, draws: simRandomDraws(), messages,
    errors: [...host.errors].map(([name, error]) => [name, String(error).split('\n')[0]]),
    after: world.players.map(player => ({ team: player.team.id, credits: player.credits,
      locked: [...(player.lockedTech || [])].map(type => type.name) })),
    worldTeams: world.teams.map(team => [team.factionName, team.players.map(player => player.id)]) });
}

write(given, cases, tally);
