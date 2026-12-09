// The random databases and setups of the space world's comparison (`world.mjs`): hardpoint and unit files, factions
// and constants, and what a battle's host sends, with the steps taken once the world is set up. Every value is drawn
// from the stream `useRandom` gives.
let random;
export const useRandom = given => {
  random = given;
};

const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const WORDS = ['yes', 'Yes', 'true', 'TRUE', '1', 'no', 'No', 'false', '0', '', 'oui'];
// Numbers as files write them, some not numbers, some past what a double holds, some that overflow once multiplied.
const ODD = ['0', '-0', '1e3', '.5', '5.', '+7', '1e400', '-1e400', '1e306', '-1e306', 'NaN', '', 'abc', '12abc',
  '0x1A', '1,5', ' '];
const BEHAVIORS = ['SELECTABLE', 'REVEAL', 'SIMPLE_SPACE_LOCOMOTOR', 'STARSHIP_LOCOMOTOR', 'BUZZ_DROIDS', 'POWERED',
  'ASTEROID_FIELD_DAMAGE', 'TACTICAL_UNDER_CONSTRUCTION', 'CAPTURE_POINT', 'TACTICAL_BUILD_OBJECTS', 'selectable',
  'Starship_Locomotor', 'HUNT', 'AMBIENT_SFX', 'AMBIENT_SFX', 'CAPTURE_POINT'];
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
// The names of the special abilities hardpoints enable and units' income modifiers are named by.
const SPECIALS = ['Mod', 'mod', ' Mod', 'Other'];
const HARDPOINT_FLAGS = ['Is_Targetable', 'Is_Destroyable', 'Is_Turret', 'Fires_Forward',
  'Randomize_Between_Fire_Bones', 'Fire_When_In_Normal_Attack_Mode', 'Fire_When_In_Power_To_Weapons_Mode'];
const UNIT_NUMBERS = ['Layer_Z_Adjust', 'Scale_Factor', 'Max_Speed', 'Min_Speed', 'Max_Rate_Of_Turn',
  'Bank_Turn_Angle', 'Max_Rate_Of_Roll', 'OverrideAcceleration', 'Shield_Points', 'Shield_Refresh_Rate',
  'Energy_Capacity', 'Energy_Refresh_Rate', 'Targeting_Max_Attack_Distance', 'Population_Value',
  'Space_Override_Population_Value', 'Additional_Population_Capacity', 'Space_FOW_Reveal_Range', 'Select_Box_Scale',
  'Select_Box_Z_Adjust', 'Tactical_Health', 'Spawned_Squadron_Delay_Seconds', 'Capture_Point_Radius',
  'Capture_Point_Transition_Time_Seconds', 'Base_Level', 'Projectile_Damage', 'SFXEvent_Ambient_Moving_Min_Delay_Seconds',
  'SFXEvent_Ambient_Moving_Max_Delay_Seconds'];
const UNIT_FLAGS = ['Disregard_Space_Layer_For_Guard_Attack_Move', 'Collidable_By_Projectile_Living',
  'Is_Valid_Target', 'Should_Be_Destroyed_When_All_Hardpoints_Destroyed', 'Tactical_Buildable_Constructed',
  'Influences_Capture_Point'];
const MODS = ['COMBAT_MOD_DEFENSE', 'Combat_Mod_Damage', 'COMBAT_MOD_HEALTH', 'COMBAT_MOD_SHIELD', 'COMBAT_MOD_ENERGY',
  'COMBAT_MOD_SPEED', 'COMBAT_MOD_FIRE_RATE', 'COMBAT_MOD_SIGHT', 'COMBAT_MOD_FIRE_RANGE', 'COMBAT_MOD_NONE'];
const ARMORS = ['Armor_Frigate', 'Armor_Capital', 'Armor_Default', 'Shield_Frigate', 'Shield_Default'];
const PROJECTILE_NUMBERS = ['Projectile_Max_Flight_Distance', 'Projectile_Energy_Per_Shot',
  'Projectile_Fire_Recharge_Seconds', 'Projectile_Fire_Pulse_Count', 'Projectile_Fire_Pulse_Delay_Seconds'];
const BONUS_FIELDS = ['Health_Bonus_Percentage', 'Damage_Bonus_Percentage', 'Energy_Pool_Bonus_Percentage',
  'Shield_Bonus_Percentage', 'Movement_Speed_Bonus_Percentage', 'Defense_Bonus_Percentage',
  'Ability_Recharge_Bonus_Percentage', 'Fire_Range_Bonus_Percentage', 'Tactical_Build_Time_Bonus_Percentage'];
