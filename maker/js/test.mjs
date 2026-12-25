// The shared check, see maker/test/expected.txt:   npm test
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { make, MakerError } from './mascaron-maker.js';

const home = new URL('../../', import.meta.url), expected = readFileSync(new URL('maker/test/expected.txt', home), 'utf8').split('\n');
const same = (name, face) => { const sum = createHash('sha256').update(face.masc).digest('hex'); assert(expected.includes(`${name} ${sum}`), `${name}: ${sum} is not what is expected`); };

let ticks = 0; const clock = setInterval(() => ticks++, 20);
const plain = await make(new URL('tests/head.jpg', home));
clearInterval(clock); assert(ticks > 10, 'The maker must not hold up everything else');
assert(plain.dots > 14000 && plain.height > 400);
same('plain', plain);
same('options', await make(readFileSync(new URL('tests/head.jpg', home)), { name: 'Ana', eyes: 'green', nose: -3, dots: 8000, keepHair: true, keepExpression: true }));

const pixels = { data: readFileSync(new URL('maker/test/head.rgba', home)), width: 100, height: 100 };
await assert.rejects(make(pixels), e => e instanceof MakerError && e.canForce && e.message.includes('pixels tall'));
const forced = await make(pixels, { force: true });
assert.equal(forced.notes.length, 1);
same('pixels', forced);
await assert.rejects(make(new Uint8Array(3)), e => e instanceof MakerError && !e.canForce);
await assert.rejects(make(pixels, { hat: 'red' }), TypeError);
console.log('JavaScript maker: same faces');
