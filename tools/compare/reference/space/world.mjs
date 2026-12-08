// A space battle's sides and the units made from their types, through the reference's own `World`, `Team`, `Player`
// and `spawn` (`sim.js`), on random databases read by its `loadGameData` and random setups set up as its battle
// thread's `setUp` (`spacebattleworker.js`) does, its steps that need no model, map or save copied here: teams, then
// players, then the map's objects, then each team's main station. Then units now and then killed and more made, and
// every unit, player and team written with the random stream's draws. No type is a squadron, company or bonus source,
// which come with their slices.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, useLibm, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
useLibm(given.libm);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
// The case's files, by the reference's own key for a path, as windows-1252's bytes; none for any other path.
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const sim = await load('game/sim.js');
const { seedSim, simRandomDraws, simRandomState } = await load('game/simrandom.js');
const { setTacticalRules } = await load('game/tacticalrules.js');
const THREE = await load('../vendor/three/build/three.module.js');

const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const WORDS = ['yes', 'Yes', 'true', 'TRUE', '1', 'no', 'No', 'false', '0', '', 'oui'];
// Numbers as files write them, some not numbers, some past what a double holds, some that overflow once multiplied.
const ODD = ['0', '-0', '1e3', '.5', '5.', '+7', '1e400', '-1e400', '1e306', '-1e306', 'NaN', '', 'abc', '12abc',
  '0x1A', '1,5', ' '];
const BEHAVIORS = ['SELECTABLE', 'REVEAL', 'SIMPLE_SPACE_LOCOMOTOR', 'STARSHIP_LOCOMOTOR', 'BUZZ_DROIDS', 'POWERED',
  'ASTEROID_FIELD_DAMAGE', 'TACTICAL_UNDER_CONSTRUCTION', 'CAPTURE_POINT', 'TACTICAL_BUILD_OBJECTS', 'selectable',
  'Starship_Locomotor', 'HUNT'];
const LAYERS = ['Fighter', 'Frigate', 'Capital', 'SuperCapital', 'frigate | capital', 'Other', '', ' '];
const CATEGORIES = ['Fighter', 'Bomber', 'Transport', 'Corvette', 'Frigate', 'Capital', 'Super', 'Structure',
  'Other', 'corvette | Capital'];
const KINDS = ['HARD_POINT_WEAPON_LASER', 'hard_point_engine', 'HARD_POINT_SHIELD_GENERATOR',
  'HARD_POINT_ENABLE_SPECIAL_ABILITY', ''];
const MESHES = ['', 'HP_A', 'hp_a ', 'HP_B', ' HP_C'];
const DAMAGE = ['Damage_Laser', 'Damage_Ion', '', 'Damage_Missile'];
const STYLES = ['Skirmish_Automatic', 'skirmish_automatic ', 'Space_Automatic', '', 'Skirmish_Automatics'];
const DEFENSES = ['Point_Defense', 'Flak', ' Flak'];
const ABILITY_KINDS = ['SWAP_WEAPONS', 'TURBO', 'POWER_TO_WEAPONS', 'HUNT', 'BARRAGE'];
const TAGS = ['SpaceUnit', 'StarBase', 'starbase', 'SpaceStructure', 'UniqueUnit'];
const HARDPOINT_NUMBERS = ['Health', 'Fire_Range_Distance', 'Fire_Min_Range_Distance', 'Fire_Cone_Width',
  'Fire_Cone_Height', 'Turret_Rotate_Extent_Degrees', 'Fire_Min_Recharge_Seconds', 'Fire_Max_Recharge_Seconds',
  'Fire_Pulse_Count', 'Fire_Pulse_Delay_Seconds', 'Projectile_Damage', 'Fire_Weapon_Delay_Normal'];
const HARDPOINT_FLAGS = ['Is_Targetable', 'Is_Destroyable', 'Is_Turret', 'Fires_Forward',
  'Randomize_Between_Fire_Bones', 'Fire_When_In_Normal_Attack_Mode', 'Fire_When_In_Power_To_Weapons_Mode'];