const BONUS_STYLES = ['', 'Space_Automatic', 'space_automatic ', 'Ground_Automatic', 'Global_Automatic',
  'Combat_Automatic', 'Galactic_Automatic', 'Bogus'];
// The bonuses' names, which story powers switch them by.
export const BOOSTS = ['Boost0', 'Boost1', ' boost0 ', 'Boost2'];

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
export function hardpointFile(projectiles) {
  let text = '';
  const names = Array.from({ length: random.whole(1, 5) }, (_, index) => `HP${index}`);
  for (const name of names) {
    let inner = some(0.9, 'Type', () => random.pick(KINDS));
    if (random.chance(0.2)) inner += field('Variant_Of_Existing_Type', () => random.pick(names));
    for (const tag of HARDPOINT_NUMBERS) inner += some(0.4, tag, positive);
    inner += some(0.6, 'Collision_Mesh', () => random.pick(MESHES));
    inner += some(0.6, 'Fire_Projectile_Type', () => cased(random.pick([...projectiles, 'Missing', ''])));
    inner += some(0.3, 'Special_Ability_Name', () => random.pick(SPECIALS));
    for (const tag of HARDPOINT_FLAGS) inner += some(0.3, tag, () => random.pick(WORDS));
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Fire_Inaccuracy_Distance', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    inner += some(0.3, 'Fire_Category_Restrictions', () => list(CATEGORIES, 0, 3));
    text += `<HardPoint Name="${name}">${inner}</HardPoint>`;
  }
  return { text: `<HardPoints>${text}</HardPoints>`, names };
}

// The bonuses a type offers the units around it, in every way the reference reads them.
function bonuses(ships) {
  let inner = '';
  const shares = ['0.1', '0.25', '-0.2', '0.5', '1', '-0.5', '2', '-1'];
  const percent = () => (random.chance(0.8) ? random.pick(shares) : numberText());
  const category = () => random.pick(['0', '1', '2', '1.5', 'x', '-1']);
  for (let count = random.pick([0, 0, 1, 1, 2, 3]); count > 0; count--) {
    let bonus = '';
    for (const tag of BONUS_FIELDS) bonus += some(0.25, tag, percent);
    bonus += some(0.5, 'Stacking_Category', category) + some(0.6, 'Activation_Style', () => random.pick(BONUS_STYLES));
    bonus += some(0.3, 'Initially_Enabled', () => random.pick(WORDS));
    bonus += some(0.4, 'Applicable_Unit_Types', () => list(ships, 0, 2));
    bonus += some(0.7, 'Applicable_Unit_Categories', () => list([...CATEGORIES, 'All'], 0, 3));
    bonus += some(0.2, 'Excluded_Unit_Types', () => list(ships, 0, 2));
    bonus += some(0.2, 'Excluded_Unit_Categories', () => list(CATEGORIES, 0, 2));
    bonus += some(0.3, 'Specific_Faction', () => cased(random.pick([...FACTIONS, 'Nobody'])));
    const name = random.chance(0.9) ? ` Name="${random.pick(BOOSTS)}"` : '';
    inner += `<Combat_Bonus_Ability${name}>${bonus}</Combat_Bonus_Ability>`;
  }
  for (let count = random.pick([0, 0, 0, 1]); count > 0; count--) {
    const sight = () => random.pick(['1.5', '2', '1', '0', '-1', '0.5', 'x']);
    let modifier = some(0.9, 'FOW_Reveal_Range_Multiplier', sight) + some(0.4, 'Stacking_Category', category);
    modifier += some(0.4, 'Activation_Style', () => random.pick(BONUS_STYLES));
    modifier += some(0.2, 'Initially_Enabled', () => random.pick(WORDS));
    modifier += some(0.2, 'Reverse_Application_Logic', () => random.pick(WORDS));
    inner += `<Battlefield_Modifier_Ability Name="Field">${modifier}</Battlefield_Modifier_Ability>`;
  }
  return inner;
}

