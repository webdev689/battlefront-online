// Random files through the reference's own `parseXML` (`xml.js`), its bytes decoded as its `fetchText` decodes them
// (windows-1252): elements nested, closed in any case or left open, attributes in each way a tag holds them,
// comments, declarations and CDATA, stray end tags, text and spacing between, bytes past ASCII, and pieces cut or
// doubled. Each tree is written as tags, attributes in the order the reference keeps them, text and children.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const { parseXML } = await import(pathToFileURL(join(given.reference, 'public/js/xml.js')).href);
const decoder = new TextDecoder('windows-1252');

const NAMES = ['a', 'b', 'Unit', 'UNIT', 'unit', 'Name', 'File', 'Tag_Name', 'x-y', 'a:b', 'é', '1', '20', '"q"', 'n',
  '0', '01', '4294967295', '__proto__', 'constructor', '#root', '#ROOT'];
const WORDS = ['X-Wing', ' 4.5 ', 'Mon Mothma', '&amp;', '&lt;', 'a > b', 'a < b', '<', '>', '/', '=', '"', "'", ''];
const SPACES = [' ', '  ', '\t', '\n', '\r\n', ''];
const HIGH = [0x80, 0x92, 0xa0, 0xe9, 0xff, 0x81, 0x9d];

const name = () => random.pick(NAMES);
const spaces = () => random.pick(SPACES);
const word = () => random.pick(WORDS);
// An attribute as a tag may hold one: quoted either way, spaced round its `=`, with no value or no quotes.
function attribute() {
  const value = random.pick([word(), name(), '']);
  return random.pick([
    () => `${name()}${spaces()}=${spaces()}"${value.replaceAll('"', '')}"`,
    () => `${name()}='${value.replaceAll("'", '')}'`,
    () => `${name()}=${value}`,
    () => name(),
    () => `="${value.replaceAll('"', '')}"`
  ])();
}
function tag() {
  let text = `<${name()}`;
  for (let count = random.pick([0, 0, 1, 1, 2, 3]); count > 0; count--)
    text += random.pick([' ', '\t', '\n']) + attribute();
  return text + spaces() + random.pick(['>', '>', '>', '/>', ' />']);
}
const close = () => `<${random.pick(['/', '/', '/ '])}${name()}${spaces()}>`;
const PIECES = [tag, tag, tag, close, close, word, word, spaces,
  () => `<!--${word()}${random.pick(['-->', '--', ''])}`,
  () => `<?xml version="1.0"${random.pick(['?>', ''])}`,
  () => `<![CDATA[${word()}<a>${random.pick([']]>', ''])}`];

// Bytes cut or doubled somewhere, now and then.
function mangled(bytes) {
  const at = random.whole(0, bytes.length);
  return random.chance()
    ? [...bytes.slice(0, at), ...bytes.slice(at + 1)]
    : [...bytes.slice(0, at), ...bytes.slice(at, at + 2), ...bytes.slice(at)];
}

// A tree as written for the port's side: its tag, attributes, text and children, a level at a time.
function written(node) {
  return { tag: node.tag, attrs: Object.entries(node.attrs), text: node.text, children: node.children.map(written) };
}

const cases = [];
const tally = { elements: 0, attributes: 0, deepest: 0, empty: 0, high: 0 };
for (let made = 0; made < Number(given.count); made++) {
  let text = '';
  for (let count = random.whole(0, 40); count > 0; count--) text += random.pick(PIECES)();
  let bytes = [...text].map(character => character.charCodeAt(0) & 0xff);
  for (let count = random.pick([0, 0, 1, 3]); count > 0; count--)
    bytes.splice(random.whole(0, bytes.length), 0, random.pick(HIGH));
  if (random.chance(0.15)) bytes = mangled(bytes);
  const tree = parseXML(decoder.decode(Uint8Array.from(bytes)));
  const count = (node, depth) => {
    tally.elements++;
    tally.attributes += Object.keys(node.attrs).length;
    tally.deepest = Math.max(tally.deepest, depth);
    node.children.forEach(child => count(child, depth + 1));
  };
  count(tree, 0);
  tally.empty += tree.children.length ? 0 : 1;
  tally.high += bytes.some(byte => byte >= 0x80) ? 1 : 0;
  cases.push({ bytes: String.fromCharCode(...bytes), tree: written(tree) });
}

write(given, cases, tally);
