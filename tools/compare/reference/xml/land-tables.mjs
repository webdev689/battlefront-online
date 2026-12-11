// Random land tables through the reference's own `loadLandTables` (`landtables.js`, made to read each case's files
// afresh): each of its twelve files present or not, its entries' tags and attributes in any letter case, values that
// are numbers, odd numbers, words, `none` and nothing, the first top element empty now and then, AnimationSFXMaps.txt
// as lines of words, and RadarMap.xml with its comments, sets and colours whole, cut or misspelt. Each table is
// written as entries in the order the reference keeps them.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
// `fetchText` keeps the text files it read for the page; each case reads its own, decoded as `fetchText` decodes them.
const files = new Map();
globalThis.LAND_TABLE_FILES = files;
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const [{ loadLandTables }] = await loadChanged(given, 'xml-land-tables', [['public/js/game/landtables.js', [
  ["import { fetchText } from '../vfs.js';", "const fetchText = async path => { const bytes = globalThis.LAND_TABLE_FILES.get(path); " +
    "return bytes ? new TextDecoder('windows-1252').decode(bytes) : null; };"],
  ["from '../xml.js'", `from '${url('xml.js')}'`],
  ['if (tables) return tables;', '']]]]);

const NAMES = ['grass', 'Grass', 'MUD', 'snow', 'water', 'lava', 'good_ground', 'Rain', 'rain', 'Sandstorm', 'Easy_Default',
  'Hard_DEFAULT', 'Normal', '_default', 'Track_Tank', 'é', 'ß', 'ı', 'Bolt', ' x ', '', '0', 'clear'];
const NUMBERS = ['1', '2.5', ' 4.5 ', '-3', '-0', '0', '1e3', '.5', '7abc', 'abc', '', 'Infinity', '-Infinity', '0x10',
  '1e400', '12 7', '3,4', 'none'];
const WORDS = ['none', 'NONE', 'None ', 'yes', 'YES', 'true', 'True', 'no', '', 'BUMP', 'Bump_Additive', 'additive',
  'fx_dust', ' spaced  word ', 'é', 'bone_l'];

const name = () => random.pick(NAMES);
const anyCase = word => random.pick([word, word.toUpperCase(), word.toLowerCase()]);
const escape = text => text.replaceAll('&', '').replaceAll('<', '').replaceAll('"', '');
const attrs = list => list.map(([key, value]) => ` ${key}="${escape(value)}"`).join('');
const element = (tag, inner, attributes = []) => `<${tag}${attrs(attributes)}>${inner}</${tag}>`;
const field = (tag, values) => element(anyCase(tag), escape(random.pick(values)));
const some = (tags, values) => tags.filter(() => random.chance(0.7)).map(tag => field(tag, values)).join('');
const many = (low, high, make) => Array.from({ length: random.whole(low, high) }, make).join('');
// A table's file: a first top element left empty now and then, then the one with the entries.
const table = (tag, entries) => (random.chance(0.15) ? '<Empty/>' : '') + element(tag, entries);
const named = (key = 'name') => (random.chance(0.85) ? [[key, name()]] : []);

const KIND_TEXTS = ['Decal_Name', 'Particle_Name', 'SoundFX_Name', 'Dynamic_Track_Name', 'Status_Icon_Name'];
const KIND_NUMBERS = ['Speed_Mod', 'Defense_Mod', 'Damage_Mod', 'FOW_Reveal_Range_Mod', 'Fire_Range_Mod', 'Terrain_Damage',
  'Terrain_Damage_Delay'];
const BONES = ['Dynamic_Track_Left_Bone', 'Dynamic_Track_Right_Bone'];
const surfaceFile = () => table('SurfaceFX', many(0, 4, () => element('SurfaceFX_Group', many(0, 4, () =>
  element('Surface', some(KIND_TEXTS, WORDS) + some(KIND_NUMBERS, NUMBERS) + (random.chance(0.3) ? some(BONES, WORDS) : ''),
    named())) + (random.chance(0.3) ? some(BONES, WORDS) : ''), named())));

const CHANGES = ['Sight_Range_Mod', 'SIGHT_RANGE', 'Speed_Mod', 'speedy', 'Weapon_Accuracy_Mod', 'Accuracy', 'Max_Speed', 'Base_Sight_Range', 'Other'];
const TEXTS = ['Objective_Text', 'ICON_NAME', 'display_text', 'Class_Text', 'Description_Text'];
const weatherFile = () => table('WeatherModifiers', many(0, 4, () => element('Weather_Modifier', many(0, 6, () =>
  random.chance(0.3) ? field(random.pick(TEXTS), WORDS) : element(random.pick(CHANGES), random.pick(NUMBERS), named())),
  named())));