// What a unit or upgrade does to its side's income, for earners of the types it names.
function incomeMods(ships, chance) {
  let inner = '';
  const many = () => random.pick(['2', '0.5', '1', '1.5', '0', '-1', 'x']);
  const stack = () => random.pick(['', 'A', 'B', ' a ']);
  for (let count = random.chance(chance) ? random.whole(1, 3) : 0; count > 0; count--) {
    let modifier = some(0.7, 'Income_Multiplier', many) + some(0.5, 'Income_Additive_Value', numberText);
    modifier += some(0.4, 'Interval_Multiplier', many) + some(0.6, 'Stacking_Category', stack);
    modifier += some(0.8, 'Target_Stream_Source', () => random.chance(0.8) ? cased(random.pick(ships))
      : list(ships, 0, 2));
    for (const tag of ['Initially_Enabled', 'Affects_All_Allied_Sources', 'Reverse_Application_Logic'])
      modifier += some(0.5, tag, () => random.pick(WORDS));
    const name = random.chance(0.9) ? ` Name="${random.pick(SPECIALS)}"` : '';
    inner += `<Income_Stream_Mod_Ability${name}>${modifier}</Income_Stream_Mod_Ability>`;
  }
  return inner;
}

// A type's abilities; none that are in play where the case is quiet.
function abilities(ships, quiet) {
  let inner = bonuses(ships);
  if (random.chance(0.3)) {
    const income = some(0.7, 'Base_Income_Value', numberText) + some(0.5, 'Base_Interval_In_Secs', positive);
    const style = some(0.6, 'Activation_Style', () => random.pick(STYLES));
    inner += `<Income_Stream_Ability>${income}${style}</Income_Stream_Ability>`;
  }
  inner += incomeMods(ships, 0.2);
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    let heal = '';
    const reach = () => (random.chance(0.6) ? String(random.whole(100, 3000)) : numberText());
    heal += some(0.6, 'Heal_Range', reach);
    for (const tag of ['Heal_Percent', 'Heal_Amount', 'Heal_Interval_In_Secs'])
      heal += some(0.5, tag, () => (random.chance(0.5) ? random.pick(['0.1', '0.5', '25', '1']) : numberText()));
    heal += some(0.4, 'Single_Target_Heal', () => random.pick(['No', 'false', 'FALSE', 'Yes', '', 'nope']));
    heal += some(0.4, 'Applicable_Unit_Categories', () => list([...CATEGORIES, 'All', 'Hero'], 0, 3));
    heal += some(0.4, 'Applicable_Unit_Types', () => list(ships, 0, 3));
    heal += some(0.3, 'Excluded_Unit_Types', () => list(ships, 0, 2));
    inner += `<Force_Healing_Ability>${heal}</Force_Healing_Ability>`;
  }
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    let swap = some(0.5, 'Weapon_Index', numberText) + some(0.4, 'Initially_Enabled', () => random.pick(WORDS));
    swap += some(0.3, 'Must_Be_Bought_On_Black_Market', () => random.pick(WORDS));
    inner += `<Permanent_Weapon_Swap_Ability Name="Swap${count}">${swap}</Permanent_Weapon_Swap_Ability>`;
  }
  for (let count = quiet ? 0 : random.pick([0, 0, 0, 1, 2]); count > 0; count--) {
    const defense = some(0.8, 'Activation_Style', () => random.pick(STYLES))
      + some(0.3, 'Initially_Enabled', () => random.pick(WORDS));
    inner += `<Laser_Defense_Ability Name="${random.pick(DEFENSES)}">${defense}</Laser_Defense_Ability>`;
  }
  for (let count = random.pick([0, 0, 0, 1, 2]); count > 0; count--) {
    let bounty = some(0.8, 'Bounty_Percentage_Amount', () => (random.chance(0.6) ? random.pick(['0.25', '1', '.5']) : numberText()));
    bounty += some(0.8, 'Target_Faction_Names', () => list([...FACTIONS, 'Nobody', 'Neutral'], 0, 3));
    bounty += some(0.4, 'Stacking_Category', () => random.pick(['0', '1', '2', 'x']));
    bounty += some(0.3, 'Apply_To_All_Allies', () => random.pick(WORDS));
    inner += `<Bounty_On_Faction_Ability>${bounty}</Bounty_On_Faction_Ability>`;
  }
  return inner ? `<Abilities SubObjectList="Yes">${inner}</Abilities>` : '';
}

function unitAbilities(quiet) {
  if (quiet) return '';
  let inner = '';
  for (let count = random.pick([0, 0, 1, 2]); count > 0; count--) {
    const kind = field('Type', () => random.pick(ABILITY_KINDS));
    const flags = some(0.5, 'Supports_Autofire', () => random.pick(WORDS))
      + some(0.3, 'GUI_Activated_Ability_Name', () => random.pick(DEFENSES));
    inner += `<Unit_Ability>${kind}${flags}${some(0.5, 'Active_By_Default', () => random.pick(WORDS))}</Unit_Ability>`;
  }
  return inner ? `<Unit_Abilities_Data SubObjectList="Yes">${inner}</Unit_Abilities_Data>` : '';
}

