// The weather, combat modifiers, energy, bonuses and the surface under each unit, by the reference's own `LandWorld`
// (`land.js`): random databases read by its `loadGameData`, of types powered or not, of odd energy pools and refills,
// weather categories, movement classes, surface groups and categories, with combat bonus abilities and battlefield
// modifiers of every field, style, target, faction and switch, companies and unique units; random weather, scenario
// and surface tables; small terrains of surfaces of every kind, water or none; two to four sides on teams or not; and
// units of odd health, shields, ranges and multipliers, some dead, inside, restoring or unpowered. Then up to ten
// steps of one to three of: a scenario set (`setWeather`), the weather's turn of the step (its text in `update`, run
// as it is), modifiers given and taken (`addCombatMod`, `dropCombatMod`), bonus sources offered, carried and dropped
// (`bonusSource`, `carryBonuses`, `dropCarried`), story powers switched (`setBattlePower`, `refreshBonuses`), units
// made, moved, dying and gone, sides made weatherproof, bonuses kept up (`syncCombatBonuses`), energy serviced
// (`serviceEnergy`) and the surfaces' turn (`tickSurfaces`). After each, every unit's health, shields, energy, factors,
// range, sight and speed by the weather and surface, the weather, and the bonus holders are compared.
import { readFileSync } from 'node:fs';
import { register } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
process.env.THREE_URL = url('../vendor/three/build/three.module.js');
register(new URL('./three.mjs', import.meta.url).href);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const { db, loadGameData } = await import(url('gamedata.js'));
const land = await import(url('game/land.js'));
const { setBattlePower } = await import(url('game/battlepowers.js'));
// The weather's turn is written into `update`; its text is taken out and run on the world as it is.
const source = readFileSync(join(given.reference, 'public/js/game/land.js'), 'utf8');
const from = source.indexOf('    const wx = this.weather;\n    if (wx.phases.length');
const to = source.indexOf('wx.fog = mix(a.fog, b.fog);\n    }\n', from) + 'wx.fog = mix(a.fog, b.fog);\n    }\n'.length;
const tickWeather = new Function('dt', source.slice(from, to));

const TYPES = ['T0', 'T1', 'T2', 'T3', 'T4'];
const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const TEAMS = [null, [0, 1], [0, 0, 1], [0, 1, 1, 0], [1, 0, 2]];
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');
const PERCENT = ['0.5', '-0.5', '2', '-1', '-0.99', 'x', '0', '0.25', '1.5'];
const bonusOf = () => `<Combat_Bonus_Ability${random.chance(0.8) ? ` Name="${random.pick(['B0', 'b1', ' B0 '])}"` : ''}>` +
  ['Health', 'Shield', 'Energy_Pool', 'Damage', 'Defense', 'Fire_Range', 'Movement_Speed']
    .map(field => maybe(`${field}_Bonus_Percentage`, PERCENT, 0.35)).join('') +
  maybe('Stacking_Category', ['0', '1', '2', '1.7', 'x']) +
  maybe('Activation_Style', ['GROUND_AUTOMATIC', 'SPACE_AUTOMATIC', 'combat_automatic', 'Nothing'], 0.3) +
  maybe('Applicable_Unit_Types', ['T0', 't1, T2', 'T3|T4']) +
  maybe('Applicable_Unit_Categories', ['Infantry', 'Vehicle, Air', 'infantry|Structure']) +
  maybe('Excluded_Unit_Types', ['T0', 'T2'], 0.2) + maybe('Excluded_Unit_Categories', ['Air', 'Vehicle'], 0.2) +
  maybe('Specific_Faction', ['Empire', 'rebel', 'Nobody'], 0.2) + maybe('Initially_Enabled', ['yes', 'No', 'false'], 0.25) +
  '</Combat_Bonus_Ability>';
const fieldOf = () => '<Battlefield_Modifier_Ability>' + maybe('FOW_Reveal_Range_Multiplier', ['1.5', '0.5', '1', '0', 'x', '3']) +
  maybe('Stacking_Category', ['0', '1', '2']) + maybe('Activation_Style', ['GROUND_AUTOMATIC', 'SPACE_AUTOMATIC'], 0.3) +
  maybe('Initially_Enabled', ['yes', 'No'], 0.2) + maybe('Reverse_Application_Logic', ['yes', 'no'], 0.2) +
  '</Battlefield_Modifier_Ability>';
