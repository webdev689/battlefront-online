// The random databases and setups of the space world's comparison (`world.mjs`): hardpoint and unit files, factions
// and constants, and what a battle's host sends, with the steps taken once the world is set up. Every value is drawn
// from the stream `useRandom` gives.
let random;
import { tswSetup, tswStep } from './world-tsw.mjs';
import { fieldConstants, fieldStep, fieldsSetup } from './world-fields.mjs';
import { swarmStep } from './world-swarms.mjs';
import { companyTags, constantTags, escortUnits, factionTags, heroTags, riderTags, shipTags, upgradeTags }
  from './world-campaign.mjs';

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
  'Starship_Locomotor', 'HUNT', 'AMBIENT_SFX', 'AMBIENT_SFX', 'CAPTURE_POINT', 'UNIT_AI', 'SPACE_OBSTACLE',
  'STARSHIP_LOCOMOTOR', 'STARSHIP_LOCOMOTOR', 'ION_STUN_EFFECT', 'Ion_Stun_Effect', 'Asteroid_Field_Damage'];
const LAYERS = ['Fighter', 'Frigate', 'Capital', 'SuperCapital', 'frigate | capital', 'Other', '', ' ', 'StaticObject',
  'corvette', 'Capital, StaticObject'];
const CATEGORIES = ['Fighter', 'Bomber', 'Transport', 'Corvette', 'Frigate', 'Capital', 'Super', 'Structure',
  'Other', 'corvette | Capital'];
const KINDS = ['HARD_POINT_WEAPON_LASER', 'hard_point_engine', 'HARD_POINT_SHIELD_GENERATOR',
  'HARD_POINT_ENABLE_SPECIAL_ABILITY', 'HARD_POINT_GRAVITY_WELL', '', 'HARD_POINT_WEAPON_TORPEDO',
  'HARD_POINT_FIGHTER_BAY', 'Hard_Point_Fighter_Bay'];
const MESHES = ['', 'HP_A', 'hp_a ', 'HP_B', ' HP_C'];
const DAMAGE = ['Damage_Laser', 'Damage_Ion', '', 'Damage_Missile'];
const STYLES = ['Skirmish_Automatic', 'skirmish_automatic ', 'Space_Automatic', '', 'Skirmish_Automatics'];
const DEFENSES = ['Point_Defense', 'Flak', ' Flak'];
// Abilities' kinds the port plays out, and those that come with models, which only cases where no unit takes a turn
// or uses one have.
export const PLAYED_KINDS = ['DEPLOY_SQUAD', 'SWAP_WEAPONS', 'TURBO', 'POWER_TO_WEAPONS', 'HUNT', 'DEFEND',
  'SPOILER_LOCK', 'INTERDICT', 'MISSILE_SHIELD', 'STEALTH', 'SENSOR_JAMMING', 'LASER_DEFENSE', 'LURE', 'BLAST',
  'SELF_DESTRUCT', 'FULL_SALVO', 'HARMONIC_BOMB', 'FOW_REVEAL_PING', 'WEAKEN_ENEMY', 'CONCENTRATE_FIRE',
  'CORRUPT_SYSTEMS', 'BUZZ_DROIDS', 'TRACTOR_BEAM', 'LEECH_SHIELDS', 'ION_CANNON_SHOT', 'LUCKY_SHOT', 'AREA_HEAL',
  'BARRAGE', 'CLUSTER_BOMB', 'REPLENISH_WINGMEN'];
const LATER_KINDS = ['SUPER_LASER', 'ENERGY_WEAPON'];
const ABILITY_MODS = ['WEAPON_DELAY_MULTIPLIER', 'FIRE_RATE_MULTIPLIER', 'SHIELD_REGEN_MULTIPLIER',
  'SHIELD_REGEN_INTERVAL_MULTIPLIER', 'ENERGY_REGEN_MULTIPLIER', 'ENERGY_REGEN_INTERVAL_MULTIPLIER', 'SPEED_MULTIPLIER',
  'TAKE_DAMAGE_MULTIPLIER', 'Speed_Multiplier', 'CAUSE_DAMAGE_MULTIPLIER'];
// The abilities units' abilities read more from, by name; the first is on every type where units play abilities.
export const SPECS = ['Spec0', ' spec0 ', 'Spec1'];
// What a swarm a spec makes reads of it: its reach, damage radius and the damages a second it deals and takes.
const SWARM_NUMBERS = ['Chase_Radius', 'Damage_Radius', 'Enemy_Damage_Per_Second', 'Own_Damage_Per_Second'];
const swarmNumber = () =>
  random.chance(0.8) ? random.pick(['0', '40', '300', '1500', '25', '5', '60', '-10']) : numberText();
const SPEC_NUMBERS = ['Activation_Max_Range', 'Damage_Multiplier', 'Charge_Up_Seconds', 'Target_Speed_Decrease_Percent',
  'Shield_Damage_Per_Second', 'Recharge_Time_In_Secs', 'Protection_Radius', 'Target_Damage_Increase_Percent',
  'Duration_In_Seconds', 'Shield_Drain_Per_Second', 'Defense_Duration_In_Secs', 'Duration_In_Secs', 'Number_Of_Bombs',
  'Projectile_Dist_Travelled'];
const WEAKEN_NUMBERS = ['Projectile_Weaken_Enemy_Radius', 'Projectile_Weaken_Enemy_Duration_Seconds',
  'Projectile_Weaken_Enemy_Take_Damage_Increase_Percent', 'Projectile_Weaken_Enemy_Cause_Damage_Reduction_Percent'];
const TAGS = ['SpaceUnit', 'StarBase', 'starbase', 'SpaceStructure', 'UniqueUnit'];
const HARDPOINT_NUMBERS = ['Health', 'Projectile_Damage', 'Fire_Weapon_Delay_Normal'];
// How hardpoints and weapons fire: numbers that let them fire in a few seconds of turns more often than not, and now
// and then odd ones.
const FIRING = [['Fire_Range_Distance', ['400', '800', '1500', '3000']],
  ['Fire_Min_Range_Distance', ['0', '100', '300']],
  ['Fire_Cone_Width', ['30', '90', '180', '360', '0']], ['Fire_Cone_Height', ['20', '90', '180', '0']],
  ['Turret_Rotate_Extent_Degrees', ['30', '90', '180']], ['Fire_Min_Recharge_Seconds', ['0.5', '1', '2', '0']],
  ['Fire_Max_Recharge_Seconds', ['1', '2', '4']], ['Fire_Pulse_Count', ['1', '2', '3']],
  ['Fire_Pulse_Delay_Seconds', ['0', '0.1', '0.3']]];
const WEAPON_FIRING = [['Projectile_Fire_Recharge_Seconds', ['0.5', '1', '2']], ['Projectile_Fire_Pulse_Count',
  ['1', '2', '3']], ['Projectile_Fire_Pulse_Delay_Seconds', ['0', '0.1', '0.3']], ['Projectile_Energy_Per_Shot',
  ['0', '5', '20']], ['Projectile_Max_Flight_Distance', ['500', '2000', '6000']]];
const usual = values => () => (random.chance(0.85) ? random.pick(values) : numberText());
// The names of the special abilities hardpoints enable and units' income modifiers are named by.
const SPECIALS = ['Mod', 'mod', ' Mod', 'Other'];
const HARDPOINT_FLAGS = ['Is_Targetable', 'Is_Destroyable', 'Is_Turret', 'Fires_Forward',
  'Randomize_Between_Fire_Bones', 'Fire_When_In_Normal_Attack_Mode', 'Fire_When_In_Power_To_Weapons_Mode',
  'Requires_Manual_Target_Assignment', 'Allow_Opportunity_Fire_When_Idle', 'Allow_Opportunity_Fire_When_Targeting'];
const UNIT_NUMBERS = ['Layer_Z_Adjust', 'Min_Speed', 'Shield_Points', 'Shield_Refresh_Rate',
  'Energy_Capacity', 'Energy_Refresh_Rate', 'Population_Value',
  'Space_Override_Population_Value', 'Additional_Population_Capacity', 'Space_FOW_Reveal_Range', 'Select_Box_Scale',
  'Select_Box_Z_Adjust', 'Tactical_Health', 'Capture_Point_Radius',
  'Capture_Point_Transition_Time_Seconds', 'Base_Level', 'Projectile_Damage', 'SFXEvent_Ambient_Moving_Min_Delay_Seconds',
  'SFXEvent_Ambient_Moving_Max_Delay_Seconds', 'Targeting_Stickiness_Time_Threshold', 'AI_Combat_Power',
  'Targeting_Fire_Inaccuracy_Fixed_Radius'];
// How ships move and close on targets: numbers that take them somewhere more often than not, and now and then odd
// ones, never enormous for speed, turning and acceleration: the reference's path finder takes ages over a ship that
// crosses the map in a blink.
const MOVING = [['Max_Speed', ['1', '2.5', '4', '8'], ['0', '-1', 'x', '0.02', '20']],
  ['Max_Rate_Of_Turn', ['0.5', '1', '2', '4'], ['0', '-1', 'x', '0.05', '12']],
  ['OverrideAcceleration', ['0.05', '0.2', '1'], ['0', '-1', 'x', '0.005', '5']], ['Bank_Turn_Angle', ['10', '30']],
  ['Max_Rate_Of_Roll', ['1', '3']], ['Targeting_Min_Attack_Distance', ['0', '100', '300']],
  ['Idle_Chase_Range', ['0', '200', '600', '1500']], ['Autonomous_Move_Extension_Vs_Attacker', ['0', '300']],
  ['Targeting_Max_Attack_Distance', ['200', '600', '1200']], ['Strafe_Distance', ['0', '50', '300']],
  ['Turret_Rotate_Extent_Degrees', ['30', '90', '360']], ['Turret_Elevate_Extent_Degrees', ['10', '45', '180']],
  ['Max_Lift', ['1', '3', '6']], ['Max_Thrust', ['0.05', '0.2', '1']], ['Minimum_Follow_Distance', ['0', '30', '150']]];
