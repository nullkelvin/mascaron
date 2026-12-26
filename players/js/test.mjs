// node players/js/test.mjs
import { readFileSync } from 'node:fs';
import { read, Player } from './mascaron.js';
const at = p => new URL('../../' + p, import.meta.url), face = await read(readFileSync(at('faces/windswept.masc'))), want = JSON.parse(readFileSync(at('spec/tests/moments.json')));
const p = new Player(face, { seed: want.script.seed }); let worst = 0, where = '', k = 0;
const check = (a, b, what) => { const d = Math.abs(a - b); if (!(d <= worst)) { worst = d; where = what; } };
for (const l of want.learn) await p.learn(readFileSync(at(`languages/${l}.lang`)));
for (let n = 0; n < want.script.frames; n++) {
  for (const [f, what, ...a] of want.script.do) if (f === n) {
    if (what === 'speak') p.speak(a[0], { length: a[1] });
    else if (what === 'voice') { let i = 0; p.speak(a[0], { length: a[1], clock: () => a[2][Math.min(i++, a[2].length - 1)] }); }
    else if (what === 'sounds' || what === 'mimeTo') { let i = 0; const told = a[a.length - 1], o = { length: a[a.length - 2], clock: told ? () => told[Math.min(i++, told.length - 1)] : undefined }; what === 'sounds' ? p.speak(a[0], o) : p.mime(a[0], a[1], o); }
    else p[what](...a);
  }
  p.step(want.script.step);
  const m = want.moments[k]; if (!m || m.frame !== n) continue; k++;
  if (p.speaking !== m.speaking) check(1, 0, `frame ${n} speaking`);
  [p.mouthOpen, p.weight('smile'), p.weight('lipsShut')].forEach((v, i) => check(v, m.mouth[i], `frame ${n} mouth ${i}`));
  m.turn.forEach((v, i) => check(p.R[i], v, `frame ${n} turn`));
  want.script.dots.forEach((d, i) => { const g = [p.pos[d * 3], p.pos[d * 3 + 1], p.pos[d * 3 + 2], p.visible[d], p.light[d]]; g.forEach((v, j) => check(v, m.dots[i][j], `frame ${n} dot ${d} part ${j}`)); });
  if (process.argv[2] && worst > 2e-4) { console.log('first difference', worst, where); process.exit(1); }
}
const wrong = want.read.filter(([l, t, s]) => p.reader.ipa(t, l) !== s); wrong.slice(0, 3).forEach(([l, t, s]) => console.log(l, t, '\n ', p.reader.ipa(t, l), '\n ', s));
const pictures = JSON.parse(readFileSync(at('spec/tests/pictures.json'))); let off = 0; const near = (a, b) => { off = Math.max(off, Math.abs(a - b)); };
for (const c of pictures.cases) {
  const q = new Player(face, { seed: pictures.seed, mode: c.mode, mid: c.mid, background: [0.2, 0.4, 0.6] }), g = face.behaviour.moves[c.move], run = n => { for (let i = 0; i < n; i++) q.step(1 / 60); };
  q.express('smile'); run(30); if (g) q[g.group === 'fun' ? 'animate' : g.group](c.move); run(c.frames);
  const n = q.dots(240, 200); near(n, c.count); c.mean.forEach((v, j) => { let s = 0; for (let i = 0; i < n; i++) s += q.dot(i, j); near(s / Math.max(1, n), v); });
  const px = q.paint(240, 200); c.light.forEach((v, j) => { let s = 0; for (let i = j; i < px.length; i += 4) s += px[i]; near((s / 48000 - v) / 100, 0); });
}
for (let i = 0; i < 30; i++) { p.step(1 / 60); p.paint(800, 800); }
const t = performance.now(); for (let i = 0; i < 60; i++) { p.step(1 / 60); p.paint(800, 800); }
console.log(`javascript: moments ${k}, largest difference ${worst.toExponential(1)}, lines read differently ${wrong.length}, pictures ${pictures.cases.length}, off by ${off.toExponential(1)}, one frame at 800x800 ${((performance.now() - t) / 60).toFixed(1)} ms`);
process.exit(worst < 2e-4 && !wrong.length && off < 0.01 ? 0 : 1);
