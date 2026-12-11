// What every comparison's reference side shares: the platform's maths swapped for libm's, the reference's files
// loaded with the changes a comparison needs, a seeded random stream, and numbers written so JSON keeps them.
import { closeSync, mkdirSync, openSync, readFileSync, writeFileSync, writeSync } from 'node:fs';
import { basename, join } from 'node:path';
import { pathToFileURL } from 'node:url';

// The options `cargo xtask compare` gives, as `--name value`: libm, reference, work, seed, count and out.
export function options() {
  const given = {};
  const words = process.argv.slice(2);
  for (let index = 0; index < words.length; index += 2) given[words[index].replace(/^--/, '')] = words[index + 1];
  for (const name of ['libm', 'reference', 'work', 'seed', 'count', 'out'])
    if (given[name] === undefined) throw new Error(`--${name} is not given`);
  return given;
}

// JavaScript's sine, cosine, arc tangent, arc cosine and exponential replaced by libm's, which the port uses, so the
// two round alike.
export function useLibm(path) {
  const libm = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(path))).exports;
  Math.sin = libm.sin;
  Math.cos = libm.cos;
  Math.atan2 = libm.atan2;
  Math.acos = libm.acos;
  Math.exp = libm.exp;
}

// Reference files copied into one folder, each with its changes, then each imported; files importing each other share
// the copies. Each change must find its text exactly once, so a reference that has moved on stops the comparison.
export async function loadChanged(given, folder, files) {
  const into = join(given.work, folder);
  mkdirSync(into, { recursive: true });
  for (const [file, changes] of files) {
    let text = readFileSync(join(given.reference, file), 'utf8');
    for (const [from, to] of changes) {
      if (text.split(from).length !== 2) throw new Error(`${file}: not found exactly once: ${from}`);
      text = text.replace(from, () => to);
    }
    writeFileSync(join(into, basename(file)), text);
  }
  const modules = [];
  for (const [file] of files) modules.push(await import(pathToFileURL(join(into, basename(file))).href));
  return modules;
}

// A seeded stream (mulberry32): a seed gives the same cases on every machine.
export class Random {
  constructor(seed) {
    this.state = Number(seed) >>> 0;
  }

  next() {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let mixed = this.state;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  }

  whole(low, high) {
    return low + Math.floor(this.next() * (high - low + 1));
  }

  pick(list) {
    return list[this.whole(0, list.length - 1)];
  }

  chance(probability = 0.5) {
    return this.next() < probability;
  }

  // A number between two, or now and then (`edge` of the time) one of the odd ones.
  number(low, high, edge = 0, odd = [NaN, 0, -0]) {
    return this.next() < edge ? this.pick(odd) : low + this.next() * (high - low);
  }
}

// A value as JSON keeps it: a number not a number, -0 and the infinities as text; undefined as not a number.
export function encode(value) {
  if (typeof value === 'boolean') return value;
  if (value === undefined || Number.isNaN(value)) return 'NaN';
  if (Object.is(value, -0)) return '-0';
  if (value === Infinity) return 'Infinity';
  if (value === -Infinity) return '-Infinity';
  return value;
}

export const encodeAll = values => values.map(encode);

export function write(given, cases, tally) {
  writeFileSync(given.out, JSON.stringify(cases));
  console.log(JSON.stringify(tally));
}

// Cases written as they are made, for a comparison whose cases together are too large to hold: the same file
// `write` makes, each case pushed, and at the end the tally.
export function writer(given) {
  const file = openSync(given.out, 'w');
  let first = true;
  writeSync(file, '[');
  return {
    push(made) {
      writeSync(file, (first ? '' : ',') + JSON.stringify(made));
      first = false;
    },
    end(tally) {
      writeSync(file, ']');
      closeSync(file);
      console.log(JSON.stringify(tally));
    }
  };
}