// How far a squadron goes after what comes near it, and how far out of formation it may fly.
const SQUADRON_RANGES = [['Idle_Chase_Range', ['0', '200', '600', '1500']], ['Guard_Chase_Range', ['0', '300', '900']],
  ['Attack_Move_Response_Range', ['0', '400', '1200']], ['Autonomous_Move_Extension_Vs_Attacker', ['0', '300']],
  ['Squadron_Formation_Error_Tolerance', ['0', '20', '80']]];
// How big units are and where an obstacle stands off a structure, never far: the reference's path finder files what
// stands in ships' way cell by cell, and would take ages over a huge one, or never end where it is far off.
const SIZES = ['Custom_Hard_XExtent', 'Custom_Hard_YExtent', 'Custom_Soft_Footprint_Radius', 'Space_Obstacle_Radius'];
const size = () => random.pick(['0', '40', '150', '400', '-5', 'x', '']);
const scale = () => random.pick(['0', '0.5', '1', '2', '-1', 'x', '']);
const offset = () => random.pick(['0', '30', '-50', '120', 'x', '']);
const UNIT_FLAGS = ['Disregard_Space_Layer_For_Guard_Attack_Move', 'Is_Valid_Target',
  'Should_Be_Destroyed_When_All_Hardpoints_Destroyed', 'Influences_Capture_Point', 'Fires_Forward', 'Keep_Moving_In_Battle', 'Turret_XY_Only'];
const MODS = ['COMBAT_MOD_DEFENSE', 'Combat_Mod_Damage', 'COMBAT_MOD_HEALTH', 'COMBAT_MOD_SHIELD', 'COMBAT_MOD_ENERGY',
  'COMBAT_MOD_SPEED', 'COMBAT_MOD_FIRE_RATE', 'COMBAT_MOD_SIGHT', 'COMBAT_MOD_FIRE_RANGE', 'COMBAT_MOD_NONE'];
const ARMORS = ['Armor_Frigate', 'Armor_Capital', 'Armor_Default', 'Shield_Frigate', 'Shield_Default'];
const PROJECTILE_NUMBERS = ['AI_Combat_Power', 'Projectile_Damage', 'Projectile_Blast_Area_Range',
  'Projectile_Blast_Area_Damage', 'Max_Rate_Of_Turn', 'Projectile_Max_Scan_Range', 'Projectile_Max_Lifetime',
  'Projectile_Rocket_Straight_Distance', 'Projectile_Rocket_Curve_Distance', 'Projectile_Rocket_Curve_Offset'];
// How shots fly: their categories, some padded or of no category, and their speeds, now and then none.
const PROJECTILE_CATEGORIES = ['Missile', 'MISSILE', ' missile ', 'Bomb', 'Rocket', 'Mptl_Rocket', 'Laser', 'Laser',
  'Cluster_Bomb', 'Grenade', 'Default', 'Static_Bomb', 'Light_Saber', 'Other', ''];
const PROJECTILE_FLAGS = ['Explode_When_Reached_Target_Radius', 'Projectile_Does_Shield_Damage',
  'Projectile_Does_Hitpoint_Damage', 'Projectile_Blast_Area_Dropoff', 'Projectile_Ion_Stun_Stack_Duration',
  'Projectile_Instant_Heal_On_Detonation'];
// How shots go off, stun and heal: numbers that reach units more often than not, and now and then odd ones.
const BLASTS = [['Projectile_Blast_Area_Range', ['60', '150', '400']],
  ['Projectile_Blast_Area_Damage', ['20', '80', '0']],
  ['Projectile_Blast_Area_Dropoff_Tiers', ['1', '3', '5']], ['Projectile_Blast_Area_Max_Victims', ['1', '2', '50']],
  ['Projectile_Bomb_Fall_Accel_Rate', ['0', '0.05', '0.5']],
  ['Projectile_Ion_Stun_Radius', ['0', '200']], ['Projectile_Stun_Radius', ['0', '150', '600']],
  ['Projectile_Stun_Duration_Frames', ['0', '30']],
  ['Projectile_Ion_Stun_Speed_Reduction_Percent', ['0.5', '1.5', '-1']],
  ['Projectile_Ion_Stun_Shot_Rate_Reduction_Percent', ['0.25', '0.99', '0']],
  ['Projectile_Instant_Heal_Radius', ['100', '500']], ['Projectile_Instant_Heal_Health_Increase', ['50', '400', '0']]];
const BONUS_FIELDS = ['Health_Bonus_Percentage', 'Damage_Bonus_Percentage', 'Energy_Pool_Bonus_Percentage',
  'Shield_Bonus_Percentage', 'Movement_Speed_Bonus_Percentage', 'Defense_Bonus_Percentage',
  'Ability_Recharge_Bonus_Percentage', 'Fire_Range_Bonus_Percentage', 'Tactical_Build_Time_Bonus_Percentage'];
const BONUS_STYLES = ['', 'Space_Automatic', 'space_automatic ', 'Ground_Automatic', 'Global_Automatic',
  'Combat_Automatic', 'Galactic_Automatic', 'Bogus'];
// The targeting priority sets, each written in every case, as the reference keeps those of earlier cases; the
// properties they rank and exclude by.
const SETS = ['Set0', 'Set1', 'Set2'];
const PROPERTIES = ['Big', 'Small', 'Slow'];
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
    for (const [tag, values] of FIRING) inner += some(0.7, tag, usual(values));
    inner += some(0.6, 'Collision_Mesh', () => random.pick(MESHES));
    inner += some(0.8, 'Fire_Projectile_Type', () => cased(random.pick([...projectiles, 'Missing', ''])));
    inner += some(0.4, 'Fighter_Bay_Flyout_Distance', usual(['0', '100', '400']));
    inner += some(0.3, 'Special_Ability_Name', () => random.pick(SPECIALS));
    // The first more often fired only where a player sets it, for players' commands to set it.
    for (const tag of HARDPOINT_FLAGS) {
      const manual = name === 'HP0' && tag === 'Requires_Manual_Target_Assignment';
      inner += manual ? some(0.6, tag, () => random.pick(['Yes', 'yes', ...WORDS])) : some(0.3, tag, () => random.pick(WORDS));
    }
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Fire_Inaccuracy_Distance', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    inner += some(0.3, 'Fire_Category_Restrictions', () => list(CATEGORIES, 0, 3));
    inner += some(0.4, 'Manual_Hardpoint_Firing_Cooldown_Secs', () => random.pick(['0', '1', '2.5', '0.01', 'x']));
    for (const tag of ['Repair_Cost_Per_Frame', 'Repair_Amount_Per_Frame'])
      inner += some(0.5, tag, () => random.pick(['1', '0', '5', '40', 'x', numberText()]));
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
    modifier += some(0.3, 'Disable_Reinforcement_Vulnerability', () => random.pick(WORDS));
    modifier += some(0.3, 'Apply_To_All_Allies', () => random.pick(WORDS));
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

// The abilities units' abilities read more from: one named as the first always where units play abilities, which
// names the type of the swarms buzz droids make more often than the others, and what those swarms read of it.
function specs(ships, projectiles, played) {
  let inner = '';
  const share = () => (random.chance(0.7) ? random.pick(['0.5', '0.25', '1', '0.75', '2', '0']) : numberText());
  const reach = () => (random.chance(0.7) ? random.pick(['500', '1500', '3000', '0', '200']) : numberText());
  for (let count = random.pick([0, 1, 1, 2]) + (played ? 1 : 0); count > 0; count--) {
    const name = played && count === 1 ? SPECS[0] : random.pick(SPECS);
    let spec = '';
    for (const tag of SPEC_NUMBERS) spec += some(0.3, tag, tag === 'Activation_Max_Range' ? reach : share);
    spec += some(0.3, 'Applicable_Unit_Categories', () => list([...CATEGORIES, 'All'], 0, 3));
    spec += some(0.3, 'Applicable_Unit_Types', () => list(ships, 0, 2));
    spec += some(0.2, 'Excluded_Unit_Types', () => list(ships, 0, 2));
    const made = () => cased(random.pick([...ships, 'Missing']));
    const first = name === SPECS[0] && played;
    spec += some(first ? 0.8 : 0.2, 'Object_Type', made);
    if (random.chance(first ? 0.8 : 0.3)) for (const tag of SWARM_NUMBERS) spec += some(0.8, tag, swarmNumber);
    spec += some(0.3, 'Bomb_Type', () => cased(random.pick([...projectiles, 'Missing'])));
    spec += some(0.3, 'Projectile_Types_Targeted', () => list(PROJECTILE_CATEGORIES.filter(Boolean), 0, 2));
    spec += some(0.1, 'Must_Be_Bought_On_Black_Market', () => random.pick(WORDS));
    inner += `<Unit_Ability_Spec Name="${name}">${spec}</Unit_Ability_Spec>`;
  }
  return inner;
}