const typesOf = () => TYPES.map(name => `<GroundInfantry Name="${name}">` +
  maybe('Behavior', ['POWERED', 'Selectable, powered', 'POWERED_UP', 'SELECTABLE']) + maybe('LandBehavior', ['Powered', 'X'], 0.3) +
  maybe('Energy_Capacity', ['100', '0', '50.5', 'x', '-10']) + maybe('Energy_Refresh_Rate', ['5', '0', '12.5', 'x', '-3']) +
  maybe('Weather_Category', ['Infantry', 'tank, hover', 'X']) + maybe('MovementClass', ['Infantry', 'Tank', 'Hover']) +
  maybe('SurfaceFX_Name', ['TANK', 'infantry', 'Tank, Hover', 'NONE', 'tank, tank'], 0.8) +
  maybe('CategoryMask', ['Infantry', 'Vehicle | Infantry', 'Structure', 'Air'], 0.85) +
  maybe('Apply_Special_Ability_To_Self_On_Creation', ['yes', 'no', 'True']) +
  maybe('Unique_Ground_Unit', ['T1', 't2'], 0.15) + maybe('Company_Units', ['T0, T1', 'T2', 'Gone, T3'], 0.3) +
  (random.chance(0.6) ? `<Abilities>${Array.from({ length: random.whole(1, 3) }, () => (random.chance(0.75) ? bonusOf() : fieldOf())).join('')}</Abilities>` : '') +
  '</GroundInfantry>').join('');

const KEYS = ['INFANTRY', 'TANK', 'HOVER', 'DEFAULT', 'X'];
const factor = () => random.pick([0.5, 1.5, 0.8, 0, 2]);
const weatherTable = () => ['rain', 'sandstorm', 'clear', 'fog'].filter(() => random.chance(0.8)).map(name =>
  [name, KEYS.filter(() => random.chance(0.5)).map(key => [key, factor()]), KEYS.filter(() => random.chance(0.5)).map(key => [key, factor()])]);
const phaseOf = () => ({ name: random.pick(['rain', 'sandstorm', 'clear', 'Rain', 'fog']), strength: random.pick([0, 0.3, 0.6, 1, NaN]),
  seconds: random.pick([1, 2, 0.5, 0.2, 0.1]), ease: random.pick([0.1, 1, 2, 0.5]), lightning: random.pick([0, 0.5, 1, NaN]),
  fog: random.pick([0, 0.4, NaN]) });
const scenarioTable = () => ['STORM', 'DUST', 'EMPTY'].filter(() => random.chance(0.8)).map(name =>
  [name, random.pick(['', 'Rain_Emitter']), name === 'EMPTY' ? [] : Array.from({ length: random.whole(1, 3) }, phaseOf)]);
const NAMES = ['grass', 'water', 'lava', 'lava', 'good_ground', 'high_ground', 'slow_ground', 'damage_ground', 'damage_ground'];
const value = () => random.pick([0, 0, 1, -0.5, 0.25, 3, 2]);
const surfaceTable = () => ['TANK', 'INFANTRY', 'HOVER'].filter(() => random.chance(0.7)).map(group =>
  [group, NAMES.filter(() => random.chance(0.6)).map(name => [name, [value(), value(), value(), value(), value(),
    random.pick([0, 5, 10, 3]), random.pick([0.5, 1, 0, 2, 0.1])]])]);

