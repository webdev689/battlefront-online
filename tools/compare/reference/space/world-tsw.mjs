// Tactical superweapons, for the space world's comparison (`tacticalsuperweapon.js`): their types, the planet's and
// what they fire at; a campaign's battle that has them, with a planet now and then destroyed already, a defending team
// and the map's targets; the steps that order, fire and close them, and make them; the manager installed as the battle
// thread installs it (`spacecampaignworker.js`), its hooks telling what they are asked; the port's mends; what the
// answer keeps; and the tally. Every value is drawn from the stream `useTswRandom` gives.

import { encode } from '../common.mjs';

let random;
export const useTswRandom = given => {
  random = given;
};

const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'No', 'false', '0', '', 'oui'];
export const SUPERWEAPONS = ['Tsw0', 'Tsw1'];
const TARGETS = ['Target0', 'Target1'];
const PLANETS = ['Planet0', 'Planet1'];
const LEFT = ['Boom0', 'Boom1', 'Remains0', 'Remains1'];
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const some = (chance, tag, text) => (random.chance(chance) ? `<${tag}>${text()}</${tag}>` : '');
const list = (names, low, high) =>
  Array.from({ length: random.whole(low, high) }, () => cased(random.pick(names))).join(random.pick([', ', ',', ' ']));

// The superweapons, their targets, the planets and what a target leaves.
export function tswFile() {
  let text = '';
  for (const name of SUPERWEAPONS) {
    const behaviors = random.chance(0.9) ? `STARSHIP_LOCOMOTOR, ${cased('TACTICAL_SUPER_WEAPON')}` : 'STARSHIP_LOCOMOTOR';
    let inner = `<Behavior>${behaviors}</Behavior>`;
    inner += some(0.9, 'Max_Speed', () => random.pick(['0', '5', '20', '100', '400', 'x']));
    inner += some(0.9, 'Max_Thrust', () => random.pick(['0', '1', '5', '50', '50', 'x']));
    inner += some(0.8, 'TSW_Start_Distance_From_Target', () => random.pick(['0', '500', '2000', '2500', '-5', 'x']));
    inner += some(0.9, 'TSW_Attack_Distance_From_Target', () => random.pick(['0', '300', '1000', '2000', '2000', 'x']));
    inner += some(0.3, 'TSW_Start_Pos_Match_Targets_Z', () => random.pick(WORDS));
    inner += some(0.4, 'TSW_Z_Adjust_Relative_To_Target_Pos', () => random.pick(['0', '40', '-30.5', 'x']));
    inner += some(0.8, 'TSW_Power_Up_Countdown_Seconds', () => random.pick(['0', '0.5', '1', '2', '0.017', 'x']));
    inner += some(0.7, 'TSW_Attack_Anim_Duration_Seconds', () => random.pick(['0', '0.5', '1', 'x']));
    inner += some(0.7, 'TSW_Explosion_Debris_Creation_Frame_Delay', () => random.pick(['0', '3', '10', '2.5', 'x']));
    inner += some(0.7, 'TSW_Post_Destruction_Wait_Frames', () => random.pick(['0', '5', '20', 'x']));
    inner += some(0.6, 'TSW_MusicEvent_Activation_Start', () => random.pick(['Star_Music', '', ' ']));
    text += `<SpaceUnit Name="${name}">${inner}</SpaceUnit>`;
  }
  for (const name of TARGETS) {
    const behaviors = random.chance(0.85) ? cased('DUMMY_TACTICAL_SUPER_WEAPON_TARGET') : 'SELECTABLE';
    let inner = `<Behavior>${behaviors}</Behavior>`;
    inner += some(0.6, 'Death_Explosions', () => list([...LEFT.slice(0, 2), 'Missing'], 0, 3));
    inner += some(0.6, 'Death_By_TSW_Replacements', () => list([...LEFT.slice(2), 'Missing'], 0, 3));
    text += `<SpaceProp Name="${name}">${inner}</SpaceProp>`;
  }
  for (const name of PLANETS)
    text += `<Planet Name="${name}">${some(0.4, 'Planet_Is_Destroyable_By_TSW', () => random.pick(WORDS))}</Planet>`;
  for (const name of LEFT) text += `<SpaceProp Name="${name}"/>`;
  return `<Units>${text}</Units>`;
}

const point = () => ({ x: random.number(-3000, 3000), y: random.number(-3000, 3000) });

