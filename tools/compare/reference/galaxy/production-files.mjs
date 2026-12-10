// The random databases and galaxies of production's comparison (`production.mjs`). Every value is drawn from the
// stream `useRandom` gives.
let random;
export const useRandom = given => {
  random = given;
};

export const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
export const PLANETS = 4;
export const TYPES = ['Ship', 'Fighters', 'Troops', 'Mine', 'Factory', 'Platform', 'Station1', 'Station2', 'Tech',
  'Hero', 'Locked', 'Transport'];
const KINDS = { Ship: 'DUMMY_STARSHIP', Fighters: 'DUMMY_SPACE_FIGHTER_SQUADRON', Troops: 'DUMMY_GROUND_COMPANY',
  Mine: 'DUMMY_GROUND_STRUCTURE', Factory: 'DUMMY_GROUND_STRUCTURE', Platform: 'DUMMY_ORBITAL_STRUCTURE',
  Station1: 'DUMMY_STAR_BASE', Station2: 'DUMMY_STAR_BASE', Tech: 'SELECTABLE', Hero: 'DUMMY_STARSHIP, FLEET',
  Locked: 'DUMMY_GROUND_COMPANY', Transport: 'DUMMY_STARSHIP' };
const CATEGORIES = ['Fighter', 'Capital', 'Infantry', 'Structure'];
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', 'false', ''];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) =>
  random.chance(chance) ? element(tag, typeof values === 'function' ? values() : random.pick(values)) : '';
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const some = (list, chance) => list.filter(() => random.chance(chance));
const words = list => list.join(random.pick([', ', ' ', '|', ',']));

function productionAbility() {
  const price = random.chance(0.5);
  const tag = cased(price ? 'Reduce_Production_Price_Ability' : 'Reduce_Production_Time_Ability');
  return `<${tag}>${maybe('Galaxy_Wide', ['yes', 'True', 'no', 'yesno', 'untrue'], 0.5)}` +
    `${maybe('Stacking_Category', ['0', '1', '2'], 0.6)}` +
    `${maybe(price ? 'Price_Reduction_Percentage' : 'Time_Reduction_Percentage', ['0.1', '0.25', '0.5', '0.9', '1.2'], 0.9)}` +
    `${maybe('Applicable_Unit_Types', [words(some(TYPES, 0.3).map(cased)), ' Ship ', ''], 0.5)}` +
    `${maybe('Applicable_Unit_Categories', [words(some([...CATEGORIES, 'All'], 0.4).map(cased))], 0.6)}` +
    `${maybe('Excluded_Unit_Types', [words(some(TYPES, 0.2))], 0.3)}${maybe('Excluded_Unit_Categories', [words(some(CATEGORIES, 0.3))], 0.3)}</${tag}>`;
}