const cases = [];
const tally = { worlds: 0, steps: 0, holders: 0, given: 0, burns: 0, changes: 0, refills: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants>' + maybe('EnergyRechargeIntervalInSecs', ['5', '1', '0.01', 'x', '2.5', '0.5'], 0.8) + '</GameConstants>',
    'Data/XML/Factions.xml': '<Factions>' + FACTIONS.map(name => `<Faction Name="${name}"/>`).join('') + '</Factions>',
    'Data/XML/Units.xml': `<Units>${typesOf()}</Units>`
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();

  const teams = random.pick(TEAMS);
  const factions = FACTIONS.slice(0, teams ? teams.length : random.whole(2, 4));
  const size = random.whole(0, 5);
  const kinds = Array.from({ length: random.whole(1, 4) }, () => random.pick([0, 1, 4, 8, 8, 12, 13, 14, 15, 15]));
  const terrain = { size, heights: Float32Array.from({ length: size * size }, () => random.number(-10, 20)),
    layerIndex: Uint8Array.from({ length: size * size }, () => random.whole(0, kinds.length - 1)),
    layers: kinds.map(kind => ({ texture: '', kind })),
    water: random.chance(0.3) ? { mode: random.pick([0, 1, 2, 3]), level: random.number(-10, 20), on: false } : null,
    passability: null };
  const world = new land.LandWorld({ terrain }, null, { factions, teams, credits: 0 });
  const weather = weatherTable(), scenarios = scenarioTable(), surface = surfaceTable();
  world.tables = {
    moves: new Map(),
    weather: new Map(weather.map(([name, sight, speed]) => [name, { sight: new Map(sight), speed: new Map(speed), aim: new Map() }])),
    scenarios: new Map(scenarios.map(([name, emitter, phases]) => [name, { emitter, phases }])),
    surface: new Map(surface.map(([group, kinds]) => [group, new Map(kinds.map(([name, v]) =>
      [name, { speed: v[0], defense: v[1], dealt: v[2], sight: v[3], range: v[4], damage: v[5], delay: v[6], icon: '' }]))]))
  };
  const sides = factions.length;
  const side = () => random.pick([...Array.from({ length: sides }, (_, at) => at), -1, sides]);
  const span = Math.max(0, size - 1) * 20;
  const place = () => (random.chance(0.03) ? NaN : random.number(-10, span + 10));
  const unitOf = () => {
    const maxHealth = random.pick([100, 50, 1, 0]), maxShield = random.pick([0, 0, 40, 10]);
    const fields = { type: random.pick(TYPES), side: side(), x: place(), y: place(), maxHealth, maxShield,
      health: random.pick([maxHealth, maxHealth / 2, 0.5, 0, maxHealth * 1.5]), shield: random.pick([maxShield, maxShield / 4, 0]),
      baseRange: random.pick([140, 0, -0, 55.5]), dead: random.chance(0.08), inside: random.chance(0.08),
      restoring: random.chance(0.1), unpowered: random.chance(0.1), structure: random.chance(0.15),
      mod: random.chance(0.8) ? [random.pick([1, 1, 2, 0.5]), random.pick([1, 1, 3, 0.5])] : null };
    const unit = land.landUnit({ ...fields, type: db.type(fields.type), unitName: '', inside: fields.inside ? {} : null,
      mod: fields.mod && { speed: 1, taken: 1, delay: 1, dealt: 1, energy: fields.mod[0], energyInterval: fields.mod[1], noDiminish: false } });
    world.units.push(unit);
    return { ...fields, x: encode(fields.x), y: encode(fields.y), baseRange: encode(fields.baseRange) };
  };
  const units = Array.from({ length: random.whole(0, 8) }, unitOf);
  const unit = () => random.whole(0, world.units.length - 1);
  const SOURCES = ['x', 'y', 'surface:TANK'];

  const steps = [];
  let time = 0, added = null;
  for (let count = random.whole(1, 10); count > 0; count--) {
    const step = { ops: [], weathered: [], burns: [] };
    for (let ops = random.whole(1, 3); ops > 0; ops--) {
      const kind = random.pick(['weather', 'tick', 'tick', 'tick', 'tick', 'add', 'add', 'drop', 'dropKey', 'source', 'carry', 'dropCarried', 'power',
        'sync', 'sync', 'unit', 'die', 'gone', 'move', 'proof', 'energy', 'energy', 'surfaces', 'surfaces']);
      const has = world.units.length > 0, holders = world.bonusHolders;
      if (kind === 'weather') {
        const name = random.pick(['storm', 'DUST', 'Empty', 'none', '', 'Storm', 'dust']);
        world.setWeather(name);
        step.ops.push([kind, name]);
      } else if (kind === 'tick') {
        const dt = random.pick([0.1, 0.5, 1, 2, 0.05, 3]);
        world.onWeather = name => step.weathered.push(name);
        tickWeather.call(world, dt);
        step.ops.push([kind, dt]);
      } else if (kind === 'add' && has) {
        const op = [kind, unit(), random.pick([0, 1, 2, 2, 3, 3, 4, 4, 4, 5, 6, 7, 8, 9, 10]), random.pick([0, 1, 2]), random.pick(SOURCES), random.pick([0.5, -0.5, 1, -0.99, 0.3, 2, -1])];
        world.addCombatMod(world.units[op[1]], op[2], op[3], op[4], op[5]);
        added = [op[1], op[4]];
        step.ops.push(op);
      } else if (kind === 'drop' && has) {
        // half the time the modifier added last, so a drop often lowers a pool or most health just raised
        const op = added && random.chance(0.5) ? [kind, ...added] : [kind, unit(), random.pick(SOURCES)];
        world.dropCombatMod(world.units[op[1]], op[2]);
        step.ops.push(op);
      } else if (kind === 'dropKey' && has && holders.length) {
        const at = random.whole(0, holders.length - 1), op = [kind, unit(), at, random.whole(0, 2)];
        world.dropCombatMod(world.units[op[1]], holders[at].keys[op[3]]);
        step.ops.push(op);
      } else if (kind === 'source') {
        const op = [kind, random.pick(TYPES), side(), has && random.chance(0.5) ? unit() : -1];
        world.bonusSource(db.type(op[1]), op[2], op[3] >= 0 ? world.units[op[3]] : null);
        step.ops.push(op);
      } else if (kind === 'carry') {
        const op = [kind, random.pick(TYPES), has && random.chance(0.6) ? unit() : -1, TYPES.filter(() => random.chance(0.2)),
          random.chance(0.5) ? side() : null];
        world.carryBonuses(db.type(op[1]), op[2] >= 0 ? world.units[op[2]] : null, op[3].map(name => db.type(name)), op[4] ?? undefined);
        step.ops.push(op);
      } else if (kind === 'dropCarried' && has) {
        const op = [kind, world.units.map((_, at) => at).filter(() => random.chance(0.4))];
        world.dropCarried(new Set(op[1].map(at => world.units[at])));
        step.ops.push(op);
      } else if (kind === 'power') {
        const op = [kind, random.pick(factions), random.pick(TYPES), random.pick(['B0', 'b1', 'X']), random.chance(0.6)];
        setBattlePower(world, op[1], op[2], op[3], op[4]);
        world.refreshBonuses(db.type(op[2]));
        step.ops.push(op);
      } else if (kind === 'sync') {
        world.syncCombatBonuses();
        step.ops.push([kind]);
      } else if (kind === 'unit') {
        step.ops.push([kind, unitOf()]);
      } else if ((kind === 'die' || kind === 'gone') && has) {
        const at = unit();
        world.units[at].dead = true;
        if (kind === 'gone') world.units[at].gone = true;
        step.ops.push([kind, at]);
      } else if (kind === 'move' && has) {
        const op = [kind, unit(), place(), place()];
        Object.assign(world.units[op[1]], { x: op[2], y: op[3] });
        step.ops.push([kind, op[1], encode(op[2]), encode(op[3])]);
      } else if (kind === 'proof') {
        const op = [kind, side()];
        for (const s of world.teamSides(op[1])) (world.weatherproof ||= new Set()).add(s);
        for (const u of world.units) u.wx = null;
        step.ops.push(op);
      } else if (kind === 'energy') {
        const dt = random.pick([0.1, 1, 2.5, 5, 0.04, 0.5]);
        for (const u of world.units) if (!u.dead && u.energy !== null) world.serviceEnergy(u, dt);
        step.ops.push([kind, dt]);
      } else if (kind === 'surfaces') {
        const dt = random.pick([0.1, 0.5, 1, 3]);
        world.time = time += dt;
        world.hurt = (u, damage) => step.burns.push([world.units.indexOf(u), encode(damage)]);
        world.tickSurfaces();
        step.ops.push([kind, dt]);
      }
    }
    step.weather = ((w) => [w.i, encode(w.left), w.name, encode(w.strength), encode(w.level), encode(w.ease), w.out,
      encode(w.lightning), encode(w.fog), w.emitter])(world.weather);
    step.units = world.units.map(u => {
      const e = u.energy === undefined ? [-1] : u.energy === null ? [-2] : encodeAll([u.energy.value, u.energy.tick, u.energy.every, u.energy.cap]);
      return [...encodeAll([u.health, u.maxHealth, u.shield, u.maxShield]), e,
        Array.from({ length: 11 }, (_, t) => encode(world.combatFactor(u, t))), encode(u.range),
        encode(world.sightMod(u)), encode(world.wxOf(u).speed), encode(u.surface ?? NaN), encode(u.burnAt), u.cmods ? u.cmods.size : 0];
    });
    step.holders = world.bonusHolders.map(h => [TYPES.indexOf(h.type.name), h.side, h.host ? world.units.indexOf(h.host) : -1,
      h.carried, h.hit ? h.hit.map(u => world.units.indexOf(u)) : null]);
    tally.holders += step.holders.length;
    tally.given += step.holders.reduce((sum, h) => sum + (h[4] ? h[4].length : 0), 0);
    tally.burns += step.burns.length;
    tally.changes += step.weathered.length;
    tally.steps++;
    steps.push(step);
  }
  tally.refills += world.units.filter(u => u.energy && u.energy.value !== u.energy.base).length;
  tally.worlds++;
  cases.push({ files: texts, factions, teams, size, heights: encodeAll([...terrain.heights]), layerIndex: [...terrain.layerIndex],
    kinds, water: terrain.water && encodeAll([terrain.water.mode, terrain.water.level]), weather, table: surface,
    scenarios: scenarios.map(([name, emitter, phases]) => [name, emitter, phases.map(phase =>
      [phase.name, ...encodeAll([phase.strength, phase.seconds, phase.ease, phase.lightning, phase.fog])])]),
    units, steps });
}

write(given, cases, tally);
