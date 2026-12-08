// Random texts through V8's own `Number`, `parseFloat` and `parseInt`: decimal numbers with every part and sign, the
// infinities, whole numbers in hexadecimal, octal and binary, long ones rounded by their last digits, whole numbers
// behind long runs of zeros and about 309 digits long, JavaScript's white space round them, and texts that are almost
// numbers.
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const SPACES = [...'\t\n\v\f\r          　﻿'];
// Characters that are not JavaScript's white space, some of them white space elsewhere.
const STRANGERS = [...'​᠎\u0085x_,.e+-é١0'];
const DECIMAL = '0123456789';
const RADIXES = [
  ['0x', '0123456789abcdefABCDEF', 4],
  ['0X', '0123456789abcdef', 4],
  ['0o', '01234567', 3],
  ['0O', '01234567', 3],
  ['0b', '01', 1],
  ['0B', '01', 1]
];

const digits = (count, set = DECIMAL) => Array.from({ length: count }, () => random.pick([...set])).join('');
const length = () => random.pick([0, 1, 1, 2, random.whole(1, 25), random.whole(1, 25), random.whole(20, 800)]);
const sign = () => random.pick(['', '', '', '-', '+']);

function decimal() {
  let text = sign() + digits(length());
  if (random.chance(0.5)) text += '.' + digits(length());
  if (random.chance(0.4)) text += random.pick(['e', 'E']) + random.pick(['', '+', '-']) + digits(random.pick([random.whole(0, 4), random.whole(0, 4), random.whole(15, 25)]));
  return text;
}

// A whole number in a power-of-two radix, often a little past a double's 53 bits, where its tail decides the rounding.
function radixed() {
  const [prefix, set, width] = random.pick(RADIXES);
  if (random.chance(0.5)) return prefix + digits(length(), set);
  const bits = random.chance(0.2) ? '1'.repeat(random.whole(53, 60)) : '1' + digits(random.whole(52, 64), '01');
  const tail = random.pick(['1' + '0'.repeat(random.whole(0, 12)), '0' + '1'.repeat(random.whole(0, 12)), digits(8, '01')]);
  let whole = bits + tail;
  whole = '0'.repeat((width - (whole.length % width)) % width) + whole;
  const chunks = whole.match(new RegExp('.{' + width + '}', 'g')).map(chunk => parseInt(chunk, 2).toString(2 ** width));
  return random.pick(['', '', '-', '+']) + prefix + chunks.join('');
}

// A whole number behind a run of zeros, or of about the digits past which a double is infinite.
const padded = () => {
  const signed = sign() + '0'.repeat(random.pick([0, random.whole(1, 400)]));
  return signed + digits(random.pick([random.whole(1, 30), random.whole(300, 320)]));
};

const infinite = () => random.pick(['Infinity', '+Infinity', '-Infinity', 'infinity', 'INFINITY', 'Infinit', 'inf', 'NaN']);

// Halfway between two doubles, or as near as decimal digits put it: 2^53 and up, written out.
const halfway = () => (2 ** random.whole(53, 70) + random.whole(0, 9)).toString() + random.pick(['', '.5', '.0', '.4999']);

function mangled(text) {
  const at = random.whole(0, text.length);
  switch (random.whole(0, 2)) {
    case 0:
      return text.slice(0, at) + random.pick(STRANGERS) + text.slice(at);
    case 1:
      return text.slice(0, at) + text.slice(at + 1);
    default:
      return text.slice(0, at) + text.slice(at, at + 1).repeat(2) + text.slice(at + 1);
  }
}

const spaces = () => Array.from({ length: random.pick([0, 0, 0, 1, random.whole(1, 4)]) }, () => random.pick(SPACES)).join('');

const cases = [];
const tally = { numbers: 0, notNumbers: 0, infinite: 0, zeros: 0 };
for (let made = 0; made < Number(given.count); made++) {
  let text = random.pick([decimal, decimal, decimal, radixed, radixed, infinite, halfway, padded])();
  if (random.chance(0.15)) text = mangled(text);
  text = spaces() + text + spaces();
  if (random.chance(0.02)) text = random.pick(['', spaces(), random.pick(STRANGERS)]);
  const read = Number(text);
  if (Number.isNaN(read)) tally.notNumbers++;
  else if (!Number.isFinite(read)) tally.infinite++;
  else if (read === 0) tally.zeros++;
  else tally.numbers++;
  cases.push({ text, out: encode(read), float: encode(parseFloat(text)), whole: encode(parseInt(text, 10)) });
}

write(given, cases, tally);