// A campaign's battle with tactical superweapons: its planet (none, or one the database lacks, now and then), whether it
// is destroyed already, the team defending it (now and then none the battle has) and the map's targets, some of
// another type; and the superweapons the map places, put among its objects.
export function tswSetup(teams, ids, mapObjects) {
  for (let count = random.whole(1, 3); count > 0; count--)
    mapObjects.push({ type: cased(random.pick(SUPERWEAPONS)), player: random.pick([...ids, ...ids, -1]), ...point(),
      z: random.pick([0, 0, 120, -60]), heading: random.number(-4, 4), roll: 0, pitch: 0, mapIndex: mapObjects.length });
  return {
    planet: random.pick([...PLANETS, PLANETS[0], 'Missing', null]),
    destroyed: random.chance(0.15),
    defender: random.chance(0.5) ? random.whole(0, teams.length) : null,
    targets: Array.from({ length: random.pick([0, 1, 1, 1, 2, 3]) }, () => ({
      type: cased(random.pick([...TARGETS, ...TARGETS, TARGETS[0], 'Boom0', 'Missing'])),
      ...point(),
      z: random.pick([0, 0, 200, -150]),
      rotation: [random.pick([0, 0, 30]), random.pick([0, -45]), random.pick([0, 90, 12.5])],
      scale: random.pick([1, 1, 2, 0.5])
    }))
  };
}

// A step about tactical superweapons, by their place among the manager's counted round: a player's order (by their
// number, or the superweapon's own), a fire or a close asked at once, as scripts ask, or one taken off the map, as a
// script takes it; or one made, from hyperspace now and then; then, most often, turns. Now and then one is ordered to
// close and, once it has had the time, to fire.
export function tswStep(owners) {
  const order = () => ({ tsw: random.pick(['command', 'command', 'command', 'fire', 'approach', 'kill']),
    unit: random.whole(0, 3), own: random.chance(0.8), player: random.pick(owners) });
  const after = () => (random.chance(0.85) ? [{ turn: random.pick([0.1, 0.5]), times: random.whole(5, 90) }] : []);
  if (random.chance(0.15))
    return [{ player: random.pick(owners), type: cased(random.pick(SUPERWEAPONS)), ...point(),
      heading: random.number(-4, 4), jump: random.chance() }, ...after()];
  if (random.chance(0.3)) {
    const unit = random.whole(0, 3);
    return [{ tsw: 'command', unit, own: true }, { turn: 0.1, times: random.whole(20, 120) },
      { tsw: 'command', unit, own: true }, { turn: 0.1, times: random.whole(10, 120) }];
  }
  return [order(), ...(random.chance(0.3) ? [order()] : []), ...after()];
}

// The manager installed as the battle thread installs it: its hooks told what they are asked, the planet destroyed by
// the battle itself (whether it wins is a campaign's: it never does here), the map's targets in their order unless the
// planet is destroyed, and the live units added; with the port's mends.
export function installTsw(w, m, db, tsw) {
  if (!m.tsw) return;
  const told = (w.tswEvents = []),
    planetType = m.tsw.planet ? db.type(m.tsw.planet) : null,
    planet = planetType ? { type: planetType, destroyed: m.tsw.destroyed } : null;
  const manager = new tsw.TacticalSuperweapons(w, {
    planet,
    defender: m.tsw.defender === null ? null : w.teams[m.tsw.defender],
    destroyPlanet: u => {
      if (planet && !planet.destroyed) {
        planet.destroyed = true;
        told.push(['planet', u.id]);
      }
      return false;
    },
    replace: (type, at, explosion) => told.push(['replace', type.name, transformOf(at), !!explosion]),
    music: name => told.push(['music', name]),
    voice: (unit, threshold) => told.push(['voice', unit.id, threshold]),
    requestVictory: () => told.push(['victory']),
    resetHUD: () => told.push(['reset']),
    camera: (unit, target) => told.push(['camera', unit.id, manager.targets.indexOf(target)])
  });
  w.tacticalSuperweapons = manager;
  for (const o of m.tsw.targets) {
    const type = db.type(o.type);
    if (!type || !tsw.isSuperweaponTarget(type) || manager.planet?.destroyed) continue;
    const index = manager.targets.length;
    manager.addTarget({ type, owner: 'Neutral', x: o.x, y: o.y, z: o.z, rotation: o.rotation.slice(), scale: o.scale,
      dead: false, remove: () => told.push(['gone', index]) });
  }
  for (const u of w.units) if (!u.dead) manager.add(u);
  mendTsw(manager);
}

const transformOf = at => [at.x, at.y, at.z, ...at.rotation, at.scale].map(encode);