const PHASE = ['Emitter_Intensity', 'Duration', 'Ease_Out_Duration', 'Lightning_Intensity', 'Fog_Plane_Interpolation_Alpha'];
const scenarioFile = () => table('WeatherScenarios', many(0, 3, () => element('Weather_Scenario', many(0, 4, () =>
  element(random.pick(['Phase', 'PHASE_1', 'Rephased', 'Step']), some(PHASE, NUMBERS), named())),
  [...named(), ...(random.chance(0.7) ? [['emitter_name', name()]] : [])])));

const LISTS = ['20 30', '15', '0,0 1 1 2', ' 3 , 4,,5 ', 'x 2', '', '-0 0', '1e3,abc,7'];
const decalFile = () => table('TerrainDecalFX', many(0, 4, () => element('Decal', some(['Scale', 'UV_Slot'], LISTS) +
  some(['Render_Mode', 'Permanent', 'Random_Rotate'], WORDS) +
  some(['Intensity', 'Slot_Scale', 'Fadeout_Time', 'Random_Size_Offset'], NUMBERS), named('Name'))));

const ADJUST = ['Land_Build_Time_Multiplier', 'Credit_Multiplier', 'Damage_Multiplier', 'Health_Multiplier',
  'Shield_Multiplier', 'Land_AI_Goal_Cycle_Sleep_Duration'];
const difficultyFile = () => table('DifficultyAdjustments', many(0, 4, () =>
  element('Difficulty_Adjustment', some(ADJUST, NUMBERS), named('Name'))));

const SOUNDS = ['rain, 0.5, SFX_Rain, 3, 9', 'Rain,0,SFX_Rain', 'sandstorm, x, SFX_Wind, -0, abc', 'snow, 1, none, 2',
  'a, b', '', 'storm, 2, SFX_Thunder, 4', ' Rain , 1e3 , NONE '];
const audioFile = () => table('WeatherAudio', many(0, 5, () =>
  element(random.pick(['Ambient_Loop', 'Intermittent_Sound', 'INTERMITTENT', 'Loop']), random.pick(SOUNDS))));

const TRACK = ['width', 'segment_length', 'fade_begin_distance', 'fade_end_distance', 'fade_distance_per_second', 'opacity'];
const trackFile = () => table('DynamicTrackFX', many(0, 4, () =>
  element('Track', some(TRACK, NUMBERS) + some(['texture_name', 'Render_Mode'], WORDS), named())));

const LINES = ['SURFACE Walk_00 120 Dirt_Step bone_foot', 'sound Walk_00 50 SFX_Step', 'Surface run 3e2 Splash',
  'SOUNDS a 1 b', 'SOUND short 2', '', '  \t SOUND  Idle  x  SFX_Idle  extra', 'SURFACE é -0 é', 'other line here now',
  'SURFACE\tTab\t0\tDust\r'];
const animationFile = () => Array.from({ length: random.whole(0, 8) }, () => random.pick(LINES)).join('\n');

const COLOURS = ['1,2,3,4', ' 5 , x ,7', '', '-0,1e3', 'abc'];
const colourOf = () => `<Color name="passability_${random.pick(['land', 'water', 'Wall', 'cliff', ''])}">` +
  `${random.pick(COLOURS)}${random.pick(['</Color>', '<', ''])}`;
const RADAR = [
  () => `<Passability_Color_Settings name="${random.pick(['Land', 'space', '', 'a"b'])}">${many(0, 3, colourOf)}` +
    random.pick(['</Passability_Color_Settings>', '</Passability_Color_Settings>', '']),
  () => `<Land_FOW_Color>${random.pick(COLOURS)}${random.pick(['</Land_FOW_Color>', ''])}`,
  () => `<!-- ${random.pick(['note', '<Land_FOW_Color>9,9</Land_FOW_Color>', colourOf()])}${random.pick([' -->', ''])}`,
  colourOf, () => '<Radar>', () => '</Radar>'];
const radarFile = () => many(0, 8, () => random.pick(RADAR)());

const LIGHTNING = ['Width_Min', 'Width_Max', 'Fadeout_Time_Min', 'Fadeout_Time_Max', 'Detail', 'Number_Bolts',
  'Bolt_Creation_Interval_Min', 'Bolt_Creation_Interval_Max'];
