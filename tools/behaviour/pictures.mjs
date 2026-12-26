// Writes down what the pictures must contain: spec/tests/pictures.json. Averages over all dots, so a player may sort them its own way.
import { readFileSync, writeFileSync } from 'node:fs';
import { read, Player } from '../../players/js/mascaron.js';
const at = p => new URL('../../' + p, import.meta.url), face = await read(readFileSync(at('faces/windswept.masc'))), cases = [];
const list = [['photo', '', 0], ['mono', '', 0], ['depth', '', 0], ['depth', '', 0, [0.9, 0.2, 0.4]], ...Object.keys(face.behaviour.moves).flatMap(m => [['photo', m, 0.3], ['mono', m, 0.7]])];
for (const [mode, move, part, mid] of list) {
  const p = new Player(face, { seed: 7, mode, mid, background: [0.2, 0.4, 0.6] }), g = face.behaviour.moves[move], frames = g ? Math.round(g.seconds * 60 * part) : 0;
  p.express('smile'); for (let i = 0; i < 30; i++) p.step(1 / 60);
  if (g) p[g.group === 'fun' ? 'animate' : g.group](move);
  for (let i = 0; i < frames; i++) p.step(1 / 60);
  const d = p.dots(240, 200), mean = [0, 1, 2, 3, 4, 5, 6].map(k => { let s = 0; for (let i = 0; i < d; i++) s += p.dot(i, k); return +(s / Math.max(1, d)).toFixed(6); }), q = p.paint(240, 200), light = [0, 1, 2].map(c => { let s = 0; for (let i = c; i < q.length; i += 4) s += q[i]; return +(s / 48000).toFixed(3); });
  cases.push({ mode, mid, move, frames, count: d, mean, light });
}
writeFileSync(at('spec/tests/pictures.json'), JSON.stringify({ width: 240, height: 200, seed: 7, cases })); console.log(cases.length, cases[3]);
