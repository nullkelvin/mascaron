// Runs the web player without a screen and writes down what a face must look like at given moments: spec/tests/moments.json
//   node tools/behaviour/golden.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { read as open } from '../../players/js/mascaron.js';
const root = new URL('../../', import.meta.url), m = await open(readFileSync(new URL('faces/windswept.masc', root))), whole = (a, k) => Array.from(a, v => Math.round(v * k));
const eye = e => ({ ...e, shadow: Array.from({ length: e.shadow }, (_, i) => i) });   // the web player works with the same face as plain JSON
const face = { name: m.name, count: m.count, positions: whole(m.positions, 1000), colors: whole(m.colors, 255), normals: whole(m.normals, 100), sizes: whole(m.sizes, 100), rig: { groups: m.groups, contours: m.contours, tongue: m.tongue, eyes: { R: eye(m.eyes.R), L: eye(m.eyes.L) }, points: whole(m.points, 1000), triangles: [...m.triangles], bind: [...m.bind], shapes: Object.fromEntries(m.shapes.map((n, i) => [n, [...m.pull[i]]])) } };
const nothing = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => 1 : nothing), apply: () => nothing });
const seen = {}, gl = new Proxy({}, { get: (_, k) => (k === 'bufferSubData' ? (t, o, a) => { seen[a.length === face.count * 3 ? 'pos' : 'live'] = a; } : k === 'uniformMatrix3fv' ? (u, t, R) => { seen.R = R; } : k === 'uniform1i' ? (u, v) => { seen.move = v; } : k === 'isContextLost' ? () => false : typeof k === 'string' && /^[A-Z_0-9]+$/.test(k) ? 1 : () => 1) });
const canvas = { style: {}, clientWidth: 600, clientHeight: 600, setAttribute() {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl, getBoundingClientRect: () => ({ left: 0, top: 0, width: 600, height: 600 }) };
globalThis.document = { createElement: () => canvas, querySelectorAll: () => [], addEventListener() {}, readyState: 'complete', documentElement: {} };
globalThis.matchMedia = () => ({ matches: false }); globalThis.ResizeObserver = class { observe() {} disconnect() {} }; globalThis.requestAnimationFrame = () => 1; globalThis.cancelAnimationFrame = () => {};
const text = f => readFileSync(new URL(f, root), 'utf8');
const code = text('src/mascaron/runtime/face.template.js').replace('/*SPEECH*/', () => text('src/mascaron/runtime/speech.js').replace('new Language(ENGLISH)', () => `new Language(${text('src/mascaron/data/english.json')})`)).replace('/*NAME*/', '"f"').replace('/*DATA*/', () => 'FACE');
globalThis.window = globalThis; const module = {}; new Function('FACE', 'module', code).call(globalThis, face, module); const M = globalThis.Mascaron;
const lines = JSON.parse(text('tools/behaviour/lines.json'));   // for every language a greeting, the first article of the Universal Declaration of Human Rights, and numbers
for (const l in lines) if (l !== 'en') await M.learn(readFileSync(new URL(`languages/${l}.lang`, root)));
// A sound as a player reports it: it starts late, tells its place in steps, is paused once and goes back to the start at its end.
const shapes = [[21, 0], [2, 0.09], [19, 0.22], [6, 0.3], [0, 0.5], [18, 0.7], [9, 0.8], [16, 1.1], [4, 1.25], [0, 1.5]], steps = (n, from) => Array.from({ length: n }, (_, i) => +(Math.floor((from + i / 60) / 0.05 + 1e-6) * 0.05).toFixed(2));
const sound = [...Array(20).fill(0), ...steps(36, 0.01), ...Array(40).fill(0.55), ...steps(60, 0.6)], ends = [...sound, 0], stays = [...sound, 1.6];
// Dots from everywhere, then ten of the skin that the tongue covers and ten of the tongue
const dots = [...Array.from({ length: 60 }, (_, i) => (i * 1571 + 13) % face.count), 1535, 1585, 2127, 2150, 2173, 2196, 2220, 3998, 4045, 4068, 15646, 15731, 15772, 15817, 15858, 15898, 15939, 15980, 16020, 16211];
const script = { seed: 7, step: 1 / 60, frames: 3350, every: 25, dots, do: [
  [0, 'express', 'neutral'], [30, 'express', 'smile'], [70, 'look', 0.5, 0.3], [100, 'look', null], [110, 'blink'], [130, 'express', 'laugh'], [190, 'wink', 'left'], [200, 'viseme', 16, 1], [215, 'viseme', 7, 0.8], [230, 'viseme', null],
  [240, 'express', 'neutral'], [245, 'speak', [[21, 0], [2, 0.09], [19, 0.22], [6, 0.3], [0, 0.5], [18, 0.7], [9, 0.8]], 1.3], [340, 'express', 'thinking'], [400, 'follow', 0.6, 0.4], [430, 'follow', -0.8, -0.5], [470, 'follow', null], [480, 'express', 'eyeroll'], [560, 'express', 'yawn'], [640, 'turn', 0.5, 0.1], [700, 'express', 'fear'],
  [760, 'express', 'smile'], [770, 'mime', 'Hello there! I fixed 42 bugs in the build.', 'en'], [850, 'express', 'surprised'], [1010, 'mime', 'Bună ziua, am reparat și testele.', 'ro'], [1200, 'express', 'pain'], [1255, 'mime', 'bɔ̃ʒuʁ', 'ipa'], [1315, 'demo', 'auto'], [1400, 'shape', { smile: 0.6, browOuterL: 1 }],
  [1490, 'express', 'smile'], [1500, 'voice', shapes, 0, ends], [1590, 'express', 'sad'], [1700, 'voice', shapes, 2, stays], [1900, 'demo', 'auto'], [2850, 'mime', 'Hello there!', 'en'], [2920, 'demo', 'talk'], [2990, 'express', 'confused'], [3030, 'demo', 'talk'], [3060, 'stop'], [3100, 'express', 'cheeky'], [3130, 'turn', 0.6, 0.1], [3290, 'express', 'smile']] };
const f = M.mount({ appendChild() {} }, { seed: script.seed, intro: false, idle: 1 }), moments = [], round = (a, n) => [...a].map(v => +v.toFixed(n));
for (let n = 0; n < script.frames; n++) {
  for (const [at, what, ...a] of script.do) if (at === n) {
    if (what === 'voice') { let i = 0; f.speak(a[0].map(([viseme, at]) => ({ viseme, at })), { length: a[1], clock: () => a[2][Math.min(i++, a[2].length - 1)] }); } else if (what === 'follow') f.follow(a[0] === null ? null : a); else if (what === 'speak') f.speak(a[0].map(([viseme, at]) => ({ viseme, at })), { length: a[1] }); else if (what === 'mime') f.mime(a[0], { lang: a[1] }); else if (what === 'turn') f.rotate(a[0], a[1], true); else f[what](...a);
  }
  f.step(script.step);
  if (n % script.every === script.every - 1) moments.push({ frame: n, speaking: f.speaking, turn: round(seen.R, 5), dots: script.dots.map(i => round([seen.pos[i * 3], seen.pos[i * 3 + 1], seen.pos[i * 3 + 2], seen.live[i * 2], seen.live[i * 2 + 1]], 5)) });
}
const read = Object.entries(lines).flatMap(([l, t]) => t.flatMap(x => [[l, x, M.ipa(x, l)], ['auto', x, M.ipa(x)]]));
writeFileSync(new URL('spec/tests/moments.json', root), JSON.stringify({ script, moments, learn: Object.keys(lines).filter(l => l !== 'en'), read })); console.log(moments.length, 'moments', read.length, 'lines');
for (const l in lines) { const wrong = lines[l].filter(x => M.ipa(x) !== M.ipa(x, l)); if (wrong.length > 1) console.log('guessed wrong', l, wrong.slice(0, 2)); }
