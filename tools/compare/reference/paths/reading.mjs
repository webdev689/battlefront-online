// What the Pathfinder reads of the game's data, through the reference's own code: its constants (`Pathfinder`'s
// constructor, on a GameConstants of random values), a type's layers (`layerMask`), a structure's obstacle offset
// (`offsetOf`) and how far a ship or structure reaches (`PathCore`'s `ext`). Values are texts as the game's files can
// hold them, some given twice, some by the type the unit is a variant of.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
// pathfind.js loads its WebAssembly search unless the page says not to; Node has no route threads to start.
globalThis.location = { search: '?nowasm' };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { ObjType, db } = await load('gamedata.js');
const { Pathfinder, layerMask } = await load('game/pathfind.js');

const CONSTANTS = [
  'SpacePathfindMaxExpansions', 'CurrentPathCostCoefficientSpace', 'MinObstacleCostSpace', 'XYExpansionDistanceSpace',
  'MaxRotationsSpace', 'SpacePathingTries', 'SpacePathFailureMaxExpansionsCoefficient',
  'SpacePathFailureRotationExpansionIncrement', 'SpacePathFailureForwardExpansionIncrement',
  'OccupationRadiusCoefficientSpace', 'SpaceStaticObstacleAvoidanceBonusDistance', 'WaitOperatorCostCoefficient',
  'WaitOperatorBaseFrameTime', 'WaitOperatorSpeedCoefficient', 'SpacePathFailureDistanceCutoffCoefficient',
  'OffMapCostPenalty', 'SpaceObjectTrackingInterval', 'SpaceObjectTrackingTreeCount', 'SpecialAlignedOperatorBonus',
  'MatchFacingDeltaSpace', 'FinalFacing180Penalty', 'DestinationSearchRadiusIncrementSpace'
];
const K = ['maxExp', 'coef', 'minObs', 'xy', 'rots', 'tries', 'expGrow', 'rotInc', 'fwdInc', 'occR', 'staticBonus',
  'waitCost', 'waitDist', 'slowK', 'cutK', 'offMap', 'horizon', 'alignK', 'matchFace', 'pen180'];
// The game's files are read as windows-1252, with no character references: white space of its own and Latin letters.
const SPACES = [' ', ' ', '\t', '\n', '\r', '\v', '\f', ' '];
const ODD = ['0', '-0', '+0', '0.0', '1e3', '2.5E-1', '.5', '5.', '+7', '1e400', '-1e400', 'Infinity', '-Infinity',
  'NaN', '', 'abc', '12abc', '0x1A', '-0x1A', '0b11', '1,5', '- 3', '1e', 'e5', '1_000', ' ', '½'];
const LAYERS = ['CORVETTE', 'corvette', 'Frigate', 'FRIGATE', 'capital', 'Capital', 'SUPERCAPITAL', 'SuperCapital',
  'fighter', 'frigates', 'CAPITALS', '', 'ßupercapital', 'ÿ', 'µ'];
const LAYER_SEPARATORS = ['|', ',', ' | ', ', ', ' ', '\t', ' ', '||', ',,', ';', '/', '_', '\n'];
const OFFSET_SEPARATORS = [',', ', ', ' ', '\t', ',,', ' , ', ' ', ';', '\r\n'];

const spaces = () => (random.chance(0.8) ? '' : Array.from({ length: random.whole(1, 2) }, () => random.pick(SPACES)).join(''));
const numberText = () =>
  random.pick([
    () => String(random.whole(-50, 5000)),
    () => String(random.number(-10, 10)),
    () => random.number(-1000, 1000).toFixed(random.whole(0, 3)),
    () => random.pick(ODD)
  ])();
const listed = (words, separators) => {
  const text = Array.from({ length: random.whole(1, 4) }, words).join(random.pick(separators));
  return (random.chance(0.1) ? random.pick(separators) : '') + text + (random.chance(0.1) ? random.pick(separators) : '');
};
const tags = {
  Space_Layer: () => listed(() => random.pick(LAYERS), LAYER_SEPARATORS),
  Space_Obstacle_Offset: () => listed(() => (random.chance(0.7) ? String(random.whole(-200, 200)) : numberText()), OFFSET_SEPARATORS),
  Scale_Factor: () => (random.chance(0.5) ? String(random.pick([1, 2, 0.5, 1.25, 3.7])) : numberText()),
  Custom_Hard_XExtent: () => (random.chance(0.6) ? String(random.whole(1, 400)) : numberText()),
  Custom_Hard_YExtent: () => (random.chance(0.6) ? String(random.whole(1, 400)) : numberText()),
  Custom_Soft_Footprint_Radius: () => (random.chance(0.6) ? String(random.whole(1, 400)) : numberText()),
  Space_Obstacle_Radius: () => (random.chance(0.6) ? String(random.whole(1, 400)) : numberText())
};
// A tag as a file may write it, in any case.
const written = tag => random.pick([tag, tag, tag.toLowerCase(), tag.toUpperCase()]);
const value = make => spaces() + make() + spaces();