export function unitsFile() {
  const parts = [];
  for (let index = 0; index < PLANETS; index++)
    parts.push(`<Planet Name="P${index}">${maybe('Planet_Restricted_Unit_Types', ['Troops', 'Hero, Ship', 'troops'], 0.2)}` +
      `${maybe('Planet_Restricted_Unit_Categories', ['Infantry', 'capital'], 0.2)}${maybe('Max_Space_Base', ['5', '2', '0', '1'], 0.4)}` +
      `${maybe('Special_Structures_Land', ['3', '1', '0'], 0.4)}${maybe('Special_Structures_Space', ['5', '1', '0'], 0.4)}` +
      `${maybe('Squadron_Units', ['Troops', 'Hero', 'Ship, Troops'], 0.3)}` +
      `${random.chance(0.4) ? element('Abilities', productionAbility() + (random.chance(0.3) ? '<Reduce_Technology_Price_Ability><Price_Reduction_Percentage>0.25</Price_Reduction_Percentage></Reduce_Technology_Price_Ability>' : '')) : ''}</Planet>`);
  for (const name of TYPES) {
    const station = name.startsWith('Station');
    const behaviour = name === 'Factory' && random.chance(0.2) ? 'DUMMY_GROUND_BASE, DUMMY_GROUND_STRUCTURE' : KINDS[name];
    parts.push(`<SpaceUnit Name="${name}">${element('Behavior', random.chance(0.9) ? behaviour : random.pick(Object.values(KINDS)))}` +
      `${maybe('Affiliation', [words(some(FACTIONS, 0.6).map(cased)), 'Empire, Rebel, Hutts', 'Empire, Rebel, Hutts'], 0.95)}` +
      `${maybe('Build_Cost_Credits', ['100', '250.6', '100', '1000', '0.4', '0', '-1'], 0.95)}${maybe('Build_Time_Seconds', ['0', '10', '15.5', '10', '45', '-1'], 0.95)}` +
      `${maybe('Tech_Level', ['0', '1', '2', '3'], 0.6)}${name === 'Tech' ? element('Build_Advances_Tech_Level', random.pick(['1', '2', '3', '0'])) : ''}` +
      `${maybe('Required_Ground_Base_Level', ['1', '1', '2', '0', '5'], name === 'Troops' || name === 'Locked' ? 0.95 : 0.15)}` +
      `${maybe('Required_Star_Base_Level', ['1', '1', '2', '3', '0'], ['Ship', 'Fighters', 'Hero', 'Transport'].includes(name) ? 0.95 : 0.15)}` +
      `${maybe('Required_Planets', ['P0', 'P1, p2', 'P3'], 0.15)}${maybe('Required_Special_Structures', ['Mine', 'Mine | Factory', 'Factory, Mine', 'Missing', 'Mine|Missing'], 0.2)}` +
      `${maybe('Required_Orbiting_Units', ['Ship', 'Transport'], 0.1)}${maybe('Build_Initially_Locked', YES, name === 'Locked' ? 0.9 : 0.1)}` +
      `${maybe('Build_Limit_Current_Per_Player', ['-1', '0', '1', '2'], 0.25)}${maybe('Build_Limit_Lifetime_Per_Player', ['-1', '1', '2'], 0.2)}` +
      `${maybe('Build_Max_Instances_Per_Planet', ['-1', '1', '2'], 0.3)}${maybe('Population_Value', ['0', '1', '2', '3.5'], 0.6)}` +
      `${maybe('Additional_Population_Capacity', ['0', '2', '5'], 0.3)}${maybe('Cinematic_Object_Only', YES, 0.05)}` +
      `${maybe('Build_Requires_Initial_Placement', YES, 0.1)}${maybe('Build_Time_Reduced_By_Multiple_Factories', YES, 0.2)}` +
      `${station ? element('Base_Level', name === 'Station1' ? random.pick(['1', '1', '2']) : random.pick(['2', '3'])) : ''}` +
      `${maybe('CategoryMask', [words(some(CATEGORIES, 0.4))], 0.7)}` +
      `${name === 'Troops' || name === 'Locked' ? maybe('Company_Transport_Unit', ['Transport', 'Transport, Ship', 'Ship, Transport'], 0.6) + maybe('Company_Units', ['Hero', 'Ship, Fighters'], 0.4) : ''}` +
      `${maybe(random.pick(['Build_Tab_Land_Units', 'Build_Tab_Space_Units', 'Build_Tab_Heroes', 'Build_Tab_Special_Structures', 'Build_Tab_Space_Station']), YES, 0.8)}` +
      `${random.chance(0.35) ? element('Abilities', (random.chance(0.7) ? productionAbility() : '') + (name === 'Transport' && random.chance(0.5) ? '<Galactic_Stealth_Ability/>' : '')) : ''}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

export const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  `${maybe('Base_Population_Capacity', ['0', '5', '10', '20'], 0.8)}${maybe('Allies', [words(some(FACTIONS, 0.4))], 0.3)}` +
  `${maybe('Benefits_From_Corruption', YES, 0.2)}${maybe('Corruption_Galactic_Production_Price_Multipliers', ['1, 1.5', '2', 'x 3'], 0.4)}` +
  `${maybe('Corruption_Galactic_Production_Time_Multipliers', ['1 1.25', '0.5, 2'], 0.4)}</Faction>`).join('')}</Factions>`;

export const constantsFile = () => `<GameConstants>${maybe('Production_Speed_Factor', ['1', '0.5', '2'], 0.4)}` +
  `${[0, 1, 2, 3, 4].map(index => maybe(`Production_Speed_Mod_Base_Vs_Tech_${index}`, ['0.9', '0.75', '0.5'], 0.4)).join('')}` +
  `${maybe('Pay_As_You_Go', YES, 0.4)}${maybe('Max_Build_Queue', ['5', '1', '2'], 0.4)}${maybe('AI_Uses_Galactic_Pop_Cap', YES, 0.5)}` +
  `${maybe('Credit_Cap_Per_Planet', ['100000'], 0.9)}</GameConstants>`;

export const categoriesFile = () => '<GameObjectCategoryType><Categories><Fighter>1</Fighter><Capital>2</Capital>' +
  '<Infantry>4</Infantry><Structure>8</Structure><All>15</All></Categories></GameObjectCategoryType>';

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = names => ({ type: random.pick(names), owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(), dead: random.chance(0.1) });
export function galaxyOf() {
  const item = () => ({ type: random.pick(TYPES), owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(),
    cost: random.pick([100, 250, 0]), total: random.pick([0, 10, 30]), left: random.pick([0, 5, 10, 30, 0.1 + 0.2]),
    payg: random.chance(0.3), ai: random.chance(0.2), paid: random.pick([0, 25, null]) });
  const planets = Array.from({ length: PLANETS }, (_, index) => ({
    type: `P${index}`, owner: random.chance(0.95) ? random.pick(FACTIONS) : owner(), destroyed: random.chance(0.05),
    corruption: random.pick([null, -1, -1, 0, 2]), station: random.chance(0.6) ? random.pick(['Station1', 'Station2']) : null,
    stationOwner: random.chance(0.7) ? null : owner(), spaceLevel: random.pick([0, 1, 2, 3, 5]),
    ground: Array.from({ length: random.chance(0.15) ? random.whole(5, 7) : random.whole(0, 3) }, () => unitOf(['Mine', 'Factory'])),
    orbital: Array.from({ length: random.chance(0.15) ? random.whole(3, 5) : random.whole(0, 2) }, () => unitOf(['Platform'])),
    garrison: Array.from({ length: random.whole(0, 2) }, () => unitOf(['Troops', 'Hero'])),
    special: some(TYPES, 0.15).map(n => n.toUpperCase()),
    space: Array.from({ length: random.chance(0.15) ? random.whole(3, 5) : random.whole(0, 2) }, item),
    groundQueue: Array.from({ length: random.chance(0.15) ? random.whole(3, 5) : random.whole(0, 2) }, item)
  }));
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(),
    planet: random.whole(-1, PLANETS - 1), leg: random.chance(0.15),
    units: Array.from({ length: random.whole(1, 3) }, () => ({ type: random.pick(['Ship', 'Transport', 'Fighters', 'Hero']),
      carries: random.chance(0.2) ? 'Troops' : null, dead: random.chance(0.15) })) }));
  const players = FACTIONS.filter(() => random.chance(0.95)).map(faction => ({ faction, credits: random.pick([0, 100, 500, 5000]),
    tech: random.pick([0, 1, 2, 3, 3]), maxTech: random.pick([2, 3, 5]), unlocked: some(TYPES, 0.15), locked: some(TYPES, 0.1),
    disabled: some(TYPES, 0.1), built: Object.fromEntries(some(TYPES, 0.2).map(n => [n, random.pick([1, 2])])) }));
  const humans = random.chance(0.4) ? FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase()) : null;
  return { planets, fleets, players, humans, active: random.pick(['Empire', 'Rebel', '']), popCap: random.pick([0, 0, 0, 3, 50]),
    budget: random.pick([0, 50, 1000]) };
}
