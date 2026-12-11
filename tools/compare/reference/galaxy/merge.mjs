// The turn's tidying of fleets through the reference's own `galactic.js` `mergeFleets` and `sweepEmptyFleets`, read
// from its source as methods of a stand-in game with no views: fleets of owners alike but for case, none or null, in
// slots or none, in orbit, in jumps and nowhere, with units or none; then each step merging or sweeping them.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Random, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const method = name => new Function(source.match(new RegExp(`\\n {2}${name}\\(\\) \\{\\n([\\s\\S]*?)\\n {2}\\}\\n`))[1]);
const merge = method('mergeFleets'), sweep = method('sweepEmptyFleets');

const owner = () => random.pick(['Empire', 'Rebel', 'empire', null]);
const dump = g => g.fleets.map(f => [f.planet, f.owner ?? null, f.slot ?? null, !!f.leg, f.units.slice()]);
const cases = [];
const tally = { steps: 0, merged: 0, swept: 0 };
let id = 0;
for (let made = 0; made < Number(given.count); made++) {
  const fleets = Array.from({ length: random.whole(0, 8) }, () => ({ planet: random.pick([-1, 0, 1, 2]), owner: owner(),
    slot: random.pick([null, 0, 1, 2]), leg: random.chance(0.15), units: Array.from({ length: random.whole(0, 3) }, () => id++) }));
  const game = { galaxy: { fleets: fleets.map(f => ({ ...f, ...(f.slot === null ? { slot: undefined } : {}), leg: f.leg ? {} : null, units: f.units.slice() })) },
    fleetViews: new Map(), scene: { remove() {} } };
  const steps = Array.from({ length: random.whole(1, 3) }, () => {
    const op = random.pick(['merge', 'sweep']), before = game.galaxy.fleets.length;
    (op === 'merge' ? merge : sweep).call(game);
    tally[op === 'merge' ? 'merged' : 'swept'] += before - game.galaxy.fleets.length;
    return { op, after: dump(game.galaxy) };
  });
  tally.steps += steps.length;
  cases.push({ fleets, steps });
}
write(given, cases, tally);
