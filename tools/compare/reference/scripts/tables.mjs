// The script API's tables through the reference's own files: `crc32` of random text, from ASCII names to any
// character; random runs of an `EngineHash` (ids added with their own CRCs or any, added again, deleted, tables
// set to any bucket count, as a save sets them, or midway, as the field allows), its order and size after each step; random runs of
// `StoryFlags` (restored from saved lists with repeated keys, names set, read and incremented in any case and length,
// values written as whole numbers, decimals, out of range or not numbers); and `STORY_PARAM` looked up by name.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const load = file => import(pathToFileURL(join(given.reference, 'public/js/game', file)).href);
const { EngineHash, crc32 } = await load('enginehash.js');
const { StoryFlags } = await load('storyflags.js');
const { STORY_PARAM } = await load('storyenums.js');

const NAMES = ['EVENT_', 'Rebel_Spies', 'rebel_spies', 'Plot_Kuat', 'straße', 'ﬀ_FLAG', 'İstanbul', 'ǰ', 'ΐ', 'ა', 'Ꞵ'];
const VALUES = ['0', '-0', '1', '-1', ' 7x', '2.9', '-2.9', '2147483647', '2147483648', '-2147483649', '4294967297',
  '1e21', '99999999999999999999', '9'.repeat(400), '', 'x', '+5', '0x10', '\t12', '1_000'];
const BUCKETS = [0, 1, 2, 3, 8, 16, 64, 100, 300, 512, 513, 4096];

// A character from ASCII, Latin, any of the basic plane but the surrogates, or past it.
function character() {
  const range = random.pick([[32, 126], [32, 126], [0, 0xff], [0, 0xd7ff], [0xe000, 0xffff], [0x10000, 0x10ffff]]);
  return String.fromCodePoint(random.whole(range[0], range[1]));
}

function text(longest) {
  const length = random.whole(0, longest);
  let made = random.chance(0.5) ? random.pick(NAMES) : '';
  while (made.length < length) made += random.chance(0.7) ? random.pick('ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_0123456789') : character();
  return made;
}

function hashRun(tally) {
  const hash = new EngineHash();
  const start = random.chance(0.3) ? random.pick(BUCKETS) : 8;
  hash.buckets = start;
  const large = random.chance(0.05);
  const pool = Array.from({ length: random.whole(1, large ? 700 : 120) }, () => text(12));
  const steps = [];
  // The order after every step while the table is small, else every 25th step and the last, to keep the cases small.
  let count = random.whole(1, large ? 1000 : 200);
  const shown = () => (hash.list.length <= 100 || count % 25 === 1 ? hash.order() : null);
  for (; count > 0; count--) {
    const id = random.pick(pool);
    if (random.chance(0.02)) {
      hash.buckets = random.pick(BUCKETS);
      steps.push({ kind: 'buckets', id, done: true, buckets: hash.buckets, order: shown() });
    } else if (random.chance(0.85)) {
      const crc = random.chance(0.8) ? crc32(id) : random.pick([0, 0xffffffff, random.whole(0, 0xffffffff)]);
      const added = hash.add(id, crc);
      tally.added += added ? 1 : 0;
      steps.push({ kind: 'add', id, crc, done: added, buckets: hash.buckets, order: shown() });
    } else {
      const deleted = hash.delete(id);
      tally.deleted += deleted ? 1 : 0;
      steps.push({ kind: 'delete', id, done: deleted, buckets: hash.buckets, order: shown() });
    }
  }
  return { start, steps };
}

// The key `storyflags.js` gives a whole name, so a saved list can hold a name longer than `set` keeps.
function wholeKey(name) {
  let crc = 0xffffffff;
  for (const byte of new TextEncoder().encode(name.toUpperCase())) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) crc = crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function flagsRun(tally) {
  const pool = Array.from({ length: random.whole(1, 12) }, () => text(random.chance(0.2) ? 40 : 12));
  const keys = [];
  const saved = Array.from({ length: random.pick([0, 0, 1, 3, 6]) }, () => {
    const key = random.pick([
      () => (keys.length ? random.pick(keys) : random.whole(0, 0xffffffff)),
      () => wholeKey(random.pick(pool)),
      () => random.whole(0, 0xffffffff)
    ])();
    keys.push(key);
    return [key, random.whole(-2147483648, 2147483647)];
  });
  const flags = new StoryFlags(saved);
  const name = () => {
    const chosen = random.pick(pool);
    return random.pick([chosen, chosen, chosen.toUpperCase(), chosen.toLowerCase()]);
  };
  const value = () => (random.chance(0.6) ? String(random.whole(-50, 50)) : random.pick(VALUES));
  const steps = [];
  for (let count = random.whole(1, 40); count > 0; count--) {
    const kind = random.pick(['set', 'set', 'get', 'get', 'increment', 'increment']);
    const named = name();
    if (kind === 'set') {
      const given = value();
      flags.set(named, given);
      steps.push({ kind, name: named, value: given });
    } else if (kind === 'get') {
      const got = flags.get(named);
      tally.found += got === undefined ? 0 : 1;
      steps.push({ kind, name: named, got: got ?? null });
    } else {
      const given = value();
      const done = flags.increment(named, given);
      tally.incremented += done ? 1 : 0;
      steps.push({ kind, name: named, value: given, done });
    }
  }
  return { saved, steps, snapshot: flags.snapshot() };
}

const PARAMETERS = Object.keys(STORY_PARAM);
const cases = [];
const tally = { texts: 0, added: 0, deleted: 0, found: 0, incremented: 0, parameters: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = Array.from({ length: 10 }, () => text(random.chance(0.1) ? 200 : 16));
  tally.texts += texts.length;
  const asked = Array.from({ length: 4 }, () =>
    random.pick([() => random.pick(PARAMETERS), () => random.pick(PARAMETERS).toLowerCase(), () => text(8)])()
  );
  const parameters = asked.map(name => [name, Object.hasOwn(STORY_PARAM, name) ? STORY_PARAM[name] : null]);
  tally.parameters += parameters.filter(([, value]) => value !== null).length;
  const table = made === 0 ? Object.entries(STORY_PARAM) : null;
  cases.push({ crcs: texts.map(each => [each, crc32(each)]), hash: hashRun(tally), flags: flagsRun(tally), parameters, table });
}

write(given, cases, tally);