const lightningFile = () => table('LightningEffectTypes', many(0, 3, () => element('Lightning_Effect_Type',
  some(LIGHTNING, NUMBERS) + some(['Displace', 'Color_Start', 'Color_End'], LISTS) + some(['Texture_Name'], WORDS),
  named())));

const KINDS = ['CLEAR', 'Steep', 'obstacle', 'RebelWall', 'EMPIREWALL', 'water', 'Shield', 'InfantryOnly', 'IMPASSABLE',
  'nothing', ' clear ', 'ſteep', ''];
const movesFile = () => table('MovementClassTypeDefs', many(0, 5, () => element(random.pick(['Infantry', 'Vehicle',
  'hover', 'Walker']), Array.from({ length: random.whole(0, 3) }, () => random.pick(KINDS)).join(random.pick(['|', ' | '])))));

const effectFile = () => table('AITerrainEffectiveness', many(0, 4, () => element(random.pick(['Infantry', 'Tank',
  'hover']), many(0, 4, () => element(random.pick(['Grass', 'MUD', 'snow', 'Water']), random.pick(NUMBERS))))));

const FILES = [['SurfaceFX.xml', surfaceFile], ['WeatherModifiers.xml', weatherFile], ['WeatherScenarios.xml', scenarioFile],
  ['DifficultyAdjustments.xml', difficultyFile], ['TerrainDecalFX.xml', decalFile], ['MovementClassTypeDefs.xml', movesFile],
  ['WeatherAudio.xml', audioFile], ['LightningEffectTypes.xml', lightningFile], ['DynamicTrackFX.xml', trackFile],
  ['AnimationSFXMaps.txt', animationFile], ['RadarMap.xml', radarFile], ['AITerrainEffectiveness.xml', effectFile]];

const numbers = list => list.map(encode);
const entries = (map, as) => [...map].map(([key, value]) => [key, as(value)]);
const plain = value => Object.fromEntries(Object.entries(value).map(([key, part]) =>
  [key, typeof part === 'number' ? encode(part) : Array.isArray(part) ? part.map(item =>
    Array.isArray(item) ? numbers(item) : typeof item === 'number' ? encode(item) : item) : part instanceof Map ?
    entries(part, encode) : part]));
function written(t) {
  return {
    surface: entries(t.surface, kinds => ({ kinds: entries(kinds, plain), bones: kinds.bones })),
    weather: entries(t.weather, plain),
    scenarios: entries(t.scenarios, scenario => ({ emitter: scenario.emitter, phases: scenario.phases.map(plain) })),
    decals: entries(t.decals, plain),
    difficulty: entries(t.difficulty, plain),
    weatherAudio: { loops: t.weatherAudio.loops.map(plain), now: t.weatherAudio.now.map(plain) },
    tracks: entries(t.tracks, plain),
    animEvents: entries(t.animEvents, list => list.map(plain)),
    radar: { sets: entries(t.radar.sets, set => Object.entries(set).map(([key, rgba]) => [key, numbers(rgba)])),
      fog: numbers(t.radar.fog) },
    lightning: entries(t.lightning, plain),
    moves: entries(t.moves, encode),
    terrainEff: entries(t.terrainEff, map => entries(map, encode))
  };
}

const HIGH = ['\xe9', '\x92', '\xa0'];
const cases = [];
const tally = { files: 0, surfaces: 0, weathers: 0, phases: 0, decals: 0, events: 0, radarSets: 0, moves: 0 };
for (let made = 0; made < Number(given.count); made++) {
  files.clear();
  const texts = {};
  for (const [file, make] of FILES) {
    if (random.chance(0.15)) continue;
    let text = make();
    if (random.chance(0.2)) text = text.replace(/[a-z]/, () => random.pick(HIGH));
    texts[file] = text;
    files.set('Data/XML/' + file, Uint8Array.from(text, character => character.charCodeAt(0) & 0xff));
    tally.files++;
  }
  const t = await loadLandTables();
  tally.surfaces += t.surface.size;
  tally.weathers += t.weather.size;
  tally.phases += [...t.scenarios.values()].reduce((sum, scenario) => sum + scenario.phases.length, 0);
  tally.decals += t.decals.size;
  tally.events += t.animEvents.size;
  tally.radarSets += t.radar.sets.size;
  tally.moves += t.moves.size;
  cases.push({ files: texts, tables: written(t) });
}

write(given, cases, tally);
