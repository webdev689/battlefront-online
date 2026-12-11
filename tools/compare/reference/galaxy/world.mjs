// The random galaxies the battles' comparisons fight in (`fight.mjs`, `waiting.mjs`): random databases of ships,
// squadrons, transports carrying companies, stations, structures and superweapons; factions enemies, playable or not,
// gaining from corruption or not; galaxies of three linked planets with stations, structures, garrisons and
// corruption, fleets in orbit and in jumps, units raiding or dead; and the galaxy as the reference holds it, dumped.
import { encode } from '../common.mjs';

export function world(random, db, simRandomState) {
  const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
  const PLANETS = 3;
  const SHIPS = ['Cruiser', 'Fighter', 'Transport', 'Death_Star', 'Ghost'];
  const element = (tag, value) => `<${tag}>${value}</${tag}>`;
  const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
  const power = values => element('AI_Combat_Power', random.pick(values));
  const unitsFile = () => '<Units>' +
    `<SpaceUnit Name="Cruiser">${power(['50', '120', '400'])}${element('CategoryMask', 'Capital')}${element('Behavior', 'DUMMY_STARSHIP')}${maybe('Is_Super_Weapon_Killer', ['yes'], 0.1)}` +
    `${maybe('Starting_Spawned_Units_Tech_1', ['Fighter, 2', 'Wing, 1'], 0.4)}${maybe('Squadron_Units', ['Bomber_Pilot'], 0.2)}</SpaceUnit>` +
    `<Squadron Name="Wing">${element('Squadron_Units', 'Bomber_Pilot, Bomber_Pilot')}${element('Behavior', 'DUMMY_SPACE_FIGHTER_SQUADRON')}</Squadron>` +
    `<SpaceUnit Name="Bomber_Pilot">${power(['8'])}${element('CategoryMask', 'Fighter')}${maybe('Land_Bomber_Type', ['Bomber_Pilot', 'Cruiser'], 0.8)}</SpaceUnit>` +
    `<SpaceUnit Name="Ghost">${power(['30'])}${element('CategoryMask', 'Corvette')}${element('Behavior', 'DUMMY_STARSHIP')}<Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit>` +
    `<SpaceUnit Name="Fighter">${power(['5', '20'])}${element('CategoryMask', 'Fighter')}${element('Behavior', 'DUMMY_SPACE_FIGHTER_SQUADRON')}</SpaceUnit>` +
    `<SpaceUnit Name="Transport">${power(['2', '10'])}${element('CategoryMask', 'Corvette')}${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
    `<SpaceUnit Name="Death_Star">${power(['900'])}${element('CategoryMask', 'Super')}${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
    ['3', '2', '1'].map(n => `<SpaceUnit Name="Station_${n}">${power(['30', '150', '600'])}${element('CategoryMask', 'Structure')}${element('Base_Level', n)}${element('Behavior', 'DUMMY_STAR_BASE')}${maybe('Override_Bounty_SP', ['250', '0'], 0.7)}${maybe('Override_Bounty_MP', ['400'], 0.7)}</SpaceUnit>`).join('') +
    `<SpaceUnit Name="Guard">${power(['15'])}${element('Behavior', 'DUMMY_ORBITAL_STRUCTURE')}</SpaceUnit>` +
    `<GroundCompany Name="Troopers">${power(['10', '40', '90'])}${element('CategoryMask', 'Infantry')}${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Transport'], 0.8)}</GroundCompany>` +
    `<GroundCompany Name="Tanks">${power(['60', '200'])}${element('CategoryMask', 'Vehicle')}${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Transport'], 0.5)}</GroundCompany>` +
    `<GroundStructure Name="Turret">${power(['25', '80'])}${element('CategoryMask', 'Structure')}${element('Behavior', 'DUMMY_GROUND_STRUCTURE')}</GroundStructure>` +
    `<Planet Name="Moon">${maybe('AI_Combat_Power', ['30', '0'], 0.5)}</Planet><Planet Name="NalHutta"/></Units>`;
  const enumFile = '<GameObjectCategoryType><Fighter>1</Fighter><Corvette>2</Corvette><Capital>4</Capital><Super>8</Super>' +
    '<Structure>16</Structure><Infantry>32</Infantry><Vehicle>64</Vehicle></GameObjectCategoryType>';
  const constantsFile = () => `<GameConstants>${maybe('Overrun_Auto_Resolve_Multiple', ['0', '3', '6'], 0.6)}${maybe('Max_Ground_Forces_On_Planet', ['2', '10'], 0.5)}` +
    `${maybe('AutoResolveLoserAttrition', ['0', '0.1'], 0.5)}${maybe('AutoResolveAttritionAllowanceFactor', ['0.01', '0.1'], 0.5)}</GameConstants>`;
  const factionsFile = () => `<Factions><Faction Name="Empire">${element('Enemies', 'Rebel, Hutts')}${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction>` +
    `<Faction Name="Rebel">${element('Enemies', 'Empire, Hutts')}${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction>` +
    `<Faction Name="Hutts">${element('Enemies', 'Empire, Rebel')}${maybe('Benefits_From_Corruption', ['yes'], 0.5)}</Faction></Factions>`;
  const contrastOf = () => ['CAPITAL', 'FIGHTER', 'INFANTRY', 'STRUCTURE', 'VEHICLE'].filter(() => random.chance(0.8)).map(name => [name,
    { types: [], kinds: ['Capital', 'Fighter', 'Corvette', 'Infantry', 'Vehicle', 'Structure', 'Super'].filter(() => random.chance(0.5)).map(k => [k, random.pick([1, 0.5, 2, 1.5])]) }]);

  const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire']);
  const unitOf = () => {
    const type = random.pick([...SHIPS, 'Transport', 'Cruiser', 'Fighter']);
    return { type, carries: type === 'Transport' && random.chance(0.75) ? random.pick(['Troopers', 'Tanks']) : null, owner: random.chance(0.1) ? owner() : null,
      raiding: random.chance(0.1), dead: random.chance(0.05) };
  };
  function galaxyOf() {
    const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: index === 2 && random.chance(0.3) ? 'NalHutta' : 'Moon', owner: owner(),
      station: random.chance(0.6) ? random.pick(['Station_3', 'Station_2', 'Station_1']) : null, stationOwner: random.pick([null, null, ...FACTIONS]),
      orbital: Array.from({ length: random.whole(0, 2) }, () => owner()), corruption: random.pick([null, 3, 1]),
      garrison: Array.from({ length: random.whole(0, 3) }, () => ({ type: random.pick(['Troopers', 'Tanks']), owner: random.chance(0.85) ? 'own' : owner(), dead: random.chance(0.05) })),
      ground: Array.from({ length: random.whole(0, 2) }, () => ({ owner: random.chance(0.85) ? 'own' : owner() })),
      tactical: Array.from({ length: random.whole(0, 2) }, () => owner()) }));
    const fleets = Array.from({ length: random.whole(1, 5) }, () => ({ owner: owner(), planet: random.whole(0, PLANETS - 1), leg: random.chance(0.1), leaving: random.chance(0.2),
      units: Array.from({ length: random.whole(1, 4) }, unitOf) }));
    const players = FACTIONS.map(faction => ({ faction, credits: 1000, tech: random.pick([0, 1, 3]) }));
    return { planets, fleets, players, contrast: contrastOf(), humans: FACTIONS.filter(() => random.chance(0.25)), story: random.chance(0.7),
      bountyOn: random.pick([true, false, null]), net: random.chance(0.3), seed: random.whole(0, 2 ** 31) };
  }
  function live(held) {
    const own = (o, p) => (o === 'own' ? p.owner : o);
    return {
      planets: held.planets.map(p => ({ index: p.index, type: db.type(p.type), pos: [p.index * 20, 0, 0], owner: p.owner,
        station: p.station ? db.type(p.station) : null, stationOwner: p.stationOwner, spaceLevel: p.station ? db.type(p.station).num('Base_Level', 0) : 0,
        orbitalStructures: p.orbital.map(o => ({ type: db.type('Guard'), owner: o })), currentCorruption: p.corruption ?? undefined,
        garrison: p.garrison.map(u => ({ type: db.type(u.type), owner: own(u.owner, p), dead: u.dead })),
        groundStructures: p.ground.map(u => ({ type: db.type('Turret'), owner: own(u.owner, p) })),
        tacticalStructures: p.tactical.map(o => ({ type: db.type('Turret'), owner: o, pos: [0, 0] })) })),
      links: [[{ to: 1, route: null, cost: 20 }], [{ to: 0, route: null, cost: 20 }, { to: 2, route: null, cost: 20 }], [{ to: 1, route: null, cost: 20 }]],
      routes: [],
      fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, pos: null, path: f.leaving ? [(f.planet + 1) % PLANETS] : [], dest: f.leaving ? (f.planet + 1) % PLANETS : -1,
        leg: f.leg ? { a: f.planet, b: (f.planet + 1) % PLANETS, from: [0, 0, 0], to: [1, 0, 0], dir: [1, 0, 0], speed: 1, t: 0 } : null,
        units: f.units.map(u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.owner ? { owner: u.owner } : {}),
          ...(u.raiding ? { raiding: true } : {}), dead: u.dead })) })),
      players: held.players.map(p => ({ ...p })), time: 7
    };
  }
  const name = t => t?.name ?? null;
  const unit = u => [name(u.type), name(u.carries), u.owner ?? null, !!u.dead, !!u.raiding];
  const dump = (g, battles) => JSON.parse(JSON.stringify({
    planets: g.planets.map(p => [p.owner ?? null, name(p.station), p.stationOwner ?? null, encode(p.spaceLevel ?? 0), p.orbitalStructures.map(unit),
      p.garrison.map(unit), p.groundStructures.map(unit), p.lastSpaceConflict ?? null, p.lastGroundConflict ?? null]),
    fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.leg ? [f.leg.a, f.leg.b] : null, f.dest, f.path.slice(), f.units.map(unit)]),
    players: g.players.map(p => [encode(p.credits), p.lastSpaceDefense ?? null, p.lastGroundDefense ?? null, p.lastSpaceAttack ?? null, p.lastGroundAttack ?? null]),
    history: battles.history.map(r => [r.planet, r.attacker ?? null, r.defender ?? null, r.mode, r.winner, r.before, r.after]),
    dirty: [...battles.dirty],
    random: simRandomState()
  }));
  const combatant = u => [name(u.type), name(u.original), u.owner ?? null, u.station, u.transport, !!u.groundBase, u.parts.map(name), encode(u.power)];
  const gidOf = (g, u) => {
    const fi = g.fleets.findIndex(f => f.units.includes(u));
    if (fi >= 0) return 'f:' + fi + ':' + g.fleets[fi].units.indexOf(u);
    for (const p of g.planets) {
      if (p.garrison.includes(u)) return 'g:' + p.index + ':' + p.garrison.indexOf(u);
      if (p.groundStructures.includes(u)) return 's:' + p.index + ':' + p.groundStructures.indexOf(u);
    }
    return null;
  };
  return { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, contrastOf, owner, galaxyOf, live, name, unit, dump, combatant, gidOf };
}
