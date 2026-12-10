// The random databases, campaign files and galaxies of the economy's comparison (`economy.mjs`). Every value is
// drawn from the stream `useRandom` gives.
let random;
export const useRandom = given => {
  random = given;
};

export const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Hutts'];
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', 'false', '0', ''];
const ODD = ['0', '-0', '.5', '5.', '1e400', 'NaN', '', 'abc', '12abc', ' 4 '];
export const PLANETS = 5;
export const UPGRADES = ['Up0', 'Up1', 'Up2', 'Up3', 'Missing'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) =>
  random.chance(chance) ? element(tag, typeof values === 'function' ? values() : random.pick(values)) : '';
const amount = values => () => (random.chance(0.85) ? random.pick(values) : random.pick(ODD));
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const enabled = () => maybe('Initially_Enabled', YES, 0.3);

function planetAbilities() {
  const list = [];
  for (let count = random.whole(0, 2); count > 0; count--)
    list.push(random.pick([
      () => {
        const tag = cased('Reduce_Technology_Price_Ability');
        return `<${tag}>${enabled()}${maybe('Price_Reduction_Percentage', ['0.1', '0.25', '0.5', '2', '-0.2', 'x'])}</${tag}>`;
      },
      () => `<Galaxy_Wide_Upgrade_Ability>${enabled()}${maybe('Space_Upgrade_Type', [...UPGRADES, ' Up1 '])}${maybe('Land_Upgrade_Type', UPGRADES)}</Galaxy_Wide_Upgrade_Ability>`
    ])());
  return list.join('');
}

function incomeAbilities(gambling) {
  const list = [];
  for (let count = random.whole(0, 2); count > 0; count--) {
    if (gambling && random.chance(0.6))
      list.push(`<Planet_Income_Gambling_Ability>${enabled()}${maybe('Min_Income_Modifier', ['-0.5', '-0.1', '0', 'x'], 0.9)}` +
        `${maybe('Max_Income_Modifier', ['0.5', '1', '0.2'], 0.9)}${maybe('Chance_To_Win', ['0', '0.3', '0.5', '1'], 0.9)}` +
        `${maybe('Evaluation_Interval_In_Secs', ['0', '0.5', '5', '20', 'x'], 0.9)}</Planet_Income_Gambling_Ability>`);
    else
      list.push(`<Planet_Income_Bonus_Ability>${enabled()}${maybe('Percentage_Income_Modifier', ['0.1', '0.25', '-0.5', 'x'])}` +
        `${maybe('Absolute_Income_Modifier', ['10', '25.5', '-5'])}${maybe('Additional_Multiplier_On_Mining_Colonies', ['2', '0', '1.5'])}` +
        `</Planet_Income_Bonus_Ability>`);
  }
  return list.length || random.chance(0.5) ? element('Abilities', list.join('')) : '';
}

