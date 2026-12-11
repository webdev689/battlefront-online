// Fields, for the space world's comparison (`sim.js`'s `addField`, `updateFields`, `inIonStorm`, `hazardous`,
// `inHazard` and `clearOf`): their types, asteroid fields, nebulae and ion storms of every mix, and types of none;
// the map's fields, made from them where units stand as the page's `placeMap` makes them (`addField`), and set down
// as the battle thread's `setUp` sets them; what a unit's turns among them left on it, and whether each field harms
// it and where it would stand clear of them; the world's fields; and the tally. Every value is drawn from the stream
// `useFieldRandom` gives.

import { encode } from '../common.mjs';

let random;
export const useFieldRandom = given => {
  random = given;
};

const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'No', 'false', '0', '', 'oui'];
const FIELDS = ['Field0', 'Field1', 'Field2', 'Field3'];
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const some = (chance, tag, text) => (random.chance(chance) ? `<${tag}>${text()}</${tag}>` : '');

// The field types: each now and then more than one kind, or none, its reach often within a unit's spread, now and
// then 0, below it or not a number. The reference files each field by the cells of 1,024 its reach touches, so a
// reach is never so far that it would take ages.
export function fieldFile() {
  let text = '';
  for (const name of FIELDS) {
    let inner = '';
    const kinds = ['Is_Asteroid_Field', 'Is_Nebula', 'Is_Ion_Storm'],
      main = random.pick(kinds);
    for (const tag of kinds)
      inner += tag === main ? some(0.9, tag, () => random.pick(['yes', 'Yes', 'true', 'no']))
        : some(0.15, tag, () => random.pick(WORDS));
    inner += some(0.9, 'Space_Obstacle_Radius', () => random.pick(['300', '600', '1200', '2000', '0', '-5', 'x']));
    inner += some(0.3, 'Is_Visible_On_Radar', () => random.pick(WORDS));
    text += `<SpaceProp Name="${name}">${inner}</SpaceProp>`;
  }
  return text;
}

// The constants fields read.
export function fieldConstants() {
  let inner = some(0.3, 'Nebula_Ability_Disable_Time', () => random.pick(['5', '0', '1', '12', 'x']));
  inner += some(0.3, 'Asteroid_Field_Damage_Rate', () => random.pick(['0.2', '0', '1', '0.5', 'x']));
  inner += some(0.3, 'Asteroid_Field_Damage', () => random.pick(['20', '0', '150', '5', 'x']));
  inner += some(0.3, 'Ion_Storm_Shield_Disable_Time', () => random.pick(['5', '0', '1', '20', 'x']));
  return inner;
}

// The map's fields, in the map's order: about where its objects stand, now and then of a type of none or a ship's,
// at scales that make none, shrink and grow them. Now and then none at all.
export function fieldsSetup(ships, mapObjects) {
  if (random.chance(0.35)) return [];
  return Array.from({ length: random.whole(1, 6) }, () => {
    const near = mapObjects.length && random.chance(0.6) ? random.pick(mapObjects) : null;
    return {
      type: cased(random.chance(0.15) ? random.pick(ships) : random.pick(FIELDS)),
      x: (near ? near.x : 0) + random.number(-800, 800),
      y: (near ? near.y : 0) + random.number(-800, 800),
      scale: random.pick([1, 1, 1, 0.5, 2, 0, -1, NaN])
    };
  });
}

// A field set down over a unit, by its place or the first standing that asteroids harm (-1), as the world allows one
// added at any time, the one asteroids harm then sent off across it, then turns: units in fields that move, and
// asteroids striking them, are otherwise rare.
export const fieldStep = () => [
  { ...(random.chance(0.5) ? { fieldAt: -1, go: [random.number(-600, 600), random.number(-600, 600)] }
    : { fieldAt: random.whole(0, 12) }), type: cased(random.pick(FIELDS)), scale: random.pick([1, 0.5, 2]) },
  { turn: random.pick([1 / 30, 0.25, 0.5]), times: random.whole(5, 40) }
];

// A field set down over a unit, and the unit sent off, where the step is one.
export function takeField(w, step, db, orders) {
  if (step.fieldAt === undefined) return false;
  const u = step.fieldAt < 0 ? w.units.find(o => !o.dead && o.asteroidDamage) : w.units[step.fieldAt],
    type = db.type(step.type);
  if (u && type) w.addField(type, u.x, u.y, step.scale);
  if (u && step.go) orders.orderMove([u], u.x + step.go[0], u.y + step.go[1], false, false, false, 0, false);
  return true;
}

// The fields as the page makes them and the battle thread sets them down.
export function placeFields(w, m, db) {
  // Asteroids' strikes counted for the tally.
  const damage = w.damage.bind(w);
  w.damage = (target, amount, opts) => {
    if (opts && opts.damageType === 'Damage_Asteroid') w.asteroidHits = (w.asteroidHits || 0) + 1;
    return damage(target, amount, opts);
  };
  for (const f of m.fields) {
    const type = db.type(f.type);
    if (type) w.addField(type, f.x, f.y, f.scale);
  }
}

export const fieldsOf = w => w.fields.map(f => [...[f.x, f.y, f.r].map(encode), f.asteroid, f.nebula, f.ion]);

// What a unit's turns among the fields left on it; whether it stands in a field that harms it; and where it would
// stand clear of them from a point beside it, for each of a few kinds of field it may pass.
export const inFields = u => ({
  flags: [!!u.inAsteroids, !!u.inNebula, !!u.inIon, u.world.inHazard(u)],
  numbers: [u.fieldTimer ?? NaN, u.abilityLock ?? 0, u.ionStormAt, u.asteroidFx ?? NaN].map(encode),
  clear: [0, 4, 8, 28].map(through => {
    const at = u.world.clearOf(u, u.x + 120, u.y - 60, through);
    return [at.x, at.y].map(encode);
  })
});

// Whether a squadron stands in a field that harms it, and where it would stand clear of them from a point beside it.
export const squadInFields = s => ({
  hazard: s.world.inHazard(s),
  clear: [0, 4].map(through => {
    const at = s.world.clearOf(s, s.x - 90, s.y + 40, through);
    return [at.x, at.y].map(encode);
  })
});

// How often units stood in each kind of field, were held by a nebula and held by an ion storm, stood in harm and were
// struck by asteroids; how many strikes there were, and uses refused for a nebula or an ion storm; how many fields
// were set down and how many the setup asked for.
export function tallyFields(tally, w, m, uses) {
  const t = (tally.fields ||= { asked: 0, made: 0, asteroids: 0, nebulae: 0, ions: 0, locked: 0, storms: 0, harmed: 0,
    struck: 0, hits: 0, refused: 0 });
  const refusals = ['Abilities do not work inside a nebula', 'Abilities are still recovering from the nebula',
    'Shields do not work inside an ion storm'];
  t.asked += m.fields.length;
  t.hits += w.asteroidHits || 0;
  t.refused += uses.filter(answer => refusals.includes(answer)).length;
  t.made += w.fields.length;
  for (const u of w.units) {
    t.asteroids += u.inAsteroids ? 1 : 0;
    t.nebulae += u.inNebula ? 1 : 0;
    t.ions += u.inIon ? 1 : 0;
    t.locked += (u.abilityLock || 0) > w.time ? 1 : 0;
    t.storms += w.inIonStorm(u) ? 1 : 0;
    t.harmed += w.inHazard(u) ? 1 : 0;
    t.struck += u.asteroidFx !== undefined ? 1 : 0;
  }
}