// Each tag with a value or two, or none, as the file lists them: [tag, text].
function values(names, make, chance) {
  const list = [];
  for (const name of names) {
    if (!random.chance(chance)) continue;
    list.push([written(name), value(() => make(name))]);
    if (random.chance(0.1)) list.push([written(name), value(() => make(name))]);
  }
  return list;
}

// An object of the reference's own kind holding the values as the game's reader leaves them: trimmed, last one read.
function objectOf(tag, name, list) {
  const object = new ObjType(tag, name);
  for (const [key, text] of list) {
    const lower = key.toLowerCase();
    if (!object.props.has(lower)) object.props.set(lower, []);
    object.props.get(lower).push(text.trim());
  }
  return object;
}

const odd = [NaN, 0, -0, Infinity];
function body() {
  const corner = (low, high) => ({ x: random.number(low, high, 0.04, odd), y: random.number(low, high, 0.04, odd) });
  return {
    isStructure: random.chance(0.35),
    scale: random.pick([undefined, undefined, NaN, 0, -0, 1, random.number(0.1, 5), -random.number(0.1, 3), Infinity]),
    box: random.chance(0.6) ? { min: corner(-500, 50), max: corner(-50, 500) } : null,
    extBox: random.chance(0.5) ? [random.number(0, 300, 0.05, odd), random.number(0, 300, 0.05, odd), 1] : undefined,
    radius: random.pick([undefined, 0, NaN, -5, random.number(1, 500), random.number(1, 500)])
  };
}

const cases = [];
const tally = { structures: 0, variants: 0, offsets: 0, allLayers: 0, ringsAtLeast10: 0 };
const pathfinder = () => new Pathfinder({ solid: [] });
for (let made = 0; made < Number(given.count); made++) {
  const constants = values(CONSTANTS, numberText, random.pick([0.1, 0.5, 0.9]));
  db.constants = objectOf('GameConstants', 'GameConstants', constants);
  const finder = pathfinder();
  const names = Object.keys(tags);
  const unit = values(names, name => tags[name](), 0.6);
  const base = random.chance(0.3) ? values(names, name => tags[name](), 0.6) : null;
  const type = objectOf('SpaceUnit', 'Unit', unit);
  if (base) type.parent = objectOf('SpaceUnit', 'Base', base);
  const shape = body();
  const object = {
    type,
    isStructure: shape.isStructure,
    scale: shape.scale,
    model: shape.box ? { box: shape.box } : random.chance(0.2) ? {} : undefined,
    extBox: shape.extBox,
    radius: shape.radius
  };
  const offset = finder.offsetOf({ type, scale: shape.scale });
  const reach = finder.ext(object);
  const layer = layerMask(type);
  tally.structures += shape.isStructure ? 1 : 0;
  tally.variants += base ? 1 : 0;
  tally.offsets += offset ? 1 : 0;
  tally.allLayers += layer === 15 ? 1 : 0;
  tally.ringsAtLeast10 += finder.ringStep === 10 ? 1 : 0;
  const box = shape.box;
  cases.push({
    constants,
    unit,
    base,
    body: {
      structure: shape.isStructure,
      scale: encode(shape.scale),
      modelBox: box ? [encodeAll([box.min.x, box.min.y]), encodeAll([box.max.x, box.max.y])] : null,
      collisionHalf: shape.extBox ? encodeAll(shape.extBox.slice(0, 2)) : null,
      radius: encode(shape.radius)
    },
    out: {
      constants: encodeAll(K.map(key => finder.K[key])),
      ringStep: encode(finder.ringStep),
      layer,
      offset: offset ? encodeAll(offset) : null,
      extent: encodeAll([reach.ax, reach.sd, reach.r])
    }
  });
}

write(given, cases, tally);