// What a unit leaves as it dies: its wreck's type, whether it spins away, survivors, when it comes back, its worth.
function death(ships) {
  const pairs = (kinds, other) =>
    Array.from({ length: random.whole(1, 3) }, () => `${cased(random.pick(kinds))}, ${other()}`).join(', ');
  const named = () => cased(random.pick([...ships, 'Missing']));
  let inner = some(0.2, 'Death_Clone', () => pairs(['Damage_Normal', 'Damage_Ion'], named));
  inner += some(0.2, 'Spin_Away_On_Death', () => random.pick(WORDS));
  inner += some(0.2, 'Spin_Away_On_Death_Chance', numberText);
  inner += some(0.3, 'Tactical_Respawn_Time_In_Secs', positive);
  inner += some(0.2, 'Destruction_Survivors', () => pairs([...ships, 'Missing'], numberText));
  inner += some(0.2, 'Minimum_Destruction_Survivor_Count', () => random.pick(['0', '1', '2', 'x']));
  inner += some(0.2, 'Maximum_Destruction_Survivor_Count', () => random.pick(['0', '1', '3', '']));
  return inner + some(0.35, 'Override_Bounty_MP', positive) + some(0.35, 'Override_Bounty_SP', positive);
}

const tier = (prefix, names) => {
  const level = random.whole(0, 3);
  const row = () => `${cased(random.pick(names))}, ${random.pick(['1', '2', '-1', '0', 'x', '3'])}`;
  const rows = Array.from({ length: random.whole(1, 3) }, row);
  return field(`${prefix}${level}`, () => rows.join(', '));
};

// A database's unit file: ships, stations and pads, projectiles, upgrades, and squadrons a station may keep. Where
// the case is quiet, no type has abilities in play.
export function unitFile(projectileNames, hardpoints, quiet) {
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
    inner += some(0.5, 'CategoryMask', () => list([...CATEGORIES, 'All', 'Hero', 'SpaceHero'], 1, 2));
    inner += some(0.1, 'Unique_Space_Unit', () => cased(random.pick(ships)));
    inner += some(0.3, 'Apply_Special_Ability_To_Self_On_Creation', () => random.pick(WORDS));
    inner += some(0.6, 'SFXEvent_Ambient_Moving', () => random.pick(['Unit_Fly_By', 'Unit_Fly_By', '', ' ']));
    inner += some(0.3, 'Affiliation', () => list([...FACTIONS, 'Nobody'], 0, 2));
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
    inner += death(ships) + abilities(ships, quiet) + unitAbilities(quiet);
    const tag = random.pick(TAGS);
    text += `<${tag} Name="${ship}">${inner}</${tag}>`;
  }
  for (const name of projectileNames) {
    let inner = '';
    for (const tag of PROJECTILE_NUMBERS) inner += some(0.4, tag, numberText);
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Targeting_Fire_Inaccuracy', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    const internal = ['Damage_Normal', 'DAMAGE_ION', 'Laser', '', 'dAmage_'];
    inner += some(0.4, 'Internal_Damage_Type', () => random.pick(internal));
    inner += some(0.3, 'Projectile_Does_Energy_Damage', () => random.pick(WORDS));
    if (random.chance(0.4)) {
      inner += field('Projectile_Combat_Mod', () => random.pick(MODS));
      inner += some(0.8, 'Projectile_Combat_Mod_Value', () => random.pick(['0.5', '-0.25', '1', '0', 'x', '-2']));
      inner += some(0.8, 'Projectile_Combat_Mod_Duration', positive);
      inner += some(0.3, 'Projectile_Combat_Mod_Category_Mask', () => list(CATEGORIES, 1, 2));
    }
    text += `<Projectile Name="${name}">${inner}</Projectile>`;
  }
  for (const name of upgrades) {
    let inner = some(0.7, 'Tactical_Build_Increments_Tech_Level', () => random.pick(WORDS));
    inner += some(0.5, 'CategoryMask', () => list([...CATEGORIES, 'All'], 1, 2));
    let offered = bonuses(ships) + incomeMods(ships, 0.5);
    for (let count = random.pick([0, 0, 1]); count > 0; count--) {
      const share = some(0.8, 'Bounty_Percentage_Amount', () => random.pick(['0.25', '1', '.5']));
      offered += `<Bounty_On_Faction_Ability>${share}${some(0.8, 'Target_Faction_Names', () => list(FACTIONS, 0, 2))}`
        + '</Bounty_On_Faction_Ability>';
    }
    if (offered) inner += `<Abilities SubObjectList="Yes">${offered}</Abilities>`;
    text += `<UpgradeObject Name="${name}">${inner}</UpgradeObject>`;
  }
  for (const name of squadrons)
    text += `<Squadron Name="${name}"><Squadron_Units>${ships[0]}</Squadron_Units></Squadron>`;
  return { text: `<Units>${text}</Units>`, ships, upgrades };
}

