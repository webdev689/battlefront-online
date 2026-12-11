// Capture points, population and the economy by the reference's own `LandWorld` (`land.js`), on random databases read
// by its `loadGameData`: point types reinforcing by behaviour or name or not, of odd radii, times, reaches, capacities
// and sticking; unit types of odd populations, companies, capacities, categories and income multipliers; factions of
// odd base capacities and playable or not; the constants the rules read, odd or missing. Worlds of two to four sides,
// on teams or not, in a campaign or a skirmish, with a cap set or not, small open ground, points added (`addPoint`)
// held or not, some locked or hostile; squads of every side, some structures', the map's own, arriving or of companies
// not counted; and units, some dead, inside, not taking points, structures earning (streams shared every way) and
// healing. Then up to eight steps: time passing, units moving and dying, the points updated (`updatePoints`) and the
// economy (`updateEconomy`); after each, the points, credits, earnings, timers and health, every side's cap and use
// (`popCap`, `popUsed`), and whether types may be brought in at places (`cantReinforce`) are compared.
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

const POINTS = ['P0', 'Reinforcement_Point_P1', 'P2', 'xreinforcement_pointx'];
const UNITS = ['U0', 'U1', 'U2', 'U3', 'U4'];
const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const TEAMS = [null, [0, 1, 2], [0, 1, 2, 2], [0, 0, 1], [1, 0, 2, 1], [0, 1, 1, 2], [0, 1, 2], [2, 0, 1, 1]];
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');
const pointsOf = () => POINTS.map(name => `<GroundStructure Name="${name}">` +
  maybe('Behavior', ['REINFORCEMENT_POINT', 'reinforcement_point, CAPTURE_POINT', 'REINFORCEMENT_POINTS', 'CAPTURE_POINT'], 0.5) +
  maybe('Capture_Point_Radius', ['100', '50', '0', 'x', '-5', '300']) +
  maybe('Capture_Point_Transition_Time_Seconds', ['10', '2', '0', 'x', '0.5', '0.0001']) +
  maybe('Reinforcement_Enabling_Radius', ['250', '40', '0', 'x']) +
  maybe('Additional_Population_Capacity', ['2', '0', 'x', '5.5', '-1']) +
  maybe('Ownership_Sticks', ['yes', 'No', 'true', '1', 'TRUE']) + '</GroundStructure>').join('');
const modOf = () => `<Income_Stream_Mod_Ability>${maybe('Target_Stream_Source', [...UNITS, 'u1', ' U2', 'Nothing'], 0.9)}` +
  `${maybe('Stacking_Category', ['A', 'B', ''], 0.8)}${maybe('Income_Multiplier', ['1.5', '2', '0.7', 'x', '0'], 0.8)}` +
  '</Income_Stream_Mod_Ability>';
const unitsOf = () => UNITS.map(name => `<GroundInfantry Name="${name}">` +
  maybe('Population_Value', ['1', '2', '0.5', 'x', '3', '0.25']) + maybe('Land_Override_Population_Value', ['1', '4', 'x', '0'], 0.2) +
  maybe('Company_Units', ['U0, U1', 'U2', 'U0 U3 U4', 'Gone, U1'], 0.4) +
  maybe('Additional_Population_Capacity', ['2', '0', 'x', '5', '1.5'], 0.4) +
  maybe('CategoryMask', ['Infantry', 'Vehicle | Infantry', 'Structure', 'infantry,Air', 'Air'], 0.7) +
  (random.chance(0.4) ? `<Abilities>${Array.from({ length: random.whole(1, 3) }, modOf).join('')}</Abilities>` : '') +
  '</GroundInfantry>').join('');
const constantsOf = () => '<GameConstants>' +
  maybe('Land_Capture_Allowed_Countdown_Seconds', ['0', '1', '3', 'x']) + maybe('Max_Ground_Forces_On_Planet', ['10', '4', 'x', '12.5']) +
  maybe('Allow_Reinforcement_Percentage_Normalized', ['0', '0.5', '0.25', 'x', '0.9']) +
  maybe('Multiplayer_Losing_Team_Bonus_Credit_Percentage', ['0', '0.1', '0.5', 'x', '-1', '2', '0.25'], 0.8) + '</GameConstants>';
const factionsOf = () => '<Factions>' + FACTIONS.map(name => `<Faction Name="${name}">` +
  maybe('Base_Population_Capacity', ['5', '0', 'x', '2.5', '-0']) + maybe('Is_Playable', ['yes', 'True', 'no', ' yes ', 'YES', ''], 0.9) +
  maybe('Land_Skirmish_Unit_Cap_By_Player_Count', ['2, 20, 4, 16', '1,8,8,8', '2,3']) + '</Faction>').join('') + '</Factions>';