// The port's mends (`bible/Systems/Space.md`, tactical superweapons): a defender in range at once knows its target's
// type, so that what the target leaves is put down; a fallen superweapon neither closes nor fires; and a firing whose
// superweapon is dead or whose target fell before it fired ends as a finished one does, its controls reset, its music
// stopped and the victory no longer held back.
function mendTsw(manager) {
  for (const name of ['approach', 'fire']) {
    const asked = manager[name].bind(manager);
    manager[name] = unit => {
      if (!unit.dead) return asked(unit);
      manager.fallen = (manager.fallen || 0) + 1;
      return false;
    };
  }
  const initialize = manager.initialize.bind(manager);
  manager.initialize = r => {
    initialize(r);
    if (r.state === 4 && r.target && !r.targetType) r.targetType = r.target.type;
  };
  const fire = manager.fire.bind(manager);
  manager.fire = unit => {
    const fired = fire(unit);
    if (fired) manager.record(unit).holding = true;
    return fired;
  };
  const update = manager.update.bind(manager);
  manager.update = () => {
    const before = new Map(manager.units.map(u => [u, manager.record(u).state]));
    update();
    for (const u of manager.units) {
      const r = manager.record(u);
      if (!u.dead && before.get(u) === 13) r.holding = false;
      if (!r.holding || !(r.state === 0 || u.dead)) continue;
      r.holding = false;
      if (manager.disableDepth > 0) manager.disableDepth--;
      manager.resetHUD();
      manager.music('');
      manager.mended = (manager.mended || 0) + 1;
    }
  };
}

// A step about tactical superweapons: whether the step was one. What a fire or a close answers is kept.
export function takeTsw(w, step, byId) {
  if (step.tsw === undefined) return false;
  const manager = w.tacticalSuperweapons,
    units = manager ? manager.units : [];
  if (!units.length) return true;
  const u = units[step.unit % units.length];
  if (step.tsw === 'command') manager.command(u, step.own ? u.player : byId(step.player), false);
  else if (step.tsw === 'kill') u.dead = true;
  else (w.tswAnswers ??= []).push(step.tsw === 'fire' ? manager.fire(u) : manager.approach(u));
  return true;
}

// What the answer keeps of the manager, none where the battle has none.
export function tswOf(w) {
  const m = w.tacticalSuperweapons;
  if (!m) return null;
  return {
    planet: m.planet ? m.planet.destroyed : null,
    numbers: [m.disableDepth, m.frame],
    destroyed: m.destroyed,
    destroyer: m.destroyer ? m.destroyer.id : null,
    records: m.units.map(u => {
      const r = m.record(u);
      return { unit: u.id, state: r.state, initialized: r.initialized, holding: !!r.holding,
        target: r.target ? m.targets.indexOf(r.target) : null, targetType: r.targetType ? r.targetType.name : null,
        numbers: [r.speed, r.acceleration, r.left, r.previousDistance].map(encode),
        transform: r.transform ? transformOf(r.transform) : null };
    }),
    targets: m.targets.map(t => ({ type: t.type.name, numbers: transformOf(t), dead: t.dead })),
    commands: m.events.map(e => [e.unit.id, e.player ? e.player.id : null, e.command]),
    answers: w.tswAnswers || [],
    events: w.tswEvents.map(e => e.map(v => (typeof v === 'number' ? encode(v) : v)))
  };
}

// The tally: battles with superweapons, superweapons, targets, orders, closings, firings, targets destroyed, planets
// destroyed, warnings, what was left, firings cut short, superweapons still firing at the end, and fallen ones asked to
// close or fire.
export function tallyTsw(tally, w) {
  const m = w.tacticalSuperweapons;
  if (!m) return;
  const told = name => w.tswEvents.filter(e => e[0] === name).length;
  tally.tsw.battles++;
  tally.tsw.superweapons += m.units.length;
  tally.tsw.targets += m.targets.length;
  tally.tsw.closing += m.units.filter(u => [2, 3].includes(m.record(u).state)).length;
  tally.tsw.inRange += m.units.filter(u => m.record(u).state === 4).length;
  tally.tsw.firing += m.units.filter(u => m.record(u).state >= 5).length;
  tally.tsw.fired += told('camera');
  tally.tsw.destroyed += told('gone');
  tally.tsw.planets += told('planet');
  tally.tsw.voices += told('voice');
  tally.tsw.left += told('replace');
  tally.tsw.done += told('reset') - (m.mended || 0);
  tally.tsw.cutShort += m.mended || 0;
  tally.tsw.fallen += m.fallen || 0;
}