export function factionFile() {
  let text = '';
  const named = random.chance(0.04) ? FACTIONS : [...FACTIONS, 'Neutral'];
  for (const name of named)
    text += `<Faction Name="${cased(name)}">${some(0.5, 'Space_Tactical_Unit_Cap', numberText)}</Faction>`;
  return `<Factions>${text}</Factions>`;
}

export function constantsFile() {
  let inner = '';
  const tags = ['Object_Max_Health_Multiplier_Space', 'Object_Max_Speed_Multiplier_Space',
    'ShieldRechargeIntervalInSecs', 'EnergyRechargeIntervalInSecs'];
  // Now and then a multiplier of 0, which makes an overflowing number not a number.
  const multiplier = () => (random.chance(0.3) ? random.pick(['0', '1', '0.5']) : numberText());
  for (const tag of tags) inner += some(0.3, tag, multiplier);
  const pair = () => `${random.pick(['0', '0.5', '1', '2', '5', 'x'])}, ${random.pick(['1', '0.5', '0.25', '0', '2'])}`;
  inner += some(0.5, 'Diminishing_Firepower', () => Array.from({ length: random.whole(1, 4) }, pair).join(', '));
  inner += some(0.3, 'Depleted_Shield_Disable_Time', numberText);
  const share = () => random.pick(['0.25', '0', '0.5', '1', '0.05', 'x', '-0.2']);
  for (const tag of ['Depleted_Shield_Regen_Cap', 'Hull_Vs_Hard_Points_Health_Constraint', 'AI_SpaceThreatDecayStep'])
    inner += some(0.3, tag, share);
  inner += some(0.3, 'EnergyToShieldExchangeRate', () => random.pick(['5', '0', '1', '0.5', 'x']));
  inner += some(0.3, 'Space_Capture_Allowed_Countdown_Seconds', () => random.pick(['30', '0', '5', 'x']));
  inner += some(0.3, 'Depleted_Shield_Damage_Increment', () => random.pick(['0.25', '0.01', '0', '1', numberText()]));
  for (let count = random.whole(0, 4); count > 0; count--)
    inner += field('Damage_To_Armor_Mod', () => `${random.pick(DAMAGE)}, ${random.pick(ARMORS)}, ${numberText()}`);
  const worth = () => `${cased(random.pick(CATEGORIES))}, ${numberText()}, ${cased(random.pick(CATEGORIES))}, 40`;
  inner += some(0.7, 'Default_Bounty_By_Category_MP', worth) + some(0.7, 'Default_Bounty_By_Category_SP', worth);
  return `<GameConstants>${inner}</GameConstants>`;
}

const point = () => ({ x: random.number(-3000, 3000), y: random.number(-3000, 3000) });
const maybe = (chance, make) => (random.chance(chance) ? make() : undefined);
const odd = () => random.number(-2, 5000, 0.08, [NaN, 0, -0, Infinity]);