const UNIT_NUMBERS = ['Layer_Z_Adjust', 'Scale_Factor', 'Max_Speed', 'Min_Speed', 'Max_Rate_Of_Turn',
  'Bank_Turn_Angle', 'Max_Rate_Of_Roll', 'OverrideAcceleration', 'Shield_Points', 'Shield_Refresh_Rate',
  'Energy_Capacity', 'Energy_Refresh_Rate', 'Targeting_Max_Attack_Distance', 'Population_Value',
  'Space_Override_Population_Value', 'Additional_Population_Capacity', 'Space_FOW_Reveal_Range', 'Select_Box_Scale',
  'Select_Box_Z_Adjust', 'Tactical_Health', 'Spawned_Squadron_Delay_Seconds', 'Capture_Point_Radius',
  'Capture_Point_Transition_Time_Seconds', 'Base_Level', 'Projectile_Damage'];
const UNIT_FLAGS = ['Disregard_Space_Layer_For_Guard_Attack_Move', 'Collidable_By_Projectile_Living',
  'Is_Valid_Target', 'Should_Be_Destroyed_When_All_Hardpoints_Destroyed', 'Tactical_Buildable_Constructed'];
const PROJECTILE_NUMBERS = ['Projectile_Max_Flight_Distance', 'Projectile_Energy_Per_Shot',
  'Projectile_Fire_Recharge_Seconds', 'Projectile_Fire_Pulse_Count', 'Projectile_Fire_Pulse_Delay_Seconds'];

const numberText = () =>
  random.pick([
    () => String(random.whole(-20, 3000)),
    () => String(random.number(-5, 50)),
    () => random.number(0, 1000).toFixed(random.whole(0, 3)),
    () => random.pick(ODD)
  ])();
const positive = () => (random.chance(0.85) ? String(random.whole(1, 900)) : numberText());
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const field = (tag, text) => `<${tag}>${text()}</${tag}>` + (random.chance(0.05) ? `<${tag}>${text()}</${tag}>` : '');
const some = (chance, tag, text) => (random.chance(chance) ? field(tag, text) : '');
const list = (names, low, high) => {
  const picked = Array.from({ length: random.whole(low, high) }, () => cased(random.pick(names)));
  return picked.join(random.pick([', ', ' ', ',', ' | ']));
};

// Hardpoints, each firing a projectile or not, in every way the reference reads one.
function hardpointFile(projectiles) {
  let text = '';
  const names = Array.from({ length: random.whole(1, 5) }, (_, index) => `HP${index}`);
  for (const name of names) {
    let inner = some(0.9, 'Type', () => random.pick(KINDS));
    if (random.chance(0.2)) inner += field('Variant_Of_Existing_Type', () => random.pick(names));
    for (const tag of HARDPOINT_NUMBERS) inner += some(0.4, tag, positive);
    inner += some(0.6, 'Collision_Mesh', () => random.pick(MESHES));
    inner += some(0.6, 'Fire_Projectile_Type', () => cased(random.pick([...projectiles, 'Missing', ''])));
    for (const tag of HARDPOINT_FLAGS) inner += some(0.3, tag, () => random.pick(WORDS));
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Fire_Inaccuracy_Distance', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    inner += some(0.3, 'Fire_Category_Restrictions', () => list(CATEGORIES, 0, 3));
    text += `<HardPoint Name="${name}">${inner}</HardPoint>`;
  }
  return { text: `<HardPoints>${text}</HardPoints>`, names };
}