// A type's abilities; where units play abilities, only automatic ones the port plays.
function abilities(ships, projectiles, played) {
  let inner = bonuses(ships) + specs(ships, projectiles, played);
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
  for (let count = random.pick([0, 0, 0, 1, 2]); count > 0; count--) {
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

// A type's abilities to use, in every way the reference reads them; where units play them, of the kinds the port
// plays, a corruption always reading its spec, which it needs, and buzz droids mostly; elsewhere, those whose play
// comes with models never fire by themselves. A self-destruction is never on by default: a type whose
// survivors are its own kind would otherwise multiply without end.
function unitAbilities(ships, projectiles, played) {
  let inner = '';
  const kinds = played ? PLAYED_KINDS : [...PLAYED_KINDS, ...LATER_KINDS];
  const seconds = () => (random.chance(0.7) ? random.pick(['5', '10', '0', '2.5', '30', '1']) : numberText());
  for (let count = random.pick([0, 1, 2, 3]); count > 0; count--) {
    const kind = played && random.chance(0.1) ? 'REPLENISH_WINGMEN'
      : played && random.chance(0.15) ? 'BUZZ_DROIDS' : random.pick(kinds);
    let ability = field('Type', () => cased(kind));
    const times = () => random.pick(['0.5', '2', '1.5', '0', '0.05', 'x', '-1', '3']);
    for (let mods = random.pick([0, 1, 1, 2]); mods > 0; mods--)
      ability += `<Mod_Multiplier>${random.pick(ABILITY_MODS)}, ${times()}</Mod_Multiplier>`;
    ability += some(0.1, 'Mod_Flag', () => `ALLOW_TARGET_DIMINISHING_FIREPOWER, ${random.pick(['No', 'Yes', ''])}`);
    ability += some(0.5, 'Expiration_Seconds', seconds);
    if (kind === 'REPLENISH_WINGMEN' && played) ability += field('Recharge_Seconds', () => random.pick(['0.5', '1', '2']));
    else ability += some(0.6, 'Recharge_Seconds', seconds);
    if (kind !== 'SELF_DESTRUCT') ability += some(0.4, 'Active_By_Default', () => random.pick(WORDS));
    // One whose play comes with models never fires by itself, so that no turn plays it.
    if (!LATER_KINDS.includes(kind)) ability += some(0.3, 'Supports_Autofire', () => random.pick(WORDS));
    ability += some(0.1, 'Must_Be_Bought_On_Black_Market', () => random.pick(WORDS));
    const mine = played && (kind === 'CORRUPT_SYSTEMS' || (kind === 'BUZZ_DROIDS' && random.chance(0.7)));
    if (mine) ability += field('GUI_Activated_Ability_Name', () => SPECS[0]);
    else ability += some(0.6, 'GUI_Activated_Ability_Name', () => random.pick([...SPECS, ...DEFENSES]));
    ability += some(0.5, 'Effective_Radius', () => random.pick(['500', '1500', '3000', '0', numberText()]));
    ability += some(0.3, 'Spawned_Object_Type', () => cased(random.pick([...ships, ...projectiles, 'Missing'])));
    ability += some(0.2, 'Disable_Movement', () => random.pick(WORDS));
    ability += some(0.25, 'Projectile_Types_Override', () => random.pick([...projectiles, 'Missing']));
    ability += some(0.15, 'Targeting_Fire_Inaccuracy_Fixed_Radius_Override', () => random.pick(['0', '30', '-5', 'x']));
    ability += some(0.2, 'Bomb_Countdown_Seconds', () => random.pick(['0', '0.5', '1', '-1', 'x']));
    inner += `<Unit_Ability>${ability}</Unit_Ability>`;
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

// A database's unit file: ships (some fighters, which fly as squadrons), stations and pads, a wreck that shots leave,
// projectiles, upgrades, squadrons, a team a squadron flies as, companies and a hero, which units may keep and launch.
// Where units play abilities, every ability is of a kind the port plays. The wreck is unarmed, so that the shots of
// what shots leave cannot leave more without end; and what a ship keeps keeps nothing, nor is made of what does, nor is
// a variant of what does, so that the units a ship sets down cannot set down more without end.
// Special weapons fired from off the map, and objects of a map that they fire from: a type that fires in space now and
// then not, its index and its announcements' place now and then odd, its projectiles now and then missing or none, its
// pulses, the seconds between them and its recharge in every way the reference reads them, the categories it may be
// fired at now and then none, and a priority set and a scatter for its shots; a source now and then of another
// behaviour.
export const SPECIAL_WEAPONS = ['Special0', 'Special1'];
export const WEAPON_SOURCES = ['Source0', 'Source1'];
const BEACONS = ['Beacon0', 'Beacon1'];
export function specialFile(projectileNames) {
  let text = '';
  for (const name of SPECIAL_WEAPONS) {
    let inner = some(0.9, 'Is_Special_Weapon_In_Space', () => random.pick(['Yes', 'Yes', 'Yes', ...WORDS]));
    inner += some(0.7, 'Special_Weapon_Index', () => random.pick(['0', '1', '2', '-1', 'x']));
    inner += some(0.5, 'Special_Weapon_Target_Action_Index', () => random.pick(['0', '1', '3', 'x']));
    inner += some(0.9, 'Projectile_Types', () => list([...projectileNames, ...projectileNames, 'Missing'], 1, 2));
    inner += some(0.7, 'Projectile_Fire_Pulse_Count', () => random.pick(['1', '3', '5', '0', '-2', 'x', '2.5']));
    inner += some(0.6, 'Projectile_Fire_Pulse_Delay_Seconds', () => random.pick(['0', '0.1', '0.4', '1', '-1', 'x']));
    inner += some(0.8, 'Projectile_Fire_Recharge_Seconds',
      () => random.pick(['0.5', '2', '5', '0', '0.05', 'x', '60']));
    inner += some(0.4, 'Special_Weapon_Valid_Targets', () => Array.from({ length: random.whole(0, 3) },
      () => cased(random.pick([...CATEGORIES, '']))).join(random.pick(['|', ' | ', ' |'])));
    inner += some(0.4, 'Targeting_Priority_Set', () => cased(random.pick([...SETS, 'Missing'])));
    inner += some(0.4, 'Targeting_Fire_Inaccuracy_Fixed_Radius', () => random.pick(['0', '10', '50', 'x', '-5']));
    const tag = random.pick(TAGS);
    text += `<${tag} Name="${name}">${inner}</${tag}>`;
  }
  for (const name of WEAPON_SOURCES) {
    const behaviors = random.chance(0.8) ? `${list(BEHAVIORS, 0, 1)}, ${cased('DUMMY_SPECIAL_WEAPON_SOURCE')}`
      : list(BEHAVIORS, 0, 2);
    text += `<SpaceProp Name="${name}"><Behavior>${behaviors}</Behavior></SpaceProp>`;
  }
  // The types factions' beacons are, each lasting its own time or the default.
  for (const name of BEACONS) {
    const lifetime = some(0.7, 'Beacon_Lifetime_In_Secs', () => random.pick(['2', '10', '0.5', '0', '-3', 'x']));
    text += `<SpaceProp Name="${name}">${lifetime}</SpaceProp>`;
  }
  return `<Units>${text}</Units>`;
}

export function unitFile(projectileNames, hardpoints, played) {
  const ship = index => (random.chance(0.15) ? `Ship${index}_Pad` : `Ship${index}`);
  const ships = Array.from({ length: random.whole(2, 6) }, (_, index) => ship(index));
  const upgrades = ['Upgrade0', 'Upgrade1'];
  const squadrons = ['Squadron0', 'Squadron1', 'Squadron2'];
  const companies = ['Company0', 'Company1', 'Escort0'];
  const keeps = ships.map(() => random.chance(0.45)),
    kept = ships.filter((_, index) => !keeps[index]);
  let text = '';
  for (const [index, ship] of ships.entries()) {
    let inner = '';
    const earlier = ships.slice(0, index).filter((_, at) => keeps[index] || !keeps[at]);
    if (earlier.length && random.chance(0.2))
      inner += field('Variant_Of_Existing_Type', () => cased(random.pick(earlier)));
    // Fighters more often among what squadrons are made of, so that squadrons of them meet in dogfights; what
    // squadrons are made of armed more often, now and then with hardpoints alone, so that their fighters fire with
    // their own weapons and with hardpoints.
    const fighter = random.chance(keeps[index] ? 0.2 : 0.5),
      arms = keeps[index] ? 'any' : random.pick(['own', 'own', 'hardpoints', 'any']);
    if (fighter) inner += field('Behavior', () => `${list(BEHAVIORS, 0, 3)}, ${cased('FIGHTER_LOCOMOTOR')}`);
    else inner += some(0.9, 'Behavior', () => list(BEHAVIORS, 0, 4));
    inner += some(0.2, 'SpaceBehavior', () => list(BEHAVIORS, 0, 2));
    for (const tag of UNIT_NUMBERS) inner += some(0.3, tag, numberText);
    for (const [tag, values, odd] of MOVING)
      inner += some(0.75, tag, () => (random.chance(0.85) ? random.pick(values) : odd ? random.pick(odd) : numberText()));
    inner += some(0.3, 'Scale_Factor', scale);
    for (const tag of SIZES) inner += some(0.3, tag, size);
    inner += some(0.2, 'Space_Obstacle_Offset', () => `${offset()}${random.pick([', ', ' ', ','])}${offset()}`);
    inner += some(0.4, 'Space_Layer', () => random.pick(LAYERS));
    // What keeps reinforcements out, and the fields an arrival lane names.
    inner += some(0.15, 'Reinforcement_Prevention_Radius', () => random.pick(['300', '900', '2500', '0', 'x']));
    for (const tag of ['Is_Interdictor', 'Is_Nebula', 'Is_Ion_Storm', 'Is_Asteroid_Field'])
      inner += some(0.08, tag, () => random.pick(WORDS));
    inner += some(0.5, 'CategoryMask', () => list([...CATEGORIES, 'All', 'Hero', 'SpaceHero'], 1, 2));
    inner += some(0.1, 'Unique_Space_Unit', () => cased(random.pick([...kept, 'Missing'])));
    inner += some(0.5, 'Space_Model_Name', () => random.pick(['Ship.alo', '']));
    if (random.chance(0.15)) inner += some(0.8, 'Create_Team', () => random.pick(WORDS)) +
      field('Create_Team_Type', () => cased(random.pick([...squadrons, ` ${squadrons[0]} `, 'Missing'])));
    inner += some(0.3, 'Apply_Special_Ability_To_Self_On_Creation', () => random.pick(WORDS));
    inner += some(0.6, 'SFXEvent_Ambient_Moving', () => random.pick(['Unit_Fly_By', 'Unit_Fly_By', '', ' ']));
    inner += some(0.3, 'Affiliation', () => list([...FACTIONS, 'Nobody'], 0, 2));
    inner += some(0.2, 'Ship_Class', () => cased(random.pick(CATEGORIES)));
    for (const tag of UNIT_FLAGS) inner += some(0.2, tag, () => random.pick(WORDS));
    inner += some(0.3, 'Armor_Type', () => random.pick(['Armor_Frigate', '', 'Armor_Capital']));
    inner += some(0.3, 'Shield_Armor_Type', () => random.pick(['Shield_Frigate', '']));
    inner += some(arms === 'hardpoints' ? 1 : 0.6, 'HardPoints', () => list([...hardpoints, 'HP_Missing'], 1, 4));
    inner += some({ own: 0.95, hardpoints: 0, any: 0.5 }[arms], 'Projectile_Types',
      () => list([...projectileNames, 'Missing'], 1, 3));
    inner += some(0.3, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Targeting_Fire_Inaccuracy', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    inner += some(0.5, 'Targeting_Priority_Set', () => cased(random.pick([...SETS, 'Missing'])));
    inner += some(0.4, 'Property_Flags', () => list(PROPERTIES, 0, 2));
    const types = () => Array.from({ length: random.whole(0, 4) },
      () => cased(random.pick([...ships, ...ships, ...upgrades, ...upgrades, ...squadrons, ...companies])));
    // Most factions' parts, so that builders offer their players something, often.
    const built = () => FACTIONS.filter(() => random.chance(0.7)).map(faction => [cased(faction), ...types()].join(', '))
      .join(', ');
    inner += some(0.6, 'Tactical_Buildable_Objects_Multiplayer', built);
    inner += some(0.4, 'Tactical_Buildable_Objects_Campaign', built);
    inner += buildFields([...ships, ...upgrades]);
    inner += some(0.25, 'Tactical_Buildable_Constructed', () => cased(random.pick([...ships, 'Missing', 'Yes'])));
    inner += some(0.2, 'Next_Level_Base', () => cased(random.pick([...ships, 'Missing'])));
    inner += some(0.15, 'Destroy_When_Child_Dies', () => random.pick(WORDS));
    if (keeps[index] && random.chance(0.6))
      inner += tier('Starting_Spawned_Units_Tech_', [...kept, ...squadrons, ...squadrons, ...companies, 'Missing']);
    if (keeps[index] && random.chance(0.5))
      inner += tier('Reserve_Spawned_Units_Tech_', [...kept, ...squadrons, ...companies]);
    inner += some(0.5, 'Spawned_Squadron_Delay_Seconds', usual(['0', '1', '3', '10']));
    inner += some(0.3, 'Spawned_Squadron_Location_Bones', () => list(['B0', 'B1', 'B2'], 1, 3));
    inner += some(0.4, 'Spawned_Squadron_Location_Flyout_Distances',
      () => Array.from({ length: random.whole(1, 3) }, () => random.pick(['100', '300', '0', 'x', '-50'])).join(', '));
    for (const tag of WEAKEN_NUMBERS) inner += some(0.1, tag, numberText);
    inner += some(0.3, 'Passive_Missile_Shield_Radius', usual(['0', '100', '400']));
    inner += some(0.6, 'Collidable_By_Projectile_Living', () => random.pick(['Yes', 'Yes', 'No', ...WORDS]));
    inner += death(ships) + abilities(ships, projectileNames, played) + unitAbilities(ships, projectileNames, played);
    inner += shipTags();
    const tag = random.pick(TAGS);
    // A station now and then lists first the hardpoint more often fired by hand, for players' commands to set.
    if (tag.toLowerCase() === 'starbase' && random.chance(0.5)) inner = `<HardPoints>HP0</HardPoints>${inner}`;
    text += `<${tag} Name="${ship}">${inner}</${tag}>`;
  }
  text += '<SpaceUnit Name="Wreck"><Tactical_Health>40</Tactical_Health>' +
    '<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>';
  for (const name of projectileNames) {
    let inner = '';
    for (const tag of PROJECTILE_NUMBERS) inner += some(0.4, tag, numberText);
    for (const [tag, values] of WEAPON_FIRING) inner += some(0.6, tag, usual(values));
    inner += some(0.7, 'Projectile_Category', () => random.pick(PROJECTILE_CATEGORIES));
    inner += some(0.6, 'Max_Speed', () => random.pick(['20', '40', '5', '12.5', '0', '-1', 'x']));
    for (const tag of PROJECTILE_FLAGS) inner += some(0.2, tag, () => random.pick(WORDS));
    for (const [tag, values] of BLASTS) inner += some(0.3, tag, usual(values));
    // Ion stuns and late blasts more often than the rest, for they take a shot that strikes or blasts a unit too.
    inner += some(0.4, 'Projectile_Ion_Stun_On_Detonation', () => random.pick(['Yes', 'Yes', ...WORDS]));
    inner += some(0.5, 'Projectile_Ion_Stun_Duration', usual(['0', '1', '4']));
    inner += some(0.5, 'Max_Secs_For_AE_Delayed_Damage', usual(['0', '0.5', '2']));
    const immune = () => cased(random.pick([...FACTIONS, ' Empire ', '']));
    inner += some(0.15, 'Projectile_Blast_Area_Immune_Faction', immune);
    inner += some(0.2, 'Projectile_Instant_Heal_Targets_Category_Mask', () => list(CATEGORIES, 0, 2));
    if (random.chance(0.08))
      inner += some(1, 'Destruction_Survivors', () => `${cased(random.pick(['Wreck', 'Missing']))}, ${positive()}`) +
        field('Maximum_Destruction_Survivor_Count', () => random.pick(['0', '1']));
    inner += some(0.4, 'Damage_Type', () => random.pick(DAMAGE));
    inner += some(0.3, 'Targeting_Fire_Inaccuracy', () => `${cased(random.pick(CATEGORIES))}, ${numberText()}`);
    const internal = ['Damage_Normal', 'DAMAGE_ION', 'Laser', '', 'dAmage_'];
    inner += some(0.4, 'Internal_Damage_Type', () => random.pick(internal));
    inner += some(0.3, 'Projectile_Does_Energy_Damage', () => random.pick(WORDS));
    inner += some(0.3, 'Projectile_Disables_Engines_When_Power_Drained', () => random.pick(WORDS));
    inner += some(0.3, 'Projectile_Disable_Engines_Duration', positive);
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
    // Often one that lets special weapons fire in a skirmish, the first more often.
    inner += some(name === upgrades[0] ? 0.8 : 0.3, random.pick(['Enable_Special_Weapons', 'Is_Skirmish_Tactical_Super_Weapon']),
      () => random.pick(['Yes', 'Yes', 'Yes', ...WORDS]));
    inner += buildFields([...ships, ...upgrades]) + some(0.3, 'Lua_Script', () => random.pick(['Script', ' ', '']));
    inner += upgradeTags(upgrades);
    let offered = bonuses(ships) + incomeMods(ships, 0.5);
    for (let count = random.pick([0, 0, 1, 2]); count > 0; count--)
      offered += random.pick(['<Starbase_Upgrade_Ability/>', '<STARBASE_UPGRADE_ABILITY></STARBASE_UPGRADE_ABILITY>']);
    for (let count = random.pick([0, 0, 1]); count > 0; count--) {
      const share = some(0.8, 'Bounty_Percentage_Amount', () => random.pick(['0.25', '1', '.5']));
      offered += `<Bounty_On_Faction_Ability>${share}${some(0.8, 'Target_Faction_Names', () => list(FACTIONS, 0, 2))}`
        + '</Bounty_On_Faction_Ability>';
    }
    if (offered) inner += `<Abilities SubObjectList="Yes">${offered}</Abilities>`;
    text += `<UpgradeObject Name="${name}">${inner}</UpgradeObject>`;
  }
  text += squadronsOf(ships, kept, squadrons, projectileNames, played) + companiesOf(ships, kept, squadrons, companies);
  return { text: `<Units>${text}</Units>`, ships, upgrades, flown: [...squadrons, ...companies] };
}

// Squadrons of ships that keep nothing, some missing, each slot's height given in every way the reference reads one,
// now and then none; some bombers, some flying as a team, a container or another squadron; and the team. A squadron
// has no categories, so that its bonuses never fit squadrons: the reference has no way to give a squadron a bonus, and
// throws.
function squadronsOf(ships, kept, squadrons, projectiles, played) {
  let text = '';
  const part = () => random.pick(['0', '30', '-40', '60', 'x', '', '15.5']),
    numbered = () => random.pick(['0', '30', '-40', '60', '15.5']);
  for (const name of squadrons) {
    let inner = field('Squadron_Units', () => (random.chance(0.05) ? ' ' : list([...kept, 'Missing'], 1, 4)));
    // A slot's place on the plane is always numbers, its height not always: a squadron whose first fighter stands
    // nowhere has the reference look for ever for an idle cell for it (`idleCell`) once another such squadron idles.
    for (let count = random.pick([0, 0, 1, 2, 3, 4]); count > 0; count--) {
      const parts = [numbered(), numbered(), ...(random.chance() ? [part()] : [])];
      inner += `<Squadron_Offsets>${parts.join(random.pick([', ', ',']))}</Squadron_Offsets>`;
    }
    inner += some(0.3, 'Is_Bomber', () => random.pick(WORDS));
    inner += some(0.4, 'Create_Team_Type', () => cased(random.pick([...ships, 'Team0', ' Team0 ', ...squadrons,
      'Missing'])));
    inner += some(0.3, 'Population_Value', numberText) + some(0.2, 'Space_Override_Population_Value', numberText);
    for (const [tag, values] of SQUADRON_RANGES) inner += some(0.6, tag, () => random.pick([...values, 'x', '-1']));
    inner += abilities(ships, projectiles, played) + unitAbilities(ships, projectiles, played);
    text += `<Squadron Name="${name}">${inner}${buildFields(ships)}</Squadron>`;
  }
  return text + `<SpaceUnit Name="Team0">${abilities(ships, projectiles, played)}` +
    `${unitAbilities(ships, projectiles, played)}</SpaceUnit>`;
}

// Companies of ships that keep nothing, squadrons, a hero that names its own ship, and missing types, some with
// transports, some offering bonuses their units carry.
function companiesOf(ships, kept, squadrons, companies) {
  let text = `<HeroUnit Name="Hero0">${some(0.8, 'Unique_Space_Unit', () => cased(random.pick([...kept, 'Missing'])))}`
    + `${heroTags()}</HeroUnit><HeroUnit Name="Rider0">${riderTags(kept)}</HeroUnit>`;
  for (const name of companies) {
    let inner = name === 'Escort0' ? `<Company_Units>${escortUnits([...kept, 'Hero0', 'Missing'])}</Company_Units>`
      : some(0.95, 'Company_Units', () => list([...kept, ...squadrons, 'Hero0', 'Rider0', 'Missing'], 0, 3));
    inner += some(0.3, 'Company_Transport_Unit', () => list([...kept, ...squadrons, 'Missing'], 1, 2)) + companyTags();
    const offered = bonuses(ships);
    if (offered) inner += `<Abilities SubObjectList="Yes">${offered}</Abilities>`;
    text += `<GroundCompany Name="${name}">${inner}${buildFields(ships)}</GroundCompany>`;
  }
  return text;
}

// The targeting priority sets: ranks of types, categories and properties, some not numbers, and what each excludes.
export function priorityFile(ships) {
  let text = '';
  const rank = () => random.pick(['1', '2', '0', '-1', '5', 'x', '1.5', '-0', 'Infinity']);
  const named = () => cased(random.pick([...ships, ...CATEGORIES, ...PROPERTIES]));
  for (const name of SETS) {
    let inner = some(0.9, 'Attack_Priorities', () =>
      Array.from({ length: random.whole(0, 5) }, () => `${named()}, ${rank()}`).join(random.pick([', ', ' '])));
    inner += some(0.2, 'Unit_Exclusions', () => list(ships, 0, 2));
    inner += some(0.2, 'Category_Exclusions', () => list(CATEGORIES, 0, 2));
    inner += some(0.2, 'Property_Exclusions', () => list(PROPERTIES, 0, 2));
    inner += some(0.3, 'Hard_Point_Priorities', () => list(KINDS.filter(Boolean), 1, 3));
    inner += some(0.2, 'Hard_Point_Exclusions', () => list(KINDS.filter(Boolean), 1, 2));
    text += `<Priority_Set Name="${cased(name)}">${inner}</Priority_Set>`;
  }
  return `<Priority_Sets>${text}</Priority_Sets>`;
}

export function factionFile() {
  let text = '';
  const named = random.chance(0.04) ? FACTIONS : [...FACTIONS, 'Neutral'];
  // The special weapons a skirmish places for its players, by name, now and then padded, missing or of no weapon.
  const weapon = () => random.pick([...SPECIAL_WEAPONS, ...SPECIAL_WEAPONS, ` ${cased(SPECIAL_WEAPONS[0])} `, 'Missing',
    WEAPON_SOURCES[0], '']);
  for (const name of named)
    text += `<Faction Name="${cased(name)}">${some(0.5, 'Space_Tactical_Unit_Cap', numberText)}` +
      `${some(0.9, 'Is_Playable', () => random.pick(['Yes', 'yes', 'true', ' YES ', 'no', '1']))}` +
      `${some(0.6, 'Standalone_Space_Maps_Special_Weapon_A', weapon)}` +
      `${some(0.3, 'Standalone_Space_Maps_Special_Weapon_B', weapon)}` +
      `${some(0.5, 'Benefits_From_Corruption', () => random.pick(WORDS))}` +
      `${some(0.8, 'Multiplayer_Beacon_Type', () => random.pick([...BEACONS, ` ${BEACONS[0]} `, 'Missing', '']))}` +
      `${factionTags()}</Faction>`;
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
  inner += some(0.4, 'BeaconPlaceDelay', () => random.pick(['0', '1000', '5000', '-50', 'x']));
  const share = () => random.pick(['0.25', '0', '0.5', '1', '0.05', 'x', '-0.2']);
  for (const tag of ['Depleted_Shield_Regen_Cap', 'Hull_Vs_Hard_Points_Health_Constraint', 'AI_SpaceThreatDecayStep'])
    inner += some(0.3, tag, share);
  inner += some(0.3, 'EnergyToShieldExchangeRate', () => random.pick(['5', '0', '1', '0.5', 'x']));
  inner += some(0.3, 'Space_Capture_Allowed_Countdown_Seconds', () => random.pick(['30', '0', '5', 'x']));
  inner += some(0.3, 'Depleted_Shield_Damage_Increment', () => random.pick(['0.25', '0.01', '0', '1', numberText()]));
  inner += some(0.3, 'DesiredSpaceFOWCellSize', () => random.pick(['100', '50', '400', '0', 'x', '-100']));
  inner += some(0.3, 'SpaceFOWRegrowTime', () => random.pick(['6', '0', '1', '30', 'x']));
  inner += some(0.3, 'Health_Low_Percent_Threshold', share);
  inner += some(0.3, 'Sensor_Jamming_Time', () => random.pick(['0.5', '0', '3', 'x']));
  inner += some(0.3, 'Space_Elevated_Vulnerability_Duration', () => random.pick(['15', '0', '3', '-1', 'x']));
  inner += some(0.3, 'Space_Elevated_Vulnerability_Factor', () => random.pick(['-3', '-2', '0', '0.5', 'x']));
  inner += constantTags();
  inner += some(0.3, 'Space_Reinforcement_Collision_Check_Distance', () => random.pick(['200', '0', '800', 'x']));
  inner += some(0.3, 'Hardpoint_Recharge_Cutoff_For_Opportunity_Fire', () => random.pick(['3', '0', '1', '10', 'x']));
  inner += some(0.3, 'Auto_Rotate_For_Space_Targeting', () => random.pick(WORDS));
  for (const tag of ['Engines_Disabled_Speed_Modifier', 'TurnInPlaceSlowdownCorvette', 'TurnInPlaceSlowdownFrigate',
    'TurnInPlaceSlowdownCapital', 'Space_Guard_Range'])
    inner += some(0.3, tag, () => random.pick(['0.5', '2', '0', '750', 'x']));
  for (let count = random.whole(0, 4); count > 0; count--)
    inner += field('Damage_To_Armor_Mod', () => `${random.pick(DAMAGE)}, ${random.pick(ARMORS)}, ${numberText()}`);
  inner += some(0.6, 'Multiplayer_Losing_Team_Bonus_Credit_Percentage',
    () => random.pick(['0.1', '0.5', '0.25', '0', 'x', '-0.1']));
  inner += some(0.6, 'Tactical_Overrun_Multiple', () => random.pick(['2', '1.5', '1', '0', '3x', 'x']));
  inner += some(0.8, 'Minimum_Tactical_Overrun_Time_In_Secs', () => random.pick(['0', '0', '1', '5', 'x']));
  const worth = () => `${cased(random.pick(CATEGORIES))}, ${numberText()}, ${cased(random.pick(CATEGORIES))}, 40`;
  inner += some(0.7, 'Default_Bounty_By_Category_MP', worth) + some(0.7, 'Default_Bounty_By_Category_SP', worth);
  inner += fieldConstants();
  return `<GameConstants>${inner}</GameConstants>`;
}

const point = () => ({ x: random.number(-3000, 3000), y: random.number(-3000, 3000) });
const maybe = (chance, make) => (random.chance(chance) ? make() : undefined);
// What building a type reads: its costs, often none of the battle's, its times, its queue, its limits, what it
// requires (types, upgrades and none) and its text's key; whether its builder is its team's and whether its pad goes
// with what stands on it.
const BUILD_LIMITS = ['Build_Limit_Current_Per_Player', 'Build_Limit_Current_For_All_Allies',
  'Build_Limit_Lifetime_Per_Player', 'Build_Limit_Lifetime_For_All_Allies'];
export function buildFields(types) {
  let inner = some(0.5, 'Build_Cost_Credits', usual(['0', '100', '500', '2000']));
  inner += some(0.2, 'Tactical_Build_Cost_Multiplayer', usual(['0', '150', '900']));
  inner += some(0.15, 'Tactical_Build_Cost_Campaign', usual(['0', '300', '1200']));
  inner += some(0.5, 'Tactical_Build_Time_Seconds', usual(['0', '0.5', '2', '5']));
  inner += some(0.3, 'Build_Time_Seconds', usual(['1', '3', '20']));
  inner += some(0.4, 'Tactical_Production_Queue', () => random.pick(['Tactical_Units', 'Tactical_Structures', 'Q2', '']));
  for (const tag of BUILD_LIMITS) inner += some(0.08, tag, usual(['0', '1', '2']));
  inner += some(0.15, 'Tactical_Build_Prerequisites', () => list([...types, 'Missing'], 1, 2));
  inner += some(0.3, 'Text_ID', () => random.pick(['TEXT_UNIT_ONE', 'Text_Two', ' TEXT_THREE ', '']));
  inner += some(0.15, 'Is_Community_Property', () => random.pick(WORDS));
  return inner;
}
const odd = () => random.number(-2, 5000, 0.08, [NaN, 0, -0, Infinity]);

const unitAt = () => random.whole(0, 12);
const kinds = [
  [0.08, () => ({ kill: unitAt() })],
  [0.12, (ships, projectiles, owners, upgrades, flown) => ({ type: random.pick([...ships, ...ships, ...flown]),
    player: random.pick(owners), x: random.number(-3000, 3000), y: 0, heading: random.pick([0, 0, 1.2, -2.5]),
    jump: random.chance(0.4) })],
  // A unit told to launch what it keeps, by its place among those that keep any.
  [0.04, () => ({ deploy: random.whole(0, 5) })],
  [0.19, (ships, projectiles, owners) => ({ hit: unitAt(), amount: random.number(0, 600, 0.05, [NaN, -5, 0, Infinity]),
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
    type: random.pick([...ships, ...upgrades]), ability: random.pick([...BOOSTS, ...SPECS, '']),
    disabled: random.chance(0.6), always: random.chance(0.2) })],
  // An upgrade taking effect; projectiles' mods running out.
  [0.04, (ships, projectiles, owners, upgrades) => ({ upgrade: random.pick(upgrades), player: random.pick(owners) })],
  [0.03, () => ({ expire: true })]
];
// Where units play abilities: their turns, each of a step's length, now and then a long run of short ones; and a unit's
// ability used, on or off, the unit by its place among those with abilities and the ability by its place among the
// unit's, each counted round, or now and then by their places among all with neither counted round, or a squadron's by
// its place among the world's, where it has that one; the ability now and then by a kind's name; at what it is aimed
// at (one of the unit's live enemies by their place among them, where it has that one, else the point), at one of
// those enemies, at a unit, at a squadron, at a point (often by one of the map's objects) or at nothing.
const turn = () => random.chance(0.25)
  ? { turn: random.pick([0.1, 1 / 30]), times: random.whole(20, 80) }
  : { turn: random.pick([1 / 30, 0.25, 0.5, 1, 3]), times: random.whole(1, 12) };
const near = places => {
  if (!places.length || random.chance(0.3)) return { x: random.number(-1500, 1500), y: random.number(-1500, 1500) };
  const place = random.pick(places);
  return { x: place.x + random.number(-250, 250), y: place.y + random.number(-250, 250) };
};
const use = places => ({ use: random.whole(0, Math.max(places.length, 3)), able: random.chance(0.7),
  squad: maybe(0.25, () => random.whole(0, 3)),
  which: random.pick([0, 0, 0, 1, 1, 2, 3]), approach: random.chance(0.35),
  kind: maybe(0.2, () => random.pick([...PLAYED_KINDS, 'NOPE'])), on: random.chance(0.75),
  target: maybe(0.85, () => random.pick([() => ({ enemy: random.whole(0, 2) }), () => near(places),
    () => ({ unit: random.whole(0, Math.max(places.length, 3)) }), () => ({ squad: random.whole(0, 3) }),
    () => ({ fit: random.whole(0, 1), ...near(places) }),
    () => ({ fit: random.whole(0, 1), ...near(places) })])()) });
// An order: its kind, the unit it is on (or now and then the squadron, where there is that one), its point (a move's
// always, as the game gives one; near the map's objects, often, now and then off the map), the way to face and its
// pace; given to a unit (among the first made, mostly the map's), kept with the orders queued or not, and with when it
// sets off, its reach, its place in a formation, whether the hunt gave it, the fields it passes and its group, and
// orders queued.
const ORDERS = ['idle', 'move', 'attackmove', 'attack', 'attack', 'guard'];
const orderOf = places => {
  const kind = random.pick(ORDERS),
    far = () => ({ x: random.number(-5000, 5000), y: random.number(-5000, 5000) });
  return { kind, target: maybe(0.7, unitAt), targetSquad: maybe(0.1, () => random.whole(0, 3)),
    point: maybe(kind.endsWith('move') ? 1 : 0.85, () => (random.chance(0.1) ? far() : near(places))),
    face: maybe(0.3, () => random.number(-4, 4)), pace: maybe(0.15, () => random.pick([0.5, 1, 0, 1.5])) };
};
const ordered = places => ({ order: random.whole(0, Math.max(places.length, 2)), ...orderOf(places),
  keep: random.chance(0.2),
  startAt: maybe(0.15, () => random.pick([0.5, 2, 10])), reach: maybe(0.2, () => random.pick([100, 400, 0, 900])),
  offset: maybe(0.2, () => ({ x: random.number(-300, 300), y: random.number(-300, 300) })),
  meetAt: maybe(0.3, () => random.pick([1, 5, 20])), hunt: maybe(0.15, () => random.chance()),
  through: maybe(0.1, () => random.whole(0, 15)), group: maybe(0.2, () => random.pick([1, 2, 3])),
  queue: maybe(0.25, () => Array.from({ length: random.whole(1, 2) }, () => orderOf(places))) });
// What sight, the scan and ships' movement read, and the unit grid looked through: a unit ordered (often), held from
// opening fire, a team calmed or not, sight worked out, a unit shown by firing on another, a unit's scan outside a
// turn, and what the grid finds about a point (near the map's objects, often), by a test of the units.
const sight = places => random.pick([
  () => ({ scan: unitAt() }),
  () => ({ fired: unitAt(), target: unitAt() }),
  () => ({ sight: true }),
  () => ordered(places),
  () => ordered(places),
  () => ordered(places),
  () => ({ opportunity: unitAt(), held: random.chance(0.6) }),
  () => ({ holdFire: unitAt(), held: random.chance(0.6) }),
  () => ({ calm: random.whole(0, 2), held: random.chance(0.6) }),
  () => ({ sight: true }),
  () => ({ fired: unitAt(), target: unitAt() }),
  () => ({ look: true, ...near(places), z: random.pick([0, 50, -20]), range: random.pick([0, 100, 600, 1500, 5000]),
    accept: random.pick(['all', 'team', 'odd', 'armed']), team: maybe(0.8, () => random.whole(0, 2)),
    from: maybe(0.4, unitAt), seek: random.pick([0, 300, 1000, 3000]),
    second: maybe(0.5, () => ({ ...near(places), range: random.pick([0, 400, 2000]) })) })
])();
// A squadron ordered (often), by its place among the world's; a unit told to launch what it keeps, by its place among
// those that keep any; a squadron held from opening fire or not; a squadron put in the dogfight cell chosen about a
// point (often), set upon there by another squadron, or taken out of its cell; and a live fighter killed, by its place
// among them, for its squadron to bring back; and two squadrons set on each other, for their fighters to pair off.
const duel = (squad, other) => ({ squadOrder: squad, kind: 'attack', targetSquad: other, keep: false });
const squadStep = places => random.pick([
  () => {
    const squad = random.whole(0, 3),
      other = random.whole(0, 3);
    return [duel(squad, other), duel(other, squad)];
  },
  ...Array.from({ length: 4 }, () => () => ({ squadOrder: random.whole(0, 3), ...orderOf(places),
    targetSquad: maybe(0.3, () => random.whole(0, 3)), keep: random.chance(0.2),
    queue: maybe(0.2, () => [orderOf(places)]) })),
  () => ({ deploy: random.whole(0, 5) }),
  () => ({ squadOpportunity: random.whole(0, 3), held: random.chance(0.3) }),
  () => ({ dogJoin: random.whole(0, 3), ...near(places) }),
  () => ({ dogJoin: random.whole(0, 3), ...near(places) }),
  () => ({ dogAnswer: random.whole(0, 3), by: random.whole(0, 3) }),
  () => ({ dogLeave: random.whole(0, 3) }),
  () => ({ lose: random.whole(0, 7) })
])();
// An order given to a group (`orders.js`): its units and squadrons, each by its place among the world's, moved to a
// point (often one of a few, so that wings go the same way), attacking on the way or not, added after moves under way,
// clear of fields, through fields or each at its top speed; moved each to a point of its own, facing a way or none;
// sent at a unit (now and then at a hardpoint of it, which it may lack) or a squadron, now and then many ships at once;
// set to guard a unit, a squadron or a point; or stopped. With turns after, often, for wings to fly, escort, join and
// arrive, and forces to be looked at again.
const group = () => Array.from({ length: random.whole(1, 6) },
  () => (random.chance(0.5) ? { squad: random.whole(0, 3) } : { unit: unitAt() }));
const groupStep = places => {
  const to = () => (random.chance(0.4) ? random.pick([{ x: 600, y: 600 }, { x: -900, y: 200 }]) : near(places)),
    through = () => random.pick([0, 0, 0, 4, 12, 28]);
  const after = () => (random.chance(0.8) ? [{ turn: random.pick([1 / 30, 0.1, 0.5]), times: random.whole(5, 80) }]
    : []),
    attacked = () => (random.chance(0.6) ? { unit: unitAt() } : { squad: random.whole(0, 3) });
  return [random.pick([
    () => ({ groupOrder: 'move', of: group(), ...to(), attackMove: random.chance(0.3), waypoint: random.chance(0.2),
      safe: random.chance(0.3), through: through(), rush: random.chance(0.15) }),
    () => ({ groupOrder: 'move', of: group(), ...to(), attackMove: random.chance(0.3), waypoint: false, safe: false,
      through: 0, rush: false }),
    () => ({ groupOrder: 'placed', of: group().map(o => ({ ...o, ...near(places) })),
      face: maybe(0.5, () => random.number(-4, 4)), attackMove: random.chance(0.3) }),
    () => ({ groupOrder: 'attack', of: group(), target: attacked(), hp: maybe(0.4, () => random.whole(0, 3)),
      through: through() }),
    () => ({ groupOrder: 'attack', of: Array.from({ length: random.whole(2, 12) }, () => ({ unit: unitAt() })),
      target: attacked(), hp: maybe(0.2, () => random.whole(0, 3)), through: through() }),
    () => ({ groupOrder: 'guard', of: group(), target: maybe(0.5, () => random.chance(0.6) ? { unit: unitAt() }
      : { squad: random.whole(0, 3) }), ...near(places), through: through() }),
    () => ({ groupOrder: 'stop', of: group() })
  ])(), ...after()];
};

// A group sent at a target, mostly ships and many at once, for their spots off it to be set out in rings; the target
// moved away now and then, for the forces' spots to be worked out again; with long runs of turns after, for the ships
// to close and the forces to be looked at again.
const attackStep = places => {
  const target = random.chance(0.75) ? { unit: unitAt() } : { squad: random.whole(0, 3) };
  return [{ groupOrder: 'attack', target, hp: maybe(0.3, () => random.whole(0, 3)), through: random.pick([0, 0, 4]),
    of: Array.from({ length: random.whole(1, 12) }, () => (random.chance(0.8) ? { unit: unitAt() }
      : { squad: random.whole(0, 3) })) },
  ...(target.unit !== undefined && random.chance(0.4) ? [{ order: target.unit, kind: 'move', keep: false, point:
    random.chance(0.3) ? { x: random.number(-3000, 3000), y: random.number(-3000, 3000) } : near(places) }] : []),
  { turn: random.pick([1 / 30, 1 / 30, 0.1]), times: random.whole(20, 150) }];
};

// A reinforcement waited on and called in, now and then for another player or of another type, near the map's
// objects (often) and facing a way or none; why one cannot come, of a type or none; a company's bonuses left for a
// type to carry; and jumps held or let go.
const callIn = (ships, owners, flown, places) => {
  const types = [...ships, ...flown],
    player = random.pick(owners),
    type = random.pick(types),
    where = () => (random.chance(0.15) ? { x: random.number(-5000, 5000), y: random.number(-5000, 5000) } : near(places)),
    facing = () => maybe(0.6, () => random.pick([0, 1.5, -2, NaN, random.number(-4, 4)]));
  // Turns after a call-in, now and then, for what came to show and be fired on.
  const after = () => (random.chance(0.5) ? [{ turn: random.pick([1 / 30, 0.1]), times: random.whole(15, 60) }] : []);
  return random.pick([
    () => [{ wait: player, type }, { reinforce: random.chance(0.9) ? player : random.pick(owners),
      type: random.chance(0.9) ? type : random.pick(types), ...where(), heading: facing() }, ...after()],
    () => [{ wait: player, type }, { wait: player, type: random.pick(types) }],
    () => ({ reinforce: player, type, ...where(), heading: facing() }),
    () => ({ cant: player, type: maybe(0.7, () => random.pick(types)), ...where(), heading: facing() }),
    () => ({ carry: player, type, company: random.pick(ships) }),
    () => ({ holdJumps: random.chance(0.4) })
  ])();
};

// Building: a type started, asked about or finished at a unit, for its own player or now and then another; what is
// queued cancelled; a pad raising a type for scripts, checked or not; what was built coming in at its builder; a
// station raised; a pad or a type locked; a pad's holder and a player's credits set; and what may be built where, how
// many are owned and queued and the population queued, asked. Turns after, often, for what is queued and rising to
// finish.
const buildStep = (ships, owners, upgrades, flown) => {
  const types = [...ships, ...upgrades, ...upgrades, ...flown],
    // A type by its name, or often by its place among what the builder offers the player, counted round.
    type = () => (random.chance(0.7) ? { pick: random.whole(0, 5) } : { type: cased(random.pick(types)) }),
    named = () => cased(random.pick(types)),
    player = random.pick(owners),
    other = () => maybe(0.3, () => random.pick(owners));
  const after = () => (random.chance(0.6) ? [{ turn: random.pick([0.5, 1, 3]), times: random.whole(1, 10) }] : []);
  const pay = () => (random.chance(0.6) ? [{ credits: player, amount: random.pick([5000, 100000, 120.5]) }] : []);
  // A builder of the player's, often, by its place among them.
  const builder = () => (random.chance(0.6) ? { among: player } : {});
  return random.pick([
    () => [...pay(), { build: unitAt(), ...builder(), ...type(), player: other() }, ...after()],
    () => [...pay(), { build: unitAt(), ...builder(), ...type(), player: other() },
      { build: unitAt(), ...builder(), ...type() }, ...after()],
    () => [...pay(), { build: unitAt(), among: player, ...type() }, { build: unitAt(), among: player, ...type() },
      { build: unitAt(), among: player, ...type() }, ...after(), ...after()],
    () => {
      const pad = random.whole(0, 3);
      return [{ padOwner: pad, pads: true, player: maybe(0.9, () => random.pick(owners)) }, ...pay(),
        { build: pad, pads: true, ...type(), player: other() }, ...after(), ...after()];
    },
    () => [{ padOwner: random.whole(0, 3), pads: true, player: maybe(0.9, () => random.pick(owners)) },
      { scriptBuild: random.whole(0, 3), pads: true, ...type(), check: random.chance() }, ...after()],
    () => ({ cantBuild: unitAt(), ...builder(), ...type(), player: other() }),
    () => ({ cancel: unitAt(), queue: random.whole(0, 2), index: random.whole(0, 2) }),
    () => [{ scriptBuild: unitAt(), ...(random.chance(0.9) ? type() : {}), check: random.chance() }, ...after()],
    () => ({ complete: unitAt(), ...builder(), ...type(), player: other() }),
    () => ({ arrive: player, type: named(), builder: unitAt() }),
    () => ({ raise: player, at: maybe(0.7, unitAt) }),
    () => ({ lockPad: random.whole(0, 3), pads: true }),
    () => ({ lockTech: player, type: named() }),
    () => ({ credits: player, amount: random.pick([0, 500, 5000, 100000, 120.5]) }),
    () => ({ builders: player }),
    () => ({ options: unitAt(), player }),
    () => ({ owned: player, name: named() }),
    () => ({ queued: player, type: named(), teamWide: random.chance() }),
    () => ({ queuedPop: player })
  ])();
};

// A station's hardpoint worn, by the station's place among the world's stations counted round, and repaired by a
// player the world has (or none of the battle's), with turns after, often, for it to mend.
const repair = owners => [{ repair: random.whole(0, 5), hardpoint: random.whole(0, 4),
  player: random.pick(owners.filter(id => id !== 42)), wear: random.pick([0, 10, 200, 5000]) },
...(random.chance(0.7) ? [{ turn: random.pick([0.1, 0.5, 1]), times: random.whole(1, 20) }] : [])];

// An ability aimed at a unit used on an enemy, closing on it where out of reach: the user by its place among the live
// units, or squadrons, with such an ability, counted round, and the enemy by its place among its live ones; with turns
// after, often, for it to close and use the ability.
const close = () => [{ close: random.whole(0, 5), squad: random.chance(0.3), enemy: random.whole(0, 3) },
  ...(random.chance(0.8) ? [{ turn: random.pick([0.1, 0.5]), times: random.whole(5, 60) }] : [])];

// A special weapon fired, by its place among the world's counted round, at a unit or squadron by its place among the
// world's or at a live unit of another team, no pad, by its place among them counted round, now and then again at
// once; first, often, a ship made for one of the battle's players, so that there is something to fire at, and a team
// given an upgrade that may let it fire in a skirmish; with turns after, often, for its pulses and its charge, and now
// and then a fire after them.
const specialStep = (ships, owners, upgrades) => {
  const fire = () => ({ special: random.whole(0, 3), ...random.pick([() => ({ squad: random.whole(0, 3) }),
    () => ({ target: unitAt() }), () => ({ enemy: random.whole(0, 5) }), () => ({ enemy: random.whole(0, 5) })])() });
  const after = () => (random.chance(0.8) ? [{ turn: random.pick([0.1, 0.5, 1]), times: random.whole(1, 30) }] : []);
  const players = owners.filter(id => id >= 0 && id !== 42);
  return [
    ...(random.chance(0.6) ? [{ player: random.pick(players), type: random.pick(ships), ...point(),
      heading: random.number(-4, 4) }] : []),
    ...(random.chance(0.7) ? [{ grant: random.pick(players), upgrade: random.pick([...upgrades, upgrades[0], 'Missing']) }]
      : []),
    fire(), ...(random.chance(0.25) ? [fire()] : []), ...after(), ...(random.chance(0.4) ? [fire(), ...after()] : [])
  ];
};

// A command a player sends (`commands.js`), by a player the world may lack: units and squadrons by their places among
// the world's, now and then by numbers naming nothing; points near the map's objects, often, now and then not finite
// or off the map; types by name, in any case; and numbers now and then not whole, out of range or not finite. Where
// units take turns, often with turns after, for what was ordered to play out.
const named = () => random.pick([() => ({ unit: unitAt() }), () => ({ own: random.whole(0, 9) }),
  () => ({ own: random.whole(0, 9) }), () => ({ ownSquad: random.whole(0, 3) }), () => ({ enemy: random.whole(0, 9) }),
  () => ({ squad: random.whole(0, 3) }), () => ({ id: random.pick([0, 99999]) })])();
const commandStep = (ships, owners, upgrades, played, places, flown) => {
  const units = () => Array.from({ length: random.whole(0, 6) },
      () => (random.chance(0.6) ? { own: random.whole(0, 9) } : named())),
    aimed = () => random.pick([() => ({ enemy: random.whole(0, 9) }), () => ({ closest: random.whole(0, 3) }), named])(),
    odd = () => random.pick([NaN, Infinity, -Infinity, 1e9, -9000]),
    at = () => (random.chance(0.1) ? { x: odd(), y: random.chance() ? odd() : 0 } : near(places)),
    on = () => random.chance(0.7),
    kind = () => (random.chance(0.6) ? { held: random.whole(0, 20) } : random.pick([...PLAYED_KINDS, 'HUNT', 'NOPE'])),
    type = () => cased(random.pick([...ships, ...flown, ...upgrades, 'Missing', ''])),
    picked = key => () => (random.chance(0.6) ? { [key]: random.whole(0, 20) } : type()),
    whole = values => () => random.pick([...values, -1, 1.5, NaN, undefined]),
    builder = () => random.pick([() => ({ unit: unitAt() }), () => ({ own: random.whole(0, 9) }),
      () => ({ ownBuilder: random.whole(0, 9) }), () => ({ ownBuilder: random.whole(0, 9) }),
      () => ({ id: random.pick([0, 99999]) })])(),
    player = random.pick(owners);
  const cmd = random.pick([
    () => ({ c: 'move', u: units(), ...at(), attack: on(), waypoint: random.chance(0.2), fast: random.chance(0.3) }),
    () => ({ c: 'face', u: units(), h: random.chance(0.9) ? random.number(-10, 10) : odd() }),
    () => ({ c: 'formmove', p: Array.from({ length: random.whole(0, 5) }, () => [named(), ...Object.values(at())]),
      h: random.number(-4, 4), attack: random.chance(0.3) }),
    () => ({ c: 'attack', u: units(), t: aimed(),
      hp: whole([0, 0, 1, 2, 3, undefined, undefined])() }),
    () => ({ c: 'guard', u: units(), t: maybe(0.5, named), ...at() }),
    () => ({ c: 'stop', u: units() }),
    () => ({ c: 'repair', t: random.chance(0.6) ? { station: random.whole(0, 2) } : named(),
      hp: whole([0, 0, 1, 2])() }),
    // Abilities are used only where units play them, as some start only with a spec.
    () => (played ? { c: 'ability', u: units(), kind: kind(), on: on(), t: maybe(0.4, aimed),
      ...(random.chance(0.6) ? at() : {}) } : { c: 'stop', u: units() }),
    () => ({ c: 'auto', u: units(), kind: kind(), on: on() }),
    () => ({ c: 'beacon', ...at(), z: random.pick([0, 0, 30, NaN]) }),
    () => ({ c: 'autofire', on: on() }),
    () => ({ c: 'build', b: builder(), type: picked('offered')(), n: random.pick([undefined, 1, 1, 3, 7, 0, -2, 2.7, 1e10,
      4294967298, NaN]) }),
    () => ({ c: 'cancel', b: builder(), q: random.chance(0.6) ? { queue: random.whole(0, 3) }
      : random.pick([`${player}:Tactical_Units`, `${player}:Q2`, `${random.pick(owners)}:Tactical_Units`, 'none']),
    i: whole([0, 0, 1, 2])(), type: picked('queued')() }),
    () => ({ c: 'reinforce', type: picked('waiting')(), ...at(), h: random.chance(0.8) ? random.number(-4, 4) : odd() }),
    () => ({ c: 'special', t: aimed() }),
    () => ({ c: 'special', t: { closest: random.whole(0, 2) } }),
    () => ({ c: random.pick(['retreat', 'left', 'nothing']) })
  ])();
  // A cancel now and then follows a build at the same builder, so that its queue holds something.
  const built = cmd.c === 'cancel' && random.chance(0.5)
    ? [{ command: player, cmd: { c: 'build', b: cmd.b, type: { offered: random.whole(0, 20) }, n: random.whole(1, 3) } }]
    : [];
  const wear = cmd.c === 'repair' && random.chance(0.6) ? random.pick([10, 200, 5000]) : undefined;
  return [...built, { command: player, cmd, wear }, ...(played && random.chance(0.6) ? [turn()] : [])];
};

// A step taken once the world is set up, its units and squadrons by their places among the world's.
function step(ships, projectiles, owners, upgrades, played, places, flown, tsw) {
  if (random.chance(0.12)) return commandStep(ships, owners, upgrades, played, places, flown);
  if (tsw && random.chance(0.3)) return tswStep(owners);
  if (random.chance(0.1)) return specialStep(ships, owners, upgrades);
  if (random.chance(0.05)) return repair(owners);
  if (played && random.chance(0.06)) return close();
  if (random.chance(0.1)) return callIn(ships, owners, flown, places);
  if (random.chance(0.2)) return buildStep(ships, owners, upgrades, flown);
  if (played && random.chance(0.15)) return squadStep(places);
  if (played && random.chance(0.06)) return fieldStep();
  if (played && random.chance(0.15)) return swarmStep();
  if (played && random.chance(0.12)) return groupStep(places);
  if (played && random.chance(0.08)) return attackStep(places);
  if (played && random.chance(0.12)) return ordered(places);
  if (played && random.chance(0.3)) return turn();
  if (played && random.chance(0.35)) return sight(places);
  if (played && random.chance(0.3)) return use(places);
  let roll = random.next();
  for (const [chance, make] of kinds) {
    if (roll < chance) return make(ships, projectiles, owners, upgrades, flown);
    roll -= chance;
  }
  return { time: 1 };
}

// What a battle's host sends: its teams, players, the map's objects and their owners, and its options.
export function setupOf(ships, upgrades, projectiles, played, flown) {
  const teams = Array.from({ length: random.whole(played ? 2 : 1, 3) }, () => ({
    faction: cased(random.chance(0.03) ? 'Nobody' : random.pick(FACTIONS)),
    mapSide: random.chance(0.2),
    spawnPoints: Array.from({ length: random.whole(0, 2) },
      () => ({ ...point(), heading: maybe(0.7, () => random.pick([random.number(-4, 4), 0, NaN])) })),
    station: null
  }));
  // Where units play abilities, at least two players, on teams in turn, so that units have enemies.
  const ids = [0, 1, 2, 3, 4, 5, 6, 7].sort(() => random.next() - 0.5).slice(0, random.whole(played ? 2 : 1, 4));
  const players = ids.map((id, index) => ({
    id,
    team: played ? index % teams.length : random.whole(0, teams.length - 1),
    human: maybe(0.6, () => random.chance(0.4)),
    credits: maybe(0.7, odd),
    popCap: maybe(0.3, odd),
    name: maybe(0.3, () => random.pick(['', 'Ace', 'Bot'])),
    difficulty: maybe(0.3, () => random.pick(['easy', 'hard'])),
    adjust: maybe(0.3, () => ({ health: random.pick([1, 0.5, 2, 1.25]), shield: random.pick([1, 0.5, 3]),
      damage: random.pick([1, 1.5, 0.5]), credit: random.pick([1, 2, 0.75]), buildSpace: random.pick([1, 0.5, 2, 0]) })),
    aiPlayerType: maybe(0.2, () => 'Easy_AI'),
    campaignTech: maybe(0.2, () => random.pick([1, 2, 3, 5, 0, NaN, 2.5])),
    creditCap: maybe(0.2, () => random.pick([1000, Infinity, NaN, 0])),
    autofire: maybe(0.3, () => random.chance()),
    spawn: maybe(0.2, point),
    upgrades: maybe(0.3, () => Array.from({ length: random.whole(0, 3) }, () => random.pick([...upgrades, 'Missing'])))
  }));
  const owners = [-1, -1, ...ids, ...ids, 42];
  // Near enough to each other, often, to heal and take capture points; now and then close enough for squadrons to
  // meet in dogfights, with more of them squadrons.
  // Now and then crowded, for the dead to be dropped.
  const close = random.chance(0.3),
    spread = close ? 300 : 1500,
    crowd = random.chance(0.06);
  const mapObjects = Array.from({ length: crowd ? random.whole(40, 70) : random.whole(0, 10) }, (_, mapIndex) => ({
    type: cased(random.chance(0.05) ? 'Missing'
      : random.chance(close ? 0.5 : 0.15) ? random.pick(flown) : random.pick(ships)),
    player: random.pick(owners),
    x: random.number(-spread, spread),
    y: random.number(-spread, spread),
    z: random.pick([0, 0, 50, -20]),
    heading: random.number(-4, 4),
    roll: random.pick([0, 0, 0.1]),
    pitch: random.pick([0, -0.2]),
    mapIndex
  }));
  // Now and then a campaign's battle with tactical superweapons, which the map places among its objects.
  const tsw = maybe(0.35, () => tswSetup(teams, ids, mapObjects));
  const fields = fieldsSetup(ships, mapObjects);
  for (const team of teams) if (random.chance(0.5)) team.station = random.whole(0, mapObjects.length);
  // The objects of the map that special weapons may fire from, by type, now and then of no source or none known.
  const sources = maybe(0.6, () => Array.from({ length: random.whole(0, 3) }, () => ({
    type: cased(random.pick([...WEAPON_SOURCES, WEAPON_SOURCES[0], ships[0], 'Missing'])),
    x: random.number(-2000, 2000),
    y: random.number(-2000, 2000),
    z: maybe(0.8, () => random.pick([0, 40, -25]))
  })));
  // Bounties bought first, for some of the cases, so that kills after them pay.
  const bought = [];
  if (random.chance(0.4)) {
    for (const id of ids) bought.push({ bounty: id, type: random.pick(ships) }, { bounty: id, type: random.pick(ships) });
    for (let count = random.whole(1, 4); count > 0; count--) bought.push({ die: unitAt(), attacker: random.pick(ids) });
  }
  const steps = Array.from({ length: random.whole(0, 20) },
    () => step(ships, projectiles, owners, upgrades, played, mapObjects, flown, tsw)).flat();
  const afterwards = [...bought, ...steps];
  return {
    seed: random.whole(0, 4294967295),
    playMin: [-4000, -4000],
    playMax: [4000, 4000],
    fog: random.chance(),
    fogLifted: random.pick([0, 0, 0, 1, 2, 3, -1]),
    autofire: maybe(0.5, () => random.chance()),
    skirmish: random.chance(),
    campaign: random.chance(0.3),
    placeSpecials: random.chance(0.5),
    overrunSides: maybe(0.7, () => Array.from({ length: random.pick([0, 1, 2, 2, 2, 3]) }, () => random.whole(0, 3))),
    rules: maybe(0.3, () => ({ campaign: random.chance(), skirmish: random.chance(), corrupted: random.chance() })),
    teams,
    players,
    mapObjects,
    sources,
    tsw,
    fields,
    afterwards
  };
}