const unitAt = () => random.whole(0, 12);
const kinds = [
  [0.08, () => ({ kill: unitAt() })],
  [0.12, (ships, projectiles, owners) => ({ type: random.pick(ships), player: random.pick(owners),
    x: random.number(-3000, 3000), y: 0, heading: 0 })],
  [0.23, (ships, projectiles, owners) => ({ hit: unitAt(), amount: random.number(0, 600, 0.05, [NaN, -5, 0, Infinity]),
    damageType: random.pick([...DAMAGE, 'Damage_Normal']), hp: maybe(0.4, () => [unitAt(), random.whole(0, 4)]),
    attacker: maybe(0.7, () => random.pick(owners)), from: maybe(0.6, unitAt),
    proj: maybe(0.5, () => random.pick([...projectiles, 'Missing'])), shields: maybe(0.2, () => random.chance(0.3)),
    hull: maybe(0.1, () => random.chance(0.3)), script: maybe(0.1, () => random.chance()) })],
  [0.08, (ships, projectiles, owners) => ({ die: unitAt(), attacker: maybe(0.85, () => random.pick(owners)) })],
  [0.1, () => ({ time: random.pick([0.5, 3, 7, 31, 120]) })],
  [0.05, () => ({ respawn: true })],
  [0.06, (ships, projectiles, owners) => ({ bounty: random.pick(owners), type: random.pick(ships) })],
  [0.03, () => ({ flags: unitAt(), invulnerable: random.chance(0.3), limbo: random.chance(0.1),
    cannotDie: random.chance(0.3) })],
  [0.02, () => ({ bountyOff: random.chance(0.5) })],
  // A type's bonuses offered, held by a unit or none, as an upgrade's or carried; the step's turn for bonuses; a
  // story power switched, and the type's bonuses given again where it changed or always.
  [0.06, (ships, projectiles, owners, upgrades) => ({ offer: random.pick([...ships, ...upgrades]),
    owner: random.pick(owners), host: maybe(0.6, unitAt), alias: random.chance(0.4), carried: random.chance(0.3) })],
  [0.06, () => ({ tick: true })],
  [0.04, (ships, projectiles, owners, upgrades) => ({ power: cased(random.pick([...FACTIONS, ''])),
    type: random.pick([...ships, ...upgrades]), ability: random.pick([...BOOSTS, '']), disabled: random.chance(0.6),
    always: random.chance(0.2) })],
  // An upgrade taking effect; projectiles' mods running out.
  [0.04, (ships, projectiles, owners, upgrades) => ({ upgrade: random.pick(upgrades), player: random.pick(owners) })],
  [0.03, () => ({ expire: true })]
];
// Turns of the units, each of a step's length, only where the case is quiet.
const turn = () => ({ turn: random.pick([1 / 30, 0.25, 0.5, 1, 3]), times: random.whole(1, 12) });
// A step taken once the world is set up, its units by their places among the world's.
function step(ships, projectiles, owners, upgrades, quiet) {
  if (quiet && random.chance(0.3)) return turn();
  let roll = random.next();
  for (const [chance, make] of kinds) {
    if (roll < chance) return make(ships, projectiles, owners, upgrades);
    roll -= chance;
  }
  return { time: 1 };
}

// What a battle's host sends: its teams, players, the map's objects and their owners, and its options.
export function setupOf(ships, upgrades, projectiles, quiet) {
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
    adjust: maybe(0.3, () => ({ health: random.pick([1, 0.5, 2, 1.25]), shield: random.pick([1, 0.5, 3]),
      damage: random.pick([1, 1.5, 0.5]), credit: random.pick([1, 2, 0.75]), buildSpace: 1 })),
    aiPlayerType: maybe(0.2, () => 'Easy_AI'),
    campaignTech: maybe(0.2, () => random.pick([1, 2, 3, 5, 0, NaN, 2.5])),
    creditCap: maybe(0.2, () => random.pick([1000, Infinity, NaN, 0])),
    autofire: maybe(0.3, () => random.chance()),
    spawn: maybe(0.2, point),
    upgrades: maybe(0.3, () => Array.from({ length: random.whole(0, 3) }, () => random.pick([...upgrades, 'Missing'])))
  }));
  const owners = [-1, -1, ...ids, ...ids, 42];
  // Near enough to each other, often, to heal and take capture points.
  const mapObjects = Array.from({ length: random.whole(0, 10) }, (_, mapIndex) => ({
    type: cased(random.chance(0.05) ? 'Missing' : random.pick(ships)),
    player: random.pick(owners),
    x: random.number(-1500, 1500),
    y: random.number(-1500, 1500),
    z: random.pick([0, 0, 50, -20]),
    heading: random.number(-4, 4),
    roll: random.pick([0, 0, 0.1]),
    pitch: random.pick([0, -0.2]),
    mapIndex
  }));
  for (const team of teams) if (random.chance(0.5)) team.station = random.whole(0, mapObjects.length);
  // Bounties bought first, for some of the cases, so that kills after them pay.
  const bought = [];
  if (random.chance(0.4)) {
    for (const id of ids) bought.push({ bounty: id, type: random.pick(ships) }, { bounty: id, type: random.pick(ships) });
    for (let count = random.whole(1, 4); count > 0; count--) bought.push({ die: unitAt(), attacker: random.pick(ids) });
  }
  const steps = Array.from({ length: random.whole(0, 20) }, () => step(ships, projectiles, owners, upgrades, quiet));
  const afterwards = [...bought, ...steps];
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
