// The random databases and campaigns of the starting galaxy's comparison (`start.mjs`). Every value is drawn from the
// stream `useRandom` gives.
let random;
export const useRandom = given => {
  random = given;
};

export const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Neutral'];
export const PLANETS = ['Kuat', 'Yavin', 'Hoth', 'Dagobah', 'Bespin', 'Belt'];
export const FORCES = ['Base', 'Station', 'Turret', 'Platform', 'Troops', 'Spies', 'Wing', 'Destroyer', 'Odd', 'Transport',
  'Builder', 'Locked0', 'Locked1'];
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', 'false', '0', ''];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) =>
  random.chance(chance) ? element(tag, typeof values === 'function' ? values() : random.pick(values)) : '';
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const words = list => list.join(random.pick([', ', ' ', '|', ',']));
const coordinate = () => random.pick(['0', '10', '-25.5', '40', '120', 'x', '1e400']);

export function unitsFile() {
  const parts = [];
  for (const name of PLANETS) {
    const behaviours = ['PLANET', 'SELECTABLE', 'Planet', ' selectable', 'OTHER'].filter(() => random.chance(0.6));
    const position = Array.from({ length: random.whole(0, 3) }, coordinate).join(random.pick([' ', ', ']));
    parts.push(`<Planet Name="${name}">${maybe('Galactic_Position', [position], 0.9)}${maybe('In_Background', YES, 0.2)}` +
      `${behaviours.length ? element('Behavior', words(behaviours)) : ''}${maybe('Scale_Factor', ['1', '2.5', 'x', '0'], 0.5)}` +
      `${maybe('Planet_Surface_Accessible', YES, 0.2)}</Planet>`);
  }
  const kinds = { Base: 'DUMMY_GROUND_BASE', Station: 'DUMMY_STAR_BASE', Turret: 'DUMMY_GROUND_STRUCTURE',
    Platform: 'DUMMY_ORBITAL_STRUCTURE', Troops: 'DUMMY_GROUND_COMPANY', Spies: 'DUMMY_GROUND_COMPANY',
    Wing: 'DUMMY_SPACE_FIGHTER_SQUADRON', Destroyer: 'DUMMY_STARSHIP', Odd: 'SELECTABLE', Transport: 'DUMMY_STARSHIP',
    Builder: 'DUMMY_GROUND_STRUCTURE', Locked0: 'DUMMY_STARSHIP', Locked1: 'DUMMY_GROUND_COMPANY' };
  for (const name of FORCES) {
    const behaviour = random.chance(0.9) ? kinds[name] : random.pick(Object.values(kinds));
    const extra = random.chance(0.2) ? element('Create_Additional_Object', random.pick([...FORCES, 'Missing', ''])) : '';
    const company = name === 'Troops' || name === 'Spies' || name === 'Locked1'
      ? `${maybe('Company_Units', ['Destroyer', 'Wing, Odd', 'Missing'], 0.8)}${maybe('Company_Transport_Unit', ['Transport', 'Missing', 'Transport, Wing'], 0.7)}`
      : '';
    const stealth = name === 'Spies' ? `<Abilities><Galactic_Stealth_Ability>${maybe('Initially_Enabled', YES, 0.3)}</Galactic_Stealth_Ability></Abilities>` : '';
    const written = random.pick([behaviour, behaviour, behaviour, cased(behaviour) + ', SELECTABLE',
      `${random.pick(Object.values(kinds))} ${behaviour}`]);
    parts.push(`<SpaceUnit Name="${name}">${element('Behavior', written)}` +
      `${maybe('Base_Level', ['0', '1', '3', 'x'], 0.6)}${maybe('Always_Spawn_In_Orbit', YES, 0.3)}${maybe('Is_Stealth_Company', YES, 0.15)}` +
      `${maybe('Build_Initially_Locked', YES, name.startsWith('Locked') ? 0.9 : 0.1)}${maybe('Build_Can_Be_Unlocked_By_Slicer', YES, name.startsWith('Locked') ? 0.9 : 0.1)}` +
      `${maybe('Tech_Level', ['0', '1', '2', '4', 'x'], 0.7)}${maybe('Affiliation', [words(FACTIONS.filter(() => random.chance(0.5)).map(cased)), 'Empire', 'rebel'], 0.8)}` +
      `${maybe('Build_Requires_Initial_Placement', YES, 0.3)}${extra}${company}${stealth}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

export const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  `${maybe('Is_Neutral', name === 'Neutral' ? ['yes'] : ['no', 'yes'], name === 'Neutral' ? 0.8 : 0.1)}` +
  `${maybe('Allies', [words(FACTIONS.filter(() => random.chance(0.4)).map(cased))], 0.4)}` +
  `${maybe('Benefits_From_Corruption', YES, 0.3)}</Faction>`).join('')}</Factions>`;

export const constantsFile = () => `<GameConstants>${maybe('MaximumFleetMovementDistance', ['100', '40', '1000', 'x'], 0.6)}` +
  `${maybe('Max_Ground_Forces_On_Planet', ['10', '1', '2', '0'], 0.6)}${maybe('Initially_Enable_AI_Fleet_Pathfinder', YES, 0.5)}` +
  `${maybe('ShipNameTextFiles', ['Destroyer, Data\\ShipNames\\Ships.txt, Wing, Data/ShipNames/Wings.txt', 'Troops, Data\\ShipNames\\Ships.txt'], 0.7)}` +
  '</GameConstants>';

const planet = () => (random.chance(0.9) ? cased(random.pick(PLANETS)) : random.pick(['Nowhere', ' Kuat ']));
const faction = () => (random.chance(0.9) ? cased(random.pick(FACTIONS)) : 'Nobody');
const rows = (tag, count, row) => Array.from({ length: count }, () => element(tag, row())).join('');

export function campaignTexts() {
  const routes = Array.from({ length: 4 }, (_, index) => `<TradeRoute Name="R${index}">` +
    `${maybe('Point_A', [planet()], 0.9)}${maybe('Point_B', [planet()], 0.9)}${maybe('HS_Speed_Factor', ['1', '2', '0', '0.5', 'x'], 0.6)}</TradeRoute>`).join('');
  const locations = Array.from({ length: random.whole(1, 7) }, planet);
  const campaign = `<Campaign Name="Main">${element('Locations', words(locations))}` +
    `${rows('Corruption_Level_Override', random.whole(0, 2), () => `${planet()}${random.pick([', 1', ', 0', ', 2.5', '', ', x'])}`)}` +
    `${maybe('Trade_Routes', [words(['R0', 'R1', 'r2', 'R3', 'R9'].filter(() => random.chance(0.6)))], 0.8)}` +
    `${rows('Starting_Credits', random.whole(0, 3), () => `${faction()}${random.pick([', 1000', ', 2500.5', '', ', x', ', 0x10'])}`)}` +
    `${rows('Starting_Tech_Level', random.whole(0, 3), () => `${faction()}, ${random.pick(['1', '2', '3', 'x'])}`)}` +
    `${rows('Max_Tech_Level', random.whole(0, 2), () => `${faction()}, ${random.pick(['3', '5', 'x'])}`)}` +
    `${rows('AI_Player_Control', random.whole(0, 2), () => `${faction()}${random.pick([', Hard', ', Easy', ''])}`)}` +
    `${rows('Home_Location', random.whole(0, 2), () => `${faction()}${random.pick([', ' + planet(), ''])}`)}` +
    `${rows('Special_Case_Production', random.whole(0, 2), () => `${faction()}, ${planet()}, ${random.pick(FORCES)}`)}` +
    `${rows('Starting_Forces', random.whole(0, 10), () => `${faction()}, ${planet()}${random.chance(0.95) ? ', ' + random.pick([...FORCES, 'Missing']) : ''}`)}` +
    `${maybe('Starting_Active_Player', ['Empire', 'rebel', ''], 0.8)}${maybe('Planet_Auto_Reveal', YES, 0.4)}</Campaign>`;
  return {
    'Data/XML/CampaignFiles.xml': '<Files><File>Campaigns.xml</File></Files>',
    'Data/XML/Campaigns.xml': `<Campaigns>${campaign}</Campaigns>`,
    'Data/XML/TradeRouteFiles.xml': '<Files><File>Routes.xml</File></Files>',
    'Data/XML/Routes.xml': `<Routes>${routes}</Routes>`,
    'Data/ShipNames/Ships.txt': 'Avenger\r\nChimaera\n\n  Judicator  \nAvenger',
    'Data/ShipNames/Wings.txt': 'Red\nGold'
  };
}