const MESSAGES = ['Unknown unit', 'Population limit reached - hold more reinforcement points', 'Not near a reinforcement point you hold',
  'No room there', 'Too close to the enemy base'];
const pick = list => list.filter(() => random.chance(0.2));
const cases = [];
const tally = { worlds: 0, steps: 0, taken: 0, taking: 0, paid: 0, healed: 0, refused: 0, allowed: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsOf(),
    'Data/XML/Factions.xml': factionsOf(),
    'Data/XML/Units.xml': `<Units>${pointsOf()}${unitsOf()}</Units>`
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();

  const teams = random.pick(TEAMS);
  const factions = FACTIONS.slice(0, teams ? teams.length : random.whole(2, 4));
  const size = random.whole(0, 6);
  const terrain = { size, heights: new Float32Array(size * size), layerIndex: new Uint8Array(size * size),
    layers: [{ texture: 'grass.dds', kind: 0 }], water: null, passability: null };
  const span = size * 20;
  const setup = { factions, teams, credits: random.pick([6000, 0, 100.5]), popCap: random.pick([0, 0, 0, 7]) };
  const world = new land.LandWorld({ terrain }, null, setup);
  const sides = factions.length;
  const side = () => random.pick([...Array.from({ length: sides }, (_, at) => at), -1, sides]);
  const place = () =>
    random.chance(0.03) ? random.pick([NaN, -500]) : random.chance(0.5) ? random.whole(-20, span + 20) : random.number(-20, span + 20);
  const campaign = random.chance(0.2) ? random.whole(0, sides - 1) : null;
  if (campaign !== null) Object.assign(world, { campaign: true, campaignAttacker: campaign });
  const playerSides = random.chance(0.3) ? random.whole(1, sides + 1) : null;
  if (playerSides !== null) world.playerSides = playerSides;
  const credit = factions.map(() => random.pick([1, 1, 2, 0.5]));
  credit.forEach((value, at) => (world.mods[at].credit = value));
  const beaten = random.chance(0.15) ? [random.whole(0, 2)] : [];
  for (const team of beaten) world.beaten.add(team);
  const owns = [];
  for (let count = random.whole(0, 4); count > 0; count--) {
    const at = random.whole(0, sides - 1), name = random.pick(UNITS);
    world.owned[at].add(name);
    owns.push([at, name]);
  }
  const points = [];
  for (let count = random.whole(0, 3); count > 0; count--) {
    const given = { type: random.pick(POINTS), pos: [place(), place(), random.number(0, 20)], side: side() };
    const point = await world.addPoint({ type: db.type(given.type), pos: given.pos }, given.side);
    given.locked = point.locked = random.chance(0.1);
    given.hostile = point.hostile = random.chance(0.2);
    points.push({ ...given, pos: encodeAll(given.pos) });
  }
  const squads = Array.from({ length: random.whole(0, 4) }, () => {
    const given = { type: random.pick(UNITS), side: side(), structure: random.chance(0.15), native: random.chance(0.1),
      arriving: random.chance(0.15), company: random.pick([undefined, 1, 2]) };
    const squad = new land.LandSquad(world, db.type(given.type), given.side, given.structure ? { structure: true } : {});
    Object.assign(squad, { native: given.native, arriving: given.arriving, company: given.company });
    world.squads.push(squad);
    return { ...given, company: given.company ?? null };
  });
  const uncounted = random.chance(0.3) ? [1] : [];
  for (const company of uncounted) world.uncountedCompanies.add(company);
  const streamOf = () => {
    const stream = { value: random.pick([10, 0, 25.5, -5]), every: random.pick([5, 1, 0.5, 0, 3]), timer: random.pick([0, 0, 2]),
      skirmish: random.chance(0.2) };
    if (random.chance(0.5))
      Object.assign(stream, { split: random.chance(0.7), full: random.chance(0.3), favors: random.chance(0.5),
        ownerShare: random.pick([undefined, 0.5, 0, 1, 1.5, -0.2, 0.75]) });
    return stream;
  };
  const healOf = () => ({ range: random.pick([0, -1, 50, 200, NaN]), amount: random.pick([5, 0, 20]), percent: random.pick([0, 0.1, 0.5]),
    every: random.pick([0.2, 1, 0.5, 2]), timer: random.pick([0, 0.4]), cats: pick(['INFANTRY', 'AIR', 'VEHICLE']),
    types: pick(['U0', 'U3']), excluded: pick(['U1', 'U2']), sfx: random.pick(['', 'Heal_SFX']), fx: random.pick(['', 'Heal_FX']) });
  const units = Array.from({ length: random.whole(0, 14) }, () => {
    const maxHealth = random.pick([100, 50, 1, 0]);
    // now and then exactly at a point's radius or a heal's reach from a point or a unit made before, on whole places
    const anchors = [...world.points, ...world.units], anchor = anchors.length && random.chance(0.3) ? random.pick(anchors) : null;
    const [x, y] = anchor ? [anchor.x + random.pick([anchor.radius ?? 50, 50, 200, 100]), anchor.y] : [place(), place()];
    const fields = { type: random.pick(UNITS), side: side(), x, y, dead: random.chance(0.1),
      inside: random.chance(0.05), captures: random.chance(0.85), structure: random.chance(0.25), maxHealth,
      health: random.pick([maxHealth, maxHealth / 2, maxHealth / 5, maxHealth * 0.9, 0, maxHealth * 1.5 + 1]), noReinforce: random.pick([undefined, undefined, 0, 60, 300]),
      noForce: random.pick([undefined, undefined, 2, 100]), base: random.chance(0.2), squad: random.whole(-1, squads.length - 1) };
    const income = fields.structure && random.chance(0.7) ? streamOf() : null;
    const heals = fields.structure && random.chance(0.6) ? Array.from({ length: random.whole(1, 2) }, healOf) : [];
    const unit = land.landUnit({ ...fields, type: db.type(fields.type), unitName: '', inside: fields.inside ? {} : null,
      site: fields.base ? { base: true } : null, income: income && { ...income }, heals: heals.map(heal => ({ ...heal })) });
    world.units.push(unit);
    if (fields.squad >= 0) world.squads[fields.squad].members.push(unit);
    return { ...fields, x: encode(fields.x), y: encode(fields.y), noReinforce: encode(fields.noReinforce), noForce: encode(fields.noForce),
      income: income && { ...income, ownerShare: encode(income.ownerShare) }, heals: heals.map(heal => ({ ...heal, range: encode(heal.range) })) };
  });

  const steps = [];
  for (let count = random.whole(1, 8); count > 0; count--) {
    const step = { dt: random.pick([0, 0.1, 0.2, 0.5, 1, 3]), moves: [], deaths: [], events: [], healed: [] };
    world.time += step.dt;
    for (const [at, unit] of world.units.entries()) {
      if (random.chance(0.3)) {
        unit.x += random.pick([0, 10, -30, 60]);
        unit.y += random.pick([0, 10, -30, 60]);
        step.moves.push([at, encode(unit.x), encode(unit.y)]);
      }
      if (!unit.dead && random.chance(0.05)) {
        unit.dead = true;
        step.deaths.push(at);
      }
    }
    world.onCaptureStart = (point, lead) => step.events.push(['taking', world.points.indexOf(point), lead]);
    world.onCapture = (point, was) => step.events.push(['taken', world.points.indexOf(point), was]);
    world.updatePoints(step.dt);
    let shown = null;
    world.onFx = fx => (shown = fx);
    world.onSound = (sound, x, y, side, unit) => step.healed.push([world.units.indexOf(unit), sound, shown]);
    world.updateEconomy(step.dt);
    step.points = world.points.map(point => [point.side, point.taker, encode(point.progress), point.hostile]);
    step.credits = world.credits.map(encode);
    step.earned = world.earned.map(encode);
    step.bonusTimer = encode(world.bonusTimer);
    step.units = world.units.map(unit => [encode(unit.health), encode(unit.income ? unit.income.timer : undefined),
      ...(unit.heals || []).map(heal => encode(heal.timer))]);
    step.caps = Array.from({ length: sides + 2 }, (_, at) => encode(world.popCap(at - 1)));
    step.used = Array.from({ length: sides + 2 }, (_, at) => encode(world.popUsed(at - 1)));
    step.asks = Array.from({ length: random.whole(0, 4) }, () => {
      const near = world.points.length && random.chance(0.6) ? random.pick(world.points) : null;
      const at = near ? [near.x + random.pick([0, 20, -45, 200]), near.y + random.pick([0, 15, -30])] : [place(), place()];
      const ask = [side(), random.pick([...UNITS, 'Nothing']), ...at, random.pick([0, 0, 1, 5])];
      const why = world.cantReinforce(...ask);
      if (why) tally.refused++;
      else tally.allowed++;
      return [ask[0], ask[1], encode(ask[2]), encode(ask[3]), ask[4], why === null ? -1 : MESSAGES.indexOf(why)];
    });
    tally.taken += step.events.filter(event => event[0] === 'taken').length;
    tally.taking += step.events.filter(event => event[0] === 'taking').length;
    tally.healed += step.healed.length;
    tally.steps++;
    steps.push(step);
  }
  tally.paid += world.earned.filter(value => value !== 0).length;
  tally.worlds++;
  cases.push({ files: texts, factions, teams, size, setup, campaign, playerSides, credit, beaten, owns, points, squads, uncounted, units, steps });
}

write(given, cases, tally);
