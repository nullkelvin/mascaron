#!/usr/bin/env node
// npx mascaron-maker portrait.jpg
import { writeFile } from 'node:fs/promises';
import { basename, extname } from 'node:path';
import { parseArgs } from 'node:util';
import { make, MakerError } from './mascaron-maker.js';

const HELP = `Turn a portrait photo into an animated 3D face made of dots.

  npx mascaron-maker portrait.jpg              writes portrait.masc
  npx mascaron-maker portrait.jpg ana.masc     or another file

  --eyes COLOUR        blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5
  --nose STEPS         size of the nose, -6 to 6
  --dots N             roughly how many visible dots (14000)
  --face N             which face, if the photo has several; 1 is the biggest
  --name NAME          name of the face
  --keep-hair          don't paint skin over hair that falls on the face
  --keep-expression    keep the photo's expression as the resting face
  --force              go on even if the photo doesn't look suitable`;

const text = { type: 'string' }, yes = { type: 'boolean' };
let given;
try {
  given = parseArgs({ allowPositionals: true, options: { eyes: text, nose: text, dots: text, face: text, name: text, 'keep-hair': yes, 'keep-expression': yes, force: yes, help: { type: 'boolean', short: 'h' } } });
} catch (e) { console.error(`${e.message}\n\n${HELP}`); process.exit(2); }
const { values: { help, ...values }, positionals: [photo, out] } = given;
if (help || !photo) { console.log(HELP); process.exit(help ? 0 : 2); }
const file = out || `${basename(photo, extname(photo))}.masc`;
try {
  const face = await make(photo, { name: basename(file, extname(file)), ...Object.fromEntries(Object.entries(values).map(([k, v]) => [k.replace(/-(.)/, (_, c) => c.toUpperCase()), v])) });
  await writeFile(file, face.masc);
  console.log(`${face.dots} dots from a face ${face.height} pixels tall${face.changes.length ? `: ${face.changes.join(', ')}` : ''}.`);
  for (const note of face.notes) console.log(`Note: ${note}`);
  console.log(`Saved ${file}`);
} catch (e) {
  console.error(e instanceof MakerError ? `${e.message}${e.canForce ? ' Add --force to try anyway.' : ''}` : e.code === 'ENOENT' ? `There is no file at ${photo}` : e);
  process.exit(1);
}
