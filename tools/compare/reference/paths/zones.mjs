// Routes between a land map's AI zones through the reference's own `LandZonePaths` (`landzones.js`): random zones of
// one to 30, at places alike and not, with values by name and links to zones there and not, of every kind and none;
// routes asked between them and from or to zones not there, with thresholds, weights, link masks, dearer kinds of link,
// hints from the zones' values (names every object answers to among them) and threat in the zones, odd threats too;
// and the zones reached from one without crossing a threat.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const { LandZonePaths } = await import(pathToFileURL(join(given.reference, 'public/js/game/landzones.js')).href);

const FLAGS = [0, 1, 1, 2, 4, 5, 8, 3, 2 ** 31, 2 ** 32 - 1];
const NAMES = ['cover', 'value', 'Height', 'constructor', '1', 'toString'];
const PLACES = [0, 100, 250.5, -40, 1e6, -0];
// Places on a grid now and then, so that routes tie.
const place = () => (random.chance(0.3) ? random.pick(PLACES) : random.chance(0.3) ? random.whole(0, 4) * 100
  : random.number(-500, 2000));

function zonesOf() {
  const count = random.whole(1, 30);
  return Array.from({ length: count }, (_, index) => {
    const props = {};
    for (const name of NAMES) if (random.chance(0.3) && name !== 'constructor' && name !== 'toString') props[name] = random.whole(-5, 20);
    const links = Array.from({ length: random.whole(0, 5) }, () =>
      ({ to: random.chance(0.9) ? random.whole(0, count - 1) : random.whole(count, count + 3), flags: random.pick(FLAGS) }));
    return { index, name: `Z${index}`, x: place(), y: place(), z: random.chance(0.7) ? 0 : place(), cells: new Uint32Array(0),
      props, links };
  });
}

const threatsOf = count => Array.from({ length: count }, () =>
  (random.chance(0.6) ? 0 : random.pick([1, 5, 20, 100, 1e20, -3, NaN, random.number(0, 50)])));

const cases = [];
const tally = { zones: 0, routes: 0, found: 0, longest: 0, reaches: 0, reached: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const zones = zonesOf();
  const paths = new LandZonePaths(zones);
  const zoneOrNot = () => (random.chance(0.95) ? random.whole(0, zones.length - 1) : -1);
  const asks = [];
  for (let count = random.whole(1, 8); count > 0; count--) {
    const threats = random.chance(0.5) ? threatsOf(zones.length) : null;
    const threat = threats && (zone => threats[zones.indexOf(zone)]);
    const threshold = random.pick([undefined, null, 10, 50, 1, 0, -1]);
    const from = zoneOrNot();
    const fromZone = from < 0 ? { x: 0, y: 0, z: 0 } : zones[from];
    if (random.chance(0.7)) {
      const to = zoneOrNot();
      const toZone = to < 0 ? { x: 0, y: 0, z: 0 } : zones[to];
      const opt = {
        threshold, threat: threat || undefined,
        weight: random.pick([undefined, 1, 0.5, 3]),
        linkMask: random.pick([undefined, -1, 1, 4, 3, 2 ** 32 - 1, -2]),
        linkFactors: random.chance(0.4) ? [{ flags: random.pick(FLAGS), by: random.pick([2, 0.5, 10]) }] : undefined,
        hints: random.chance(0.4) ? [{ name: random.pick(NAMES), base: random.pick([undefined, 0, 3, NaN]),
          weight: random.pick([0.1, 1, -0.05]) }] : undefined
      };
      const way = paths.route(fromZone, toZone, opt);
      tally.routes++;
      if (way) tally.found++;
      tally.longest = Math.max(tally.longest, way ? way.length : 0);
      asks.push({ kind: 'route', from, to, threats: threats && threats.map(encode), threshold: threshold ?? null,
        weight: opt.weight ?? null, linkMask: opt.linkMask ?? null,
        linkFactors: (opt.linkFactors || []).map(factor => [factor.flags, factor.by]),
        hints: (opt.hints || []).map(hint => [hint.name, encode(hint.base), hint.weight]),
        way: way && way.map(zone => zones.indexOf(zone)), cost: way && encode(way.cost) });
    } else {
      const reached = paths.reach(fromZone, { threshold, threat: threat || undefined });
      tally.reaches++;
      tally.reached += reached.length;
      asks.push({ kind: 'reach', from, threats: threats && threats.map(encode), threshold: threshold ?? null,
        reached: reached.map(zone => zones.indexOf(zone)) });
    }
  }
  tally.zones += zones.length;
  cases.push({ zones: zones.map(zone => ({ x: encode(zone.x), y: encode(zone.y), z: encode(zone.z), props: Object.entries(zone.props),
    links: zone.links.map(link => [link.to, link.flags]) })), asks });
}

write(given, cases, tally);
