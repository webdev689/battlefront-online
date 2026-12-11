// The AI's files through the reference's own `landbrain.js` (its caches cleared for each case's files), read through a
// file system that lists and reads as the reference's overlay does: random perceptual equation files (named and
// found in the folder), goal-function sets, goals, templates, goal categories, AI players, difficulty adjustments and
// hint sets, written well and badly, with comments, tags in any case, missing closes and stray text; then the brain
// read, factions' players and goal sets, players by name, extensions, adjustment keys, difficulty adjustments, free
// stores and hint sets.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
const find = (regex, list) => {
  const rx = new RegExp(regex, 'i');
  return [...new Set([...list, ...[...files.keys()].filter(k => rx.test(k))])].sort();
};
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: true, rank: () => -1, find };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [brain] = await loadChanged(given, 'ai-brain', [['public/js/game/landbrain.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './simrandom.js'].map(absolute),
  ['const BRAINS = new Map();', 'const BRAINS = new Map();\nexport const forget = () => { PLAYERS = null; ADJUST = null; HINTS = null; BRAINS.clear(); };'],
  ['function parse(src)', 'export function parse(src)']]]]);

const FILES = ['BasicLandEquations', 'AI_Equations_Empire_Land', 'HeroEquations'];
const SETS = ['SetA', 'SetB', 'setc'];
const WS = [' ', '', '\n', '\t', '  ', '\r\n', ' '];
const ws = () => random.pick(WS);
const cased = t => random.pick([t, t, t.toLowerCase(), t.toUpperCase()]);
const word = () => random.pick(['Alpha', 'Beta', 'beta', 'Gamma_2', 'X.Y', 'Fire', '', 'Two Words', 'A|B', 'q<r']);
const number = () => random.pick(['0', '1', '2.5', '-3', '.5', '1e2', 'x', '', ' 7 ', '-', '1.2.3', '99999999999']);
const comment = () => (random.chance(0.15) ? `<!--${random.pick(['', ' <Hidden>1</Hidden> ', '-', '<!--'])}-->` : '');
const noise = () => random.pick(['', '', '', 'stray', '<', '</Broken>', comment(), '<Open>', random.chance(0.2) ? '<!-- open' : '']);
const el = (tag, value, close = true) => `<${tag}>${ws()}${value}${ws()}${close || random.chance(0.9) ? `</${tag}>` : ''}`;
const casedEl = (tag, value) => el(random.chance(0.8) ? tag : cased(tag), value);

const equation = () => random.pick(['1 + 2', 'Function_Alpha.Evaluate * 2', 'Variable_Self.Credits {Parameter_Type = Tie}',
  '', '  ', '<', 'max(1, 2) # 3', '(4']);
function equationFile() {
  const names = ['Alpha', 'Beta', 'beta', 'Gamma', 'REALLYBIG', 'Delta'];
  const body = Array.from({ length: random.whole(0, 5) }, () => {
    const n = random.pick(names);
    return `${noise()}<${n}>${equation()}${random.chance(0.9) ? `</${n}>` : ''}${comment()}`;
  }).join(ws());
  return random.chance(0.8) ? `<Equations>${body}</Equations>` : body;
}
const functionsFile = () => Array.from({ length: random.whole(0, 4) }, () =>
  `<Goal>${ws()}${random.pick(['Attack', 'Defend', 'attack', 'Two Words', ''])}${ws()}</Goal>${ws()}<Function>${ws()}${random.pick(['Alpha', 'Beta', 'Gamma', 'x y'])}${ws()}</Function>${noise()}`).join('\n');