export function unitsFile() {
  const parts = [];
  for (let index = 0; index < PLANETS; index++)
    parts.push(`<Planet Name="P${index}">${maybe('Planet_Credit_Value', ['100', '250.5', '0', '40'].map(String), 0.9)}` +
      `${maybe('Planet_Destroyed_Credit_Value', ['0', '10', 'x'], 0.4)}${maybe('Force_Strength', ['0', '0.5', '1', '2'], 0.5)}` +
      `${maybe('The_Force', ['Light', 'Dark', 'light', 'Neutral', ''], 0.6)}${maybe('Planet_Is_Mining_Colony', YES, 0.4)}` +
      `${maybe('Planet_Black_Market_Influences', YES, 0.5)}${element('Abilities', planetAbilities())}</Planet>`);
  for (const name of ['Mine', 'Arena', 'Station', 'Ship', 'Company'])
    parts.push(`<SpaceUnit Name="${name}">${maybe('Text_ID', ['TEXT_' + name.toUpperCase(), ''], 0.5)}` +
      `${incomeAbilities(name === 'Arena' || name === 'Mine')}</SpaceUnit>`);
  for (const [index, name] of UPGRADES.slice(0, 4).entries()) {
    const affiliation = maybe('Affiliation', [FACTIONS.slice(0, 2).map(cased).join(', '), 'Empire', 'rebel', 'Hutts'], 0.9);
    const previous = random.chance(0.3) ? element('Previous_Upgrade_Level_Type', random.pick([...UPGRADES, ' '])) : '';
    const next = random.chance(0.6) ? element('Next_Upgrade_Level_Type', random.pick([...UPGRADES, ` Up${(index + 1) % 4} `])) : '';
    parts.push(`<UpgradeObject Name="${name}">${affiliation}${previous}${next}</UpgradeObject>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

export function factionsFile() {
  return `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Is_Neutral', YES, 0.2)}` +
    `${maybe('Force_Alignment', ['Light', 'Dark', 'Neutral', 'LIGHT', ''], 0.6)}${maybe('Benefits_From_Corruption', YES, 0.4)}` +
    `${maybe('Automatic_Planetary_Corruption_Upgrade_Type', ['Up0, Up1, Missing, Up2', 'Up3', ' Up2 | Up0'], 0.5)}</Faction>`).join('')}</Factions>`;
}

export function constantsFile() {
  const curve = random.pick(['0 0 1 1 5 1', '0, 0.5, 1, 1, 3, 2', '1', '0 0 2', '-1 0 0 1 0 2 5 3', 'x', '']);
  return `<GameConstants>${maybe('Fiscal_Cycle_Time_In_Secs', amount(['45', '10', '0.01', '1', '10.01', '0.05']), 0.7)}` +
    `${maybe('Political_Income_Curve', [curve], 0.7)}${maybe('MaxCreditIncomeAlignmentBonus', amount(['0.5', '0.25']), 0.5)}` +
    `${maybe('MaxCreditIncomeAlignmentPenalty', amount(['0.5', '0.3']), 0.5)}` +
    `${maybe('Corruption_Choice_Income_Percentage', ['0.1 0.2 0.3 0.4 0.5 0.6 0.7 0.8', '0.5, x, 0.25', '1', '-0.5 0.5', '0.1 0.1 0.1 0.1 0.1 0.1 0.1 0.1 0.9 0.9'], 0.7)}` +
    `${maybe('Credit_Cap_Per_Planet', amount(['40000', '500', '-1', '100']), 0.6)}` +
    `${maybe('Black_Market_Income_Mult_Min', ['0.5', '1', 'x'], 0.5)}${maybe('Black_Market_Income_Mult_Max', ['1.5', '2'], 0.5)}` +
    '</GameConstants>';
}

// Trade routes, some named twice, and campaign files with values, lists and blocks, read apart from the database.
export function campaignTexts() {
  const routes = Array.from({ length: 4 }, (_, index) => `<TradeRoute Name="${random.chance(0.15) ? 'R0' : `R${index}`}">` +
    `${maybe('Credit_Gain_Factor', amount(['0.1', '0.5', '-0.2', '1']), 0.8)}${maybe('Point_A', ['P0', 'p1'], 0.5)}` +
    `${random.chance(0.2) ? '<Nested><Credit_Gain_Factor>9</Credit_Gain_Factor></Nested>' : ''}</TradeRoute>`).join('');
  const campaign = `<Campaign Name="Main">${element('Locations', 'P0, P1 P2|P3')}${element('Starting_Credits', 'Empire, 1000')}` +
    `${element('Starting_Credits', ' Rebel ,2000 , ')}<Trade_Routes><Trade_Routes>R0</Trade_Routes></Trade_Routes>` +
    `</Campaign><Campaign>${element('Locations', 'P4')}</Campaign>` +
    `${random.chance(0.5) ? `<Campaign Name="">${element('Locations', 'P1')}</Campaign>` : ''}`;
  return {
    'Data/XML/CampaignFiles.xml': `<Files>${random.chance(0.8) ? '<File>Campaigns.xml</File>' : ''}<File>Missing.xml</File></Files>`,
    'Data/XML/Campaigns.xml': `<Campaigns>${campaign}</Campaigns>`,
    'Data/XML/TradeRouteFiles.xml': `<Files><Sub><File>Routes.xml</File></Sub>${random.chance(0.5) ? '<File>More.xml</File>' : ''}</Files>`,
    'Data/XML/More.xml': `<Routes><TradeRoute Name="${random.pick(['R1', 'R4'])}">${maybe('Credit_Gain_Factor', ['2', '0.3'], 0.9)}</TradeRoute></Routes>`,
    'Data/XML/Routes.xml': `<Routes>${routes}</Routes>`,
    'Data/XML/TradeRouteLines.xml': random.chance(0.5) ? '<Lines><Line Name="Default"><Width>2</Width></Line></Lines>' : ''
  };
}