function abilities(ships) {
  let inner = '';
  if (random.chance(0.3)) {
    const income = some(0.7, 'Base_Income_Value', numberText) + some(0.5, 'Base_Interval_In_Secs', positive);
    const style = some(0.6, 'Activation_Style', () => random.pick(STYLES));
    inner += `<Income_Stream_Ability>${income}${style}</Income_Stream_Ability>`;
  }
  const modifier = '<Income_Multiplier>2</Income_Multiplier>';
  if (random.chance(0.15)) inner += `<Income_Stream_Mod_Ability Name="Mod">${modifier}</Income_Stream_Mod_Ability>`;
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    let heal = '';
    for (const tag of ['Heal_Range', 'Heal_Percent', 'Heal_Amount', 'Heal_Interval_In_Secs'])
      heal += some(0.5, tag, numberText);
    heal += some(0.4, 'Single_Target_Heal', () => random.pick(['No', 'false', 'FALSE', 'Yes', '', 'nope']));
    heal += some(0.4, 'Applicable_Unit_Categories', () => list(CATEGORIES, 0, 3));
    heal += some(0.4, 'Applicable_Unit_Types', () => list(ships, 0, 3));
    heal += some(0.3, 'Excluded_Unit_Types', () => list(ships, 0, 2));
    inner += `<Force_Healing_Ability>${heal}</Force_Healing_Ability>`;
  }
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    let swap = some(0.5, 'Weapon_Index', numberText) + some(0.4, 'Initially_Enabled', () => random.pick(WORDS));
    swap += some(0.3, 'Must_Be_Bought_On_Black_Market', () => random.pick(WORDS));
    inner += `<Permanent_Weapon_Swap_Ability Name="Swap${count}">${swap}</Permanent_Weapon_Swap_Ability>`;
  }
  for (let count = random.pick([0, 0, 0, 1, 2]); count > 0; count--) {
    const defense = some(0.8, 'Activation_Style', () => random.pick(STYLES))
      + some(0.3, 'Initially_Enabled', () => random.pick(WORDS));
    inner += `<Laser_Defense_Ability Name="${random.pick(DEFENSES)}">${defense}</Laser_Defense_Ability>`;
  }
  return inner ? `<Abilities SubObjectList="Yes">${inner}</Abilities>` : '';
}

function unitAbilities() {
  let inner = '';
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    const kind = field('Type', () => random.pick(ABILITY_KINDS));
    const flags = some(0.5, 'Supports_Autofire', () => random.pick(WORDS))
      + some(0.3, 'GUI_Activated_Ability_Name', () => random.pick(DEFENSES));
    inner += `<Unit_Ability>${kind}${flags}${some(0.5, 'Active_By_Default', () => random.pick(WORDS))}</Unit_Ability>`;
  }
  return inner ? `<Unit_Abilities_Data SubObjectList="Yes">${inner}</Unit_Abilities_Data>` : '';
}

const tier = (prefix, names) => {
  const level = random.whole(0, 3);
  const row = () => `${cased(random.pick(names))}, ${random.pick(['1', '2', '-1', '0', 'x', '3'])}`;
  const rows = Array.from({ length: random.whole(1, 3) }, row);
  return field(`${prefix}${level}`, () => rows.join(', '));
};