function goalsFile() {
  return Array.from({ length: random.whole(0, 3) }, () => {
    const n = random.pick(['Attack_Goal', 'Defend_Goal', 'attack_goal', 'Scout']);
    const flags = Array.from({ length: random.whole(1, 3) }, () => random.pick(['Friendly', 'ENEMY', ' global ', 'Enemy_Unit', 'Bogus', ''])).join('|');
    const fields = [['GameMode', word], ['Category', word], ['Reachability', word], ['Is_Like', () => 'A, b|c  d'],
      ['Is_Like', word], ['Global_Exclusions', word], ['Per_Failure_Desire_Adjust', number], ['Tracking_Duration', number],
      ['Activation_Tracking_Duration', number], ['Per_Activation_Failure_Desire_Adjust', number], ['Time_Limit', number],
      ['Build_Time_Delay_Tolerance', number]].filter(() => random.chance(0.5)).map(([t, v]) => casedEl(t, v())).join(ws());
    return `${noise()}<${n}>${ws()}<AIGoalApplicationFlags>${ws()}${flags}${ws()}</AIGoalApplicationFlags>${fields}${random.chance(0.9) ? `</${n}>` : ''}`;
  }).join('\n');
}
function templatesFile() {
  return Array.from({ length: random.whole(0, 3) }, () => {
    const n = random.pick(['Opening', 'Midgame', 'opening']);
    const sw = tag => (random.chance(0.6) ? casedEl(tag, `${casedEl('Goals', [casedEl('Category', word()), casedEl('Goal_Type', word())].join(''))}` +
      `${random.chance(0.5) ? casedEl('Plans', [casedEl('Name', word()), casedEl('Goal_Type', word()), casedEl('Goal_Category', word())].join('')) : ''}`) : '');
    const pairs = tag => (random.chance(0.6) ? casedEl(tag, Array.from({ length: random.whole(0, 3) }, () => {
      const k = random.pick(['Military', 'Infra', 'x']);
      return `<${k}>${ws()}${random.pick([number(), word()])}${ws()}</${random.chance(0.9) ? k : cased(k)}>`;
    }).join('')) : '');
    return `<${n}>${ws()}<Priority>${number()}</Priority>${casedEl('Trigger', word())}${casedEl('Un_Trigger', word())}${sw('Turn_On')}${sw('Turn_Off')}` +
      `${pairs('Budget')}${pairs('Tactical_Budget_Allowance')}</${n}>`;
  }).join('\n');
}
const bigEnum = () => Array.from({ length: random.whole(500, 700) }, (_, at) => `<C${at}>${random.whole(-2000000, 2000000)}</C${at}>`).join('');
const enumFile = () => `<AIGoalCategoryType>${random.chance(0.1) ? bigEnum() : ''}${Array.from({ length: random.whole(0, 20) }, () => {
  const n = random.pick(['Land', 'Space', 'Hero', 'Econ', 'Spy', 'Build', 'Army', 'Navy', 'Air', 'Sea']) + random.whole(0, 3);
  return `<${n}>${ws()}${random.pick([String(random.whole(-5, 40)), '-0', '9999999999', 'x', '1.5'])}${ws()}</${n}>`;
}).join('')}</AIGoalCategoryType>`;
function playerFile(name) {
  const parts = [el('Name', name)];
  if (random.chance(0.7)) parts.push(`<GoalProposalFunctionSets>${random.pick(['SetA SetB', ' setc ', '', 'SetA\nMissing'])}</GoalProposalFunctionSets>`);
  for (const t of ['SpaceFreeStoreScript', 'LandFreeStoreScript', 'GalacticFreeStoreScript', 'GoalSetExtensionSize'])
    if (random.chance(0.5)) parts.push(casedEl(t, t === 'GoalSetExtensionSize' ? random.pick(['3', '', '7', '-1', 'x', '4294967297']) : word()));
  if (random.chance(0.6)) parts.push(casedEl('Templates', ['Land', 'Space', 'Galactic'].filter(() => random.chance(0.6)).map(k => casedEl(k, 'Opening  Midgame')).join('')));
  if (random.chance(0.6)) parts.push(casedEl('Difficulty_Adjustments', ['Easy', 'Normal', 'Hard'].filter(() => random.chance(0.6)).map(k => casedEl(k, random.pick(['Easy_Default', 'Hard_Custom', 'normal_default', '']))).join('')));
  return `<AI_Player>${comment()}${parts.join(ws())}</AI_Player>`;
}
const adjustmentsFile = () => `<Difficulty_Adjustments>${['Easy_Default', 'Normal_Default', 'hard_default', 'Hard_Custom'].filter(() => random.chance(0.8)).map(n =>
  `<${cased('Difficulty_Adjustment')}${random.pick([' ', '  ', '\n'])}Name${ws()}=${ws()}"${n}"${random.chance(0.3) ? ' Other="1"' : ''}>` +
  ['Credit_Multiplier', 'Damage_Multiplier', 'Space_AI_Goal_Cycle_Sleep_Duration', 'Galactic_Build_Time_Multiplier', 'Land_AI_Contrast_Multiplier']
    .filter(() => random.chance(0.6)).map(k => casedEl(k, random.pick(['1.5', '-2', '.', '1.2.3', 'x', '3']))).join('') + '</Difficulty_Adjustment>').join('')}</Difficulty_Adjustments>`;
const hintsFile = () => `<HintSets><${random.pick(['TEST_HINT_SET', 'Other'])}>${['A', 'b', 'A'].map(k => `<${k}>${number()}</${k}>`).join('')}</TEST_HINT_SET></HintSets>`;

const cases = [];
const tally = { equations: 0, goals: 0, templates: 0, players: 0, categories: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files/>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': `<Factions>${['Empire', 'Rebel', 'Pirates'].map(f => `<Faction Name="${f}">${random.chance(0.7) ? `<Basic_AI>${random.pick(['EmpireAI', 'rebelai', 'Missing', ''])}</Basic_AI>` : ''}</Faction>`).join('')}</Factions>`
  };
  const put = (path, text) => (texts[path] = text);
  for (const f of FILES) if (random.chance(0.7)) put(`Data/XML/AI/PerceptualEquations/${f}.xml`, equationFile());
  for (const f of ['Zeta', 'alpha_extra', 'Beta2']) if (random.chance(0.5)) put(`Data/XML/AI/PerceptualEquations/${f}.XML`, equationFile());
  if (random.chance(0.2)) put('Data/XML/AI/PerceptualEquations/Sub/Deep.xml', equationFile());
  for (const f of SETS) if (random.chance(0.7)) put(`Data/XML/AI/GoalFunctions/${f}.xml`, functionsFile());
  for (const f of ['LandGoals', 'MoreGoals']) if (random.chance(0.7)) put(`Data/XML/AI/Goals/${f}.xml`, goalsFile());
  for (const f of ['T1', 't2']) if (random.chance(0.7)) put(`Data/XML/AI/Templates/${f}.xml`, templatesFile());
  if (random.chance(0.8)) put('Data/XML/Enum/AIGoalCategoryType.xml', enumFile());
  for (const [f, n] of [['EmpireAI', 'EmpireAI'], ['Rebel', 'RebelAI'], ['None', 'None'], ['Dup', 'empireai']]) if (random.chance(0.6)) put(`Data/XML/AI/Players/${f}.xml`, playerFile(n));
  if (random.chance(0.8)) put('Data/XML/DifficultyAdjustments.xml', adjustmentsFile());
  if (random.chance(0.5)) put('Data/XML/AI/HintSets/Hints.xml', hintsFile());
  if (random.chance(0.3)) put('Data/XML/AI/HintSets/Sub/More.xml', hintsFile());
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  brain.forget();

  const sets = random.chance(0.8) ? SETS : [];
  const b = await brain.readBrain(FILES, sets);
  const show = e => (e[0] === 'num' ? ['num', String(e[1])] : e[0] === 'call' ? ['call', e[1], e[2].map(show)] : e[0] === 'see' ? ['see', e[1], e[2].map(([k, v]) => [String(k), v])] : [e[0], show(e[1]), show(e[2])]);
  const read = {
    eq: [...b.eq].map(([n, e]) => [n, show(e)]), fnOf: [...b.fnOf], goals: [...b.goals],
    defs: [...b.defs.values()].map(d => [d.name, d.typeName, d.flags, d.bits, d.mode, d.category, d.reach, d.like, d.exclusions,
      ...[d.perFailure, d.perStartFailure, d.track, d.startTrack, d.timeLimit, d.buildDelay].map(encode)]),
    templates: [...b.templates.values()].map(t => [t.name, encode(t.priority), t.trigger, t.untrigger,
      ...[t.on, t.off].map(s => [s.cats, s.goals, s.plans.names, s.plans.goals, s.plans.cats]), t.budget, t.tactical.map(([k, v]) => [k, encode(v)])]),
    catOrder: b.catOrder
  };
  tally.equations += b.eq.size; tally.goals += b.defs.size; tally.templates += b.templates.size; tally.categories += b.catOrder.length;
  const playerOf = p => (p ? [p.name, p.sets, p.space, p.land, p.galactic, p.templates.land, p.templates.space, p.templates.galactic, encode(p.ext),
    p.adjust.easy, p.adjust.normal, p.adjust.hard] : null);
  const adjustmentOf = a => (a ? [a.credit, a.damage, a.health, a.shield, a.bribe, a.galacticSleep, a.galacticContrast, a.spaceSleep, a.landSleep,
    a.spaceContrast, a.landContrast, a.build.space, a.build.land, a.build.galactic].map(encode) : null);
  const factions = [];
  for (const faction of ['Empire', 'Rebel', 'Pirates', 'Nobody', '']) {
    const p = await brain.aiPlayer(faction);
    tally.players += p ? 1 : 0;
    const difficulty = random.pick(['Easy', 'medium', 'HARD', null, 'other']);
    factions.push({ faction, sets: await brain.aiSets(faction), player: playerOf(p), difficulty,
      key: brain.adjustmentKey(p ? { player: { adjust: p.adjust } } : null, difficulty),
      adjustment: adjustmentOf(await brain.difficultyAdjustment(faction, difficulty)), store: await brain.aiFreeStore(faction) });
  }
  const types = [];
  for (const name of ['EmpireAI', 'rebelai', 'NONE', 'Missing', null]) {
    const p = await brain.aiPlayerType(name), difficulty = random.pick(['Easy', 'normal', 'Hard']);
    types.push({ name, player: playerOf(p), adjustment: p ? adjustmentOf(await brain.difficultyAdjustment(null, difficulty, p)) : null, difficulty,
      store: await brain.aiFreeStore('Empire', name) });
  }
  const extensions = [undefined, null, '', ' ', '3', ' 4 ', '5', '-1', '12abc', 'x', '4294967297', '1e3'].map(t => [t ?? null, brain.extension(t)]);
  const hints = [...(await brain.loadHintSets())].map(([k, m]) => [k, [...m].map(([h, v]) => [h, encode(v)])]);
  cases.push({ texts, sets, read, factions, types, extensions, hints });
}

write(given, cases, tally);