// A database's unit file: ships, stations and pads, projectiles, upgrades, and squadrons a station may keep.
function unitFile(projectileNames, hardpoints) {
  const ship = index => (random.chance(0.15) ? `Ship${index}_Pad` : `Ship${index}`);
  const ships = Array.from({ length: random.whole(2, 6) }, (_, index) => ship(index));
  const upgrades = ['Upgrade0', 'Upgrade1'];
  const squadrons = ['Squadron0'];
  let text = '';
  for (const [index, ship] of ships.entries()) {
    let inner = '';
    if (index > 0 && random.chance(0.2))
      inner += field('Variant_Of_Existing_Type', () => cased(ships[random.whole(0, index - 1)]));
    inner += some(0.9, 'Behavior', () => list(BEHAVIORS, 0, 4));
    inner += some(0.2, 'SpaceBehavior', () => list(BEHAVIORS, 0, 2));
    for (const tag of UNIT_NUMBERS) inner += some(0.3, tag, numberText);
    inner += some(0.4, 'Space_Layer', () => random.pick(LAYERS));
    inner += some(0.5, 'CategoryMask', () => list(CATEGORIES, 1, 2));
    inner += some(0.2, 'Ship_Class', () => cased(random.pick(CATEGORIES)));
    for (const tag of UNIT_FLAGS) inner += some(0.2, tag, () => random.pick(WORDS));
    inner += some(0.3, 'Armor_Type', () => random.pick(['Armor_Frigate', '', 'Armor_Capital']));
    inner += some(0.3, 'Shield_Armor_Type', () => random.pick(['Shield_Frigate', '']));
    inner += some(0.6, 'HardPoints', () => list([...hardpoints, 'HP_Missing'], 1, 4));
    inner += some(0.5, 'Projectile_Types', () => list([...projectileNames, 'Missing'], 1, 3));
    inner += some(0.3, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Targeting_Fire_Inaccuracy', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    const types = () => Array.from({ length: random.whole(0, 3) }, () => cased(random.pick([...ships, ...upgrades])));
    const built = () => [cased(random.pick(FACTIONS)), ...types()].join(', ');
    inner += some(0.3, 'Tactical_Buildable_Objects_Multiplayer', built);
    inner += some(0.3, 'Tactical_Buildable_Objects_Campaign', built);
    if (random.chance(0.4)) inner += tier('Starting_Spawned_Units_Tech_', [...ships, ...squadrons, 'Missing']);
    if (random.chance(0.3)) inner += tier('Reserve_Spawned_Units_Tech_', [...ships, ...squadrons]);
    inner += abilities(ships) + unitAbilities();
    const tag = random.pick(TAGS);
    text += `<${tag} Name="${ship}">${inner}</${tag}>`;
  }
  for (const name of projectileNames) {
    let inner = '';
    for (const tag of PROJECTILE_NUMBERS) inner += some(0.4, tag, numberText);
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Targeting_Fire_Inaccuracy', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    text += `<Projectile Name="${name}">${inner}</Projectile>`;
  }
  for (const name of upgrades) {
    const raises = some(0.7, 'Tactical_Build_Increments_Tech_Level', () => random.pick(WORDS));
    text += `<UpgradeObject Name="${name}">${raises}</UpgradeObject>`;
  }
  for (const name of squadrons)
    text += `<Squadron Name="${name}"><Squadron_Units>${ships[0]}</Squadron_Units></Squadron>`;
  return { text: `<Units>${text}</Units>`, ships, upgrades };
}

function factionFile() {
  let text = '';
  const named = random.chance(0.04) ? FACTIONS : [...FACTIONS, 'Neutral'];
  for (const name of named)
    text += `<Faction Name="${cased(name)}">${some(0.5, 'Space_Tactical_Unit_Cap', numberText)}</Faction>`;
  return `<Factions>${text}</Factions>`;
}

function constantsFile() {
  let inner = '';
  const tags = ['Object_Max_Health_Multiplier_Space', 'Object_Max_Speed_Multiplier_Space',
    'ShieldRechargeIntervalInSecs', 'EnergyRechargeIntervalInSecs'];
  // Now and then a multiplier of 0, which makes an overflowing number not a number.
  const multiplier = () => (random.chance(0.3) ? random.pick(['0', '1', '0.5']) : numberText());
  for (const tag of tags) inner += some(0.3, tag, multiplier);
  return `<GameConstants>${inner}</GameConstants>`;
}

const point = () => ({ x: random.number(-3000, 3000), y: random.number(-3000, 3000) });
const maybe = (chance, make) => (random.chance(chance) ? make() : undefined);
const odd = () => random.number(-2, 5000, 0.08, [NaN, 0, -0, Infinity]);

// What a battle's host sends: its teams, players, the map's objects and their owners, and its options.
function setupOf(ships, upgrades) {
  const teams = Array.from({ length: random.whole(1, 3) }, () => ({
    faction: cased(random.chance(0.03) ? 'Nobody' : random.pick(FACTIONS)),
    mapSide: random.chance(0.2),
    spawnPoints: Array.from({ length: random.whole(0, 2) }, point),
    station: null
  }));
  const ids = [0, 1, 2, 3, 4, 5, 6, 7].sort(() => random.next() - 0.5).slice(0, random.whole(1, 4));
  const players = ids.map(id => ({
    id,
    team: random.whole(0, teams.length - 1),
    human: maybe(0.6, () => random.chance(0.4)),
    credits: maybe(0.7, odd),
    popCap: maybe(0.3, odd),
    name: maybe(0.3, () => random.pick(['', 'Ace', 'Bot'])),
    difficulty: maybe(0.3, () => random.pick(['easy', 'hard'])),
    adjust: maybe(0.3, () => ({ health: random.pick([1, 0.5, 2, 1.25]), shield: random.pick([1, 0.5, 3]), damage: 1,
      credit: 1, buildSpace: 1 })),
    aiPlayerType: maybe(0.2, () => 'Easy_AI'),
    campaignTech: maybe(0.2, () => random.pick([1, 2, 3, 5, 0, NaN, 2.5])),
    creditCap: maybe(0.2, () => random.pick([1000, Infinity, NaN, 0])),
    autofire: maybe(0.3, () => random.chance()),
    spawn: maybe(0.2, point),
    upgrades: maybe(0.3, () => Array.from({ length: random.whole(0, 3) }, () => random.pick([...upgrades, 'Missing'])))
  }));
  const owners = [-1, -1, ...ids, ...ids, 42];
  const mapObjects = Array.from({ length: random.whole(0, 10) }, (_, mapIndex) => ({
    type: cased(random.chance(0.05) ? 'Missing' : random.pick(ships)),
    player: random.pick(owners),
    x: random.number(-3000, 3000),
    y: random.number(-3000, 3000),
    z: random.pick([0, 0, 50, -20]),
    heading: random.number(-4, 4),
    roll: random.pick([0, 0, 0.1]),
    pitch: random.pick([0, -0.2]),
    mapIndex
  }));
  for (const team of teams) if (random.chance(0.5)) team.station = random.whole(0, mapObjects.length);
  const afterwards = Array.from({ length: random.whole(0, 4) }, () =>
    random.chance(0.4)
      ? { kill: random.whole(0, 12) }
      : { type: random.pick(ships), player: random.pick(owners), x: random.number(-3000, 3000), y: 0, heading: 0 }
  );
  return {
    seed: random.whole(0, 4294967295),
    playMin: [-4000, -4000],
    playMax: [4000, 4000],
    fog: random.chance(),
    autofire: maybe(0.5, () => random.chance()),
    skirmish: random.chance(),
    campaign: random.chance(0.3),
    rules: maybe(0.3, () => ({ campaign: random.chance(), skirmish: random.chance(), corrupted: random.chance() })),
    teams,
    players,
    mapObjects,
    afterwards
  };
}

// The steps of `setUp` that need no model, map or save.
function setUp(m) {
  sim.resetEntityIds();
  seedSim(m.seed);
  const map = { playMin: m.playMin, playMax: m.playMax, objects: [] };
  const w = new sim.World({ scene: new THREE.Scene(), fx: null, audio: null, map });
  w.modelOpts = { headless: true };
  w.artReady = () => true;
  w.onEvent = () => {};
  w.fog = !!m.fog;
  w.autofire = m.autofire;
  w.skirmish = !!m.skirmish;
  w.campaign = !!m.campaign;
  w.tacticalRules = setTacticalRules(m.rules || { campaign: w.campaign });
  const teams = m.teams.map((tm, i) => {
    const t = w.addTeam(new sim.Team(i, tm.faction));
    t.mapSide = !!tm.mapSide;
    t.spawnPoints.push(...tm.spawnPoints);
    return t;
  });
  for (const p of m.players) {
    const pl = w.addPlayer(new sim.Player(p.id, teams[p.team], { human: p.human, credits: p.credits, popCap: p.popCap,
      color: new THREE.Color(p.color), difficulty: p.difficulty, name: p.name }));
    if (p.adjust) pl.adjust = p.adjust;
    if (p.aiPlayerType) pl.aiPlayerType = p.aiPlayerType;
    if (p.campaignTech !== undefined) pl.campaignTech = p.campaignTech;
    if (Number.isFinite(p.creditCap)) pl.creditCap = p.creditCap;
    if (p.autofire !== undefined) pl.autofire = p.autofire;
    if (p.spawn) pl.spawn = p.spawn;
    if (p.upgrades) for (const u of p.upgrades) pl.upgrades.add(u);
  }
  const byId = id => (id < 0 ? w.neutral : w.players.find(p => p.id === id));
  for (const x of m.mapObjects) {
    const ty = db.type(x.type),
      owner = byId(x.player);
    if (!ty || !owner) continue;
    const u = w.spawn(ty, owner, x.x, x.y, x.heading);
    if (!u || u.isSquad) continue;
    u.z = x.z || 0;
    u.roll = x.roll;
    u.pitch = x.pitch;
    u.mapIndex = x.mapIndex;
  }
  m.teams.forEach((tm, i) => {
    if (tm.station !== null) {
      const u = w.units.find(u => u.mapIndex === tm.station);
      if (u) teams[i].station = teams[i].firstStation = u;
    }
  });
  w.recountPop();
  const made = [];
  for (const step of m.afterwards) {
    if (step.kill !== undefined) {
      if (w.units[step.kill]) w.units[step.kill].dead = true;
      continue;
    }
    const owner = byId(step.player);
    const u = owner ? w.spawn(db.type(step.type), owner, step.x, step.y, step.heading) : null;
    made.push(u ? u.id : null);
  }
  return { w, made };
}

const numbers = object => Object.fromEntries(Object.entries(object).map(([key, value]) => [key, encode(value)]));
const encoded = list => list.map(encode);
const strays = map => [...map].map(([category, distance]) => [category, encode(distance)]);
const hardpoint = (h, all) => ({
  definition: h.def.name, kind: h.kind, mesh: h.mesh, route: h.route ? all.indexOf(h.route) : null,
  projectile: h.proj ? h.proj.name : null, damageType: h.damageType, modes: h.modes,
  delays: h.delays ? numbers(h.delays) : null, inaccuracy: strays(h.inaccuracy), restrict: [...h.restrict],
  flags: [h.alive, h.targetable, h.destroyable, !!h.forward, h.randomBetweenBones],
  numbers: encoded([h.maxHealth, h.health, h.range, h.minRange, h.coneWidth, h.coneHalf, h.coneUp, h.turret,
    h.rechargeMin, h.rechargeMax, h.pulses, h.pulseDelay, h.projDamage, h.cooldown, h.pulsesLeft, h.pulseTimer,
    h.fireIndex, h.facing])
});
const weapon = g => g && {
  projectile: g.proj.name, damageType: g.damageType, inaccuracy: g.inaccuracy.map(strays), fixed: g.fixed,
  numbers: encoded([g.pulses, g.pulseDelay, g.recharge, g.energy, g.cooldown, g.pulsesLeft, g.pulseTimer, g.range,
    g.damage, g.muzzleIndex])
};
const ability = a => ({ flags: [a.active, a.auto, a.pend], numbers: encoded([a.timer, a.cooldown, a.acc]) });
const heal = h => ({
  single: h.single, categories: h.cats, types: h.types, excluded: h.excluded,
  numbers: encoded([h.range, h.percent, h.amount, h.interval, h.timer])
});
// A unit the map did not place has no pitch, which the reference reads as 0 wherever it reads one; the port's is 0.
const unit = u => ({
  id: u.id, type: u.type.name, player: u.player.id, unitName: u.unitName, sizeClass: u.sizeClass, armor: u.armor,
  shieldArmor: u.shieldArmor, layer: u.layer, mapIndex: u.mapIndex ?? null,
  flags: [u.dead, u.revealsFiring, u.isFighter, u.isMobile, u.isPad, u.isStation, u.isStructure, u.attackMoveStops,
    u.asteroidDamage, u.underConstruction, u.selectable, u.targetableUnit, u.hpDriven, u.hpDies, u.hasWeapons,
    !!u.modsIncome],
  numbers: encoded([u.x, u.y, u.z, u.heading, u.roll, u.pitch ?? 0, u.speed, u.scale, u.maxSpeed, u.minSpeed,
    u.turnRate, u.bankAngle, u.rollRate, u.accel, u.maxShield, u.shield, u.shieldRate, u.attackRange, u.pop,
    u.baseHealth, u.maxHealth, u.health, u.scanTimer, u.radius, u.hitRadius, u.height, u.revealRange, u.visualRadius,
    u.ringSize, u.ringZ, u.selectScale, u.maxRange, u.engageRange, u.spawnTimer, u.spawnDelay ?? NaN]),
  energy: u.energy && numbers(u.energy),
  hardpoints: u.hardpoints.map(h => hardpoint(h, u.hardpoints)),
  weapons: u.weapons ? u.weapons.map(weapon) : null,
  weaponIndex: u.weaponIndex, weapon: u.weapons ? u.weapons.indexOf(u.weapon) : null,
  income: u.income && {
    skirmish: u.income.skirmish, numbers: encoded([u.income.value, u.income.interval, u.income.timer])
  },
  heals: (u.heals || []).map(heal),
  buildList: u.buildList.map(t => t.name),
  garrison: u.garrison.map(g => ({ type: g.type.name, want: encode(g.want), remaining: encode(g.remaining) })),
  capture: u.capture && numbers({ radius: u.capture.radius, time: u.capture.time, progress: u.capture.progress }),
  abilities: u.abilities.map(ability), passives: (u.passives || []).map(ability), bonus: numbers(u.bonus)
});
const player = p => ({
  id: p.id, team: p.team.id, factionName: p.factionName, human: !!p.human, name: p.name, difficulty: p.difficulty,
  aiPlayerType: p.aiPlayerType, autofire: p.autofire ?? null, spawn: p.spawn ? encoded([p.spawn.x, p.spawn.y]) : null,
  adjust: p.adjust && numbers(p.adjust), stats: numbers(p.stats), techLevel: encode(p.techLevel),
  numbers: encoded([p.credits, p.pop, p.popCap, p.popCapFixed, p.popExtra ?? NaN, p.bounty, p.campaignTech ?? NaN,
    p.creditCap])
});
const team = t => ({
  id: t.id, factionName: t.factionName, players: t.players.map(p => p.id), station: t.station ? t.station.id : null,
  firstStation: t.firstStation ? t.firstStation.id : null, spawnPoints: t.spawnPoints.map(s => encoded([s.x, s.y])),
  upgrades: [...t.upgrades], defeated: t.defeated, bit: t.bit, mapSide: t.mapSide
});
// The setup as the port reads it: its numbers as JSON keeps them, its absent values absent.
const present = object => Object.entries(object).filter(([, value]) => value !== undefined);
const kept = value =>
  typeof value === 'number' ? encode(value)
    : Array.isArray(value) ? value.map(kept)
      : value && typeof value === 'object' ? Object.fromEntries(present(value).map(([key, v]) => [key, kept(v)]))
        : value;

const cases = [];
const tally = { units: 0, hardpoints: 0, weapons: 0, garrisons: 0, heals: 0, stations: 0, refused: 0, spawnedAfter: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const projectiles = Array.from({ length: random.whole(0, 3) }, (_, index) => `Shot${index}`);
  const hardpoints = hardpointFile(projectiles);
  const units = unitFile(projectiles, hardpoints.names);
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/HardPointDataFiles.xml': '<Files><File>HardPoints.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionFile(),
    'Data/XML/Units.xml': units.text,
    'Data/XML/HardPoints.xml': hardpoints.text
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions, db.sfx, db.music]) table.clear();
  await loadGameData();
  const setup = setupOf(units.ships, units.upgrades);
  let answer;
  try {
    const { w, made: after } = setUp(setup);
    answer = { refused: false, made: after, units: w.units.map(unit), players: w.players.map(player),
      neutral: player(w.neutral), teams: w.teams.map(team), incomeModUnits: (w.incomeModUnits || []).map(u => u.id),
      draws: simRandomDraws(), state: simRandomState() };
    tally.units += w.units.length;
    tally.spawnedAfter += after.filter(id => id !== null).length;
    for (const u of w.units) {
      tally.hardpoints += u.hardpoints.length;
      tally.weapons += u.weapons ? u.weapons.length : 0;
      tally.garrisons += u.garrison.length;
      tally.heals += u.heals ? u.heals.length : 0;
    }
    tally.stations += w.teams.filter(t => t.station).length;
  } catch {
    // Where a faction is unknown: the port refuses the setup.
    answer = { refused: true };
    tally.refused++;
  }
  cases.push({ texts, setup: kept(setup), answer });
}

write(given, cases, tally);
