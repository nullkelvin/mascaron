// Turns the movements written in the web player (expressions, habits, mouth shapes, reading rules, dot animations)
// into spec/behaviour.json: plain data and small number programs that a player in any language can run.
//   node tools/behaviour/build.mjs
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import { parseExpressionAt } from 'acorn';
const root = new URL('../../', import.meta.url), read = p => readFileSync(new URL(p, root), 'utf8');
const src = read('src/mascaron/runtime/face.template.js'), speech = read('src/mascaron/runtime/speech.js');
const shapesOf = masc => { const b = inflateRawSync(masc.subarray(12)); return JSON.parse(b.subarray(8, 8 + b.readUInt32LE(4))).shapes; };   // META is the first part
const shapes = process.argv[2] ? shapesOf(readFileSync(process.argv[2])) : JSON.parse(read('spec/behaviour.json')).shapes;   // a face is only needed when the shapes themselves have changed
export const OPS = ['add', 'sub', 'mul', 'div', 'min', 'max', 'abs', 'floor', 'sqrt', 'sin', 'cos', 'exp', 'pow', 'less'];   // the number of an operation is its place here; 14 is "fill"
const calc = { add: (a, b) => a + b, sub: (a, b) => a - b, mul: (a, b) => a * b, div: (a, b) => a / b, min: Math.min, max: Math.max, abs: Math.abs, floor: Math.floor, sqrt: Math.sqrt, sin: Math.sin, cos: Math.cos, exp: Math.exp, pow: (a, b) => Math.pow(Math.max(a, 0), b), less: (a, b) => (a < b ? 1 : 0) };

// ---- Numbers as a graph: every result is kept once ----
function graph(inputs, dots) {   // inputs: known once per frame; dots: different for every dot
  const nodes = [], seen = new Map();
  const node = (key, n) => { if (!seen.has(key)) { seen.set(key, nodes.length); nodes.push(n); } return seen.get(key); };
  const num = v => node('#' + v, { v });
  const g = { nodes, num, input: inputs.map(n => node('i' + n, { input: n })), dot: dots.map(n => node('d' + n, { dot: n })) };
  g.op = (op, a, b = -1) => {
    const A = nodes[a].v, B = b < 0 ? 0 : nodes[b].v;
    if (A !== undefined && B !== undefined) return num(calc[op](A, B));
    if (op === 'add') { if (A === 0) return b; if (B === 0) return a; }
    if (op === 'sub' && B === 0) return a;
    if (op === 'mul') { if (A === 0 || B === 0) return num(0); if (A === 1) return b; if (B === 1) return a; }
    if (op === 'div' && B === 1) return a;
    if ((op === 'add' || op === 'mul') && a > b) [a, b] = [b, a];
    return node(op + a + ',' + b, { op, a, b });
  };
  const o = g.op, one = num(1), zero = num(0);
  g.clamp = (x, a, b) => o('min', o('max', x, a), b);
  g.mod = (a, b) => o('sub', a, o('mul', b, o('floor', o('div', a, b))));
  g.mix = (a, b, k) => o('add', a, o('mul', o('sub', b, a), k));
  g.smooth = (a, b, x) => { const k = g.clamp(o('div', o('sub', x, a), o('sub', b, a)), zero, one); return o('mul', o('mul', k, k), o('sub', num(3), o('mul', num(2), k))); };
  g.pick = (c, a, b) => o('add', o('mul', c, a), o('mul', o('sub', one, c), b));   // c is 1 or 0
  return g;
}
// Which nodes depend on a dot, then two programs: one with plain numbers, one that runs over all dots.
function program(g, outs) {
  const { nodes } = g, perDot = nodes.map(() => false), used = new Set();
  nodes.forEach((n, i) => { perDot[i] = 'dot' in n || ('op' in n && (perDot[n.a] || (n.b >= 0 && perDot[n.b]))); });
  const need = i => { if (i < 0 || used.has(i)) return; used.add(i); const n = nodes[i]; if (n.op) { need(n.a); need(n.b); } };
  outs.forEach(need);
  const list = [...used].sort((a, b) => a - b), at = new Map(), constants = [], once = [];
  g.input.forEach((n, i) => at.set(n, i));
  for (const i of list) if (nodes[i].v !== undefined) { at.set(i, g.input.length + constants.length); constants.push(+nodes[i].v.toPrecision(9)); }
  for (const i of list) if (!perDot[i] && nodes[i].op) { at.set(i, g.input.length + constants.length + once.length / 3); once.push(OPS.indexOf(nodes[i].op), at.get(nodes[i].a), nodes[i].b < 0 ? 0 : at.get(nodes[i].b)); }
  const out = { constants, once };
  if (!g.dot.length) return { ...out, out: outs.map(n => (n < 0 ? -1 : at.get(n))) };
  const order = list.filter(i => perDot[i] && nodes[i].op), last = new Map(), slot = new Map(), free = [], each = [];
  order.forEach((i, k) => { for (const x of [nodes[i].a, nodes[i].b]) if (x >= 0) last.set(x, k); });
  outs.forEach(n => { if (n >= 0) last.set(n, 1e9); });
  let slots = g.dot.length; g.dot.forEach((n, i) => slot.set(n, i));
  const take = () => (free.length ? free.pop() : slots++);
  const have = n => { if (slot.has(n)) return slot.get(n); const s = take(); slot.set(n, s); each.push(14, s, at.get(n), 0); return s; };
  order.forEach((i, k) => {
    const n = nodes[i], a = have(n.a), b = n.b < 0 ? 0 : have(n.b);
    for (const x of new Set([n.a, n.b])) if (x >= 0 && last.get(x) === k && !g.dot.includes(x)) { free.push(slot.get(x)); slot.delete(x); }
    const s = take(); slot.set(i, s); each.push(OPS.indexOf(n.op), s, a, b);
  });
  const where = outs.map(n => (n < 0 ? -1 : have(n)));
  return { ...out, slots, each, out: where };
}

// ---- Expressions: JavaScript functions of the time ----
const expr = name => { const i = src.indexOf(name); if (i < 0) throw new Error(name); return parseExpressionAt(src, i + name.length, { ecmaVersion: 2022 }); };
const pairs = {}; shapes.forEach(n => { if (n.endsWith('L') && shapes.includes(n.slice(0, -1) + 'R')) pairs[n.slice(0, -1)] = [n, n.slice(0, -1) + 'R']; });
const sides = n => (shapes.includes(n) ? [n] : pairs[n] || []).map(x => shapes.indexOf(x));
const expressions = {};
for (const p of expr('const EXPRESSIONS = ').properties) {
  const g = graph(['t'], []), o = g.op, env = {};
  const ramp = (t, a, b) => g.smooth(a, b, t), one = g.num(1);
  const ev = e => {
    switch (e.type) {
      case 'Literal': return g.num(e.value);
      case 'Identifier': return env[e.name];
      case 'UnaryExpression': return o('sub', g.num(0), ev(e.argument));
      case 'BinaryExpression': { const a = ev(e.left), b = ev(e.right); return e.operator === '%' ? g.mod(a, b) : o({ '+': 'add', '-': 'sub', '*': 'mul', '/': 'div' }[e.operator], a, b); }
      case 'MemberExpression': return g.num(Math[e.property.name]);
      case 'CallExpression': { const a = e.arguments.map(ev), f = e.callee.name || e.callee.property.name; return f === 'ramp' ? ramp(...a) : f === 'hump' ? o('mul', ramp(a[0], a[1], a[2]), o('sub', one, ramp(a[0], a[3], a[4]))) : o(f, ...a); }
    }
    throw new Error(e.type);
  };
  let body = p.value, moving = false;
  if (body.type !== 'ObjectExpression') {
    moving = true; env[p.value.params[0].name] = g.input[0];
    for (const s of p.value.body.body) if (s.type === 'VariableDeclaration') s.declarations.forEach(d => { env[d.id.name] = ev(d.init); }); else body = s.argument;
  }
  const pose = {}, turn = [-1, -1, -1], look = [-1, -1];
  for (const q of body.properties) {
    const n = q.key.name || q.key.value;
    if (n === 'head') q.value.elements.forEach((e, i) => { turn[i] = ev(e); });
    else if (n === 'look') q.value.elements.forEach((e, i) => { look[i] = ev(e); });
    else { const v = ev(q.value); for (const s of sides(n)) pose[s] = pose[s] === undefined ? v : o('add', pose[s], v); }
  }
  const ids = Object.keys(pose).map(Number), r = program(g, [...ids.map(i => pose[i]), ...turn, ...look]);
  expressions[p.key.name] = { moving, constants: r.constants, once: r.once, shapes: ids, out: r.out };   // out: the shapes, then head (3) and look (2), -1 when it has none
}

// ---- Dot animations: a small reader for the shader language they are written in ----
const DOTS = ['px', 'py', 'pz', 'nx', 'ny', 'nz', 'ax', 'ay', 'rx', 'ry', 'rz', 'fx', 'fy'];
function glsl(code, g, env) {
  const tok = code.replace(/\/\/.*$/gm, '').match(/\d+\.\d*|\.\d+|\d+|[A-Za-z_]\w*|[-+*\/<>=]=?|[(){};,.?:]/g); let i = 0;
  const o = g.op, one = g.num(1), zero = g.num(0), size = { float: 1, vec2: 2, vec3: 3 }, wide = (a, n) => (a.length === n ? a : Array(n).fill(a[0]));
  const map = (f, ...v) => { const n = Math.max(...v.map(x => x.length)); return Array.from({ length: n }, (_, k) => f(...v.map(x => wide(x, n)[k]))); };
  const eat = t => { if (tok[i] !== t) throw new Error(`expected ${t}, got ${tok.slice(i - 6, i + 3).join(' ')}`); i++; };
  const dot = (a, b) => a.map((x, k) => o('mul', x, b[k])).reduce((x, y) => o('add', x, y)), len = a => (a.length === 1 ? o('abs', a[0]) : o('sqrt', dot(a, a)));
  const uK = env.uK[0], n1 = g.num, step = (e, x) => o('sub', one, o('less', x, e));
  const F = {
    vec2: (...a) => wide(a.flat(), 2), vec3: (...a) => wide(a.flat(), 3), sin: a => map(x => o('sin', x), a), cos: a => map(x => o('cos', x), a), exp: a => map(x => o('exp', x), a), abs: a => map(x => o('abs', x), a), floor: a => map(x => o('floor', x), a), sqrt: a => map(x => o('sqrt', x), a),
    fract: a => map(x => o('sub', x, o('floor', x)), a), min: (a, b) => map((x, y) => o('min', x, y), a, b), max: (a, b) => map((x, y) => o('max', x, y), a, b), pow: (a, b) => map((x, y) => o('pow', x, y), a, b), mod: (a, b) => map((x, y) => g.mod(x, y), a, b),
    clamp: (x, a, b) => map((p, q, r) => g.clamp(p, q, r), x, a, b), mix: (a, b, k) => map((p, q, r) => g.mix(p, q, r), a, b, k), smoothstep: (a, b, x) => map((p, q, r) => g.smooth(p, q, r), a, b, x), step: (e, x) => map(step, e, x), length: a => [len(a)], normalize: a => { const l = o('max', len(a), n1(1e-9)); return a.map(x => o('div', x, l)); },
    go: (order, part) => [g.clamp(o('div', o('sub', uK, o('mul', order[0], o('sub', one, part[0]))), part[0]), zero, one)],
    held: ([r]) => { const e = o('mul', n1(0.1), r); return [o('mul', g.smooth(e, o('add', n1(0.2), e), uK), o('sub', one, g.smooth(o('add', n1(0.7), e), o('add', n1(0.9), e), uK)))]; },
    rnd: v => { const q = o('mul', o('sin', dot(v, [n1(12.9898), n1(78.233)])), n1(43758.5453)); return [o('sub', q, o('floor', q))]; },
    spin: (v, a) => { const c = o('cos', a[0]), s = o('sin', a[0]); return [o('sub', o('mul', c, v[0]), o('mul', s, v[1])), o('add', o('mul', s, v[0]), o('mul', c, v[1]))]; }
  };
  const bin = (sign, a, b) => map((x, y) => o({ '+': 'add', '-': 'sub', '*': 'mul', '/': 'div' }[sign], x, y), a, b);
  const atom = () => {
    const t = tok[i++]; let v;
    if (t === '(') { v = choose(); eat(')'); } else if (t === '-') return map(x => o('sub', zero, x), atom());
    else if (/^[.\d]/.test(t)) v = [n1(+t)];
    else if (tok[i] === '(') { i++; const a = []; while (tok[i] !== ')') { a.push(choose()); if (tok[i] === ',') i++; } i++; if (!F[t]) throw new Error('unknown ' + t); v = F[t](...a); } else { v = env[t]; if (!v) throw new Error('unknown ' + t); }
    while (tok[i] === '.') { i++; v = [...tok[i++]].map(c => v['xyz'.indexOf(c)]); }
    return v;
  };
  const chain = (next, signs) => () => { let a = next(); while (signs.includes(tok[i])) { const s = tok[i++]; a = bin(s, a, next()); } return a; };
  const product = chain(atom, ['*', '/']), sum = chain(product, ['+', '-']);
  const compare = () => { const a = sum(), s = tok[i]; if (!['<', '>'].includes(s)) return a; i++; const b = sum(); return [s === '<' ? o('less', a[0], b[0]) : o('less', b[0], a[0])]; };
  const choose = () => { const c = compare(); if (tok[i] !== '?') return c; i++; const a = choose(); eat(':'); const b = choose(); return map((x, y) => g.pick(c[0], x, y), a, b); };
  const block = end => {
    while (i < tok.length && tok[i] !== end) {
      if (tok[i] === 'if') { i++; eat('('); const c = choose()[0]; eat(')'); eat('{'); const old = { ...env }; block('}'); eat('}'); for (const k in old) if (env[k] !== old[k]) env[k] = map((x, y) => g.pick(c, x, y), env[k], old[k]); continue; }
      if (size[tok[i]] && tok[i + 1] !== '(') { const n = size[tok[i++]]; do { const name = tok[i++]; env[name] = null; if (tok[i] === '=') { i++; env[name] = wide(choose(), n); } } while (tok[i] === ',' && ++i); eat(';'); continue; }
      const name = tok[i++]; let parts = null; if (tok[i] === '.') { i++; parts = [...tok[i++]].map(c => 'xyz'.indexOf(c)); }
      const s = tok[i++], v = choose(), was = parts ? parts.map(k => env[name][k]) : env[name], now = s === '=' ? wide(v, was ? was.length : v.length) : bin(s[0], was, v); eat(';');
      if (parts) { const w = [...env[name]]; parts.forEach((k, j) => { w[k] = now[j]; }); env[name] = w; } else env[name] = now;
    }
  };
  block(); return env;
}
const table = expr('const MOVES = '), moves = {}, code = src.slice(src.indexOf('void moveHead'), src.indexOf('// ---- Shaders')), view = code.indexOf('void moveView');
for (const p of table.properties) {
  const name = p.key.name, mark = "if (${is('" + name + "')}) {", at = code.indexOf(mark); let end = at + mark.length, deep = 1; while (deep) { const c = code[end++]; if (c === '{') deep++; if (c === '}') deep--; }
  const g = graph(['uK', 'uClock', 'boxX', 'boxY'], DOTS), I = g.input, d = g.dot, n = v => [g.num(v)], onView = at > view, ay = d[7], one = g.num(1);
  const h = g.clamp(g.op('mul', g.op('add', ay, one), g.num(0.5)), g.num(0), one), old = { p: [d[0], d[1], d[2]], n: [d[3], d[4], d[5]] };
  const env = glsl(code.slice(at + mark.length, end - 1), g, { uK: [I[0]], uClock: [I[1]], uBox: [I[2], I[3]], p: old.p, n: old.n, r: [d[8], d[9], d[10]], aPos: [d[6], d[7]], aFlat: [d[11], d[12]], k: null, h: [h], end: [g.op('sub', one, g.smooth(g.num(0.9), one, I[0]))], w: [g.op('add', g.op('mul', d[6], g.num(0.55)), g.num(0.5))], fade: n(1), glow: n(0), grow: n(1), loose: n(0), dye: n(0), even: n(0), tint: [one, one, one] });
  const same = (a, b, v) => a.map((x, k) => (x === b[k] ? -1 : x)), plain = (x, v) => (g.nodes[x].v === v ? -1 : x);
  const outs = [...same(env.p, old.p), ...same(env.n, old.n), plain(env.fade[0], 1), plain(env.glow[0], 0), plain(env.grow[0], 1), plain(env.loose[0], 0), plain(env.dye[0], 0), plain(env.even[0], 0), ...env.tint.map(x => plain(x, 1))];
  const [group, seconds] = p.value.elements.map(e => e.value);
  moves[name] = { group, seconds, view: onView, ...program(g, outs) };
}

// ---- Tables ----
const value = (text, from, close) => { const i = text.indexOf(from) + from.length; return parseExpressionAt(text, i, { ecmaVersion: 2022 }); };
const js = (text, from) => { const e = value(text, from); return new Function('return ' + text.slice(e.start, e.end))(); };
const flat = pose => { const m = {}; for (const n in pose) for (const s of sides(n)) m[s] = (m[s] || 0) + pose[n]; return Object.entries(m).flatMap(([s, v]) => [+s, +v.toFixed(5)]); };
const visemes = js(speech, 'const VISEMES = ').map(v => ({ hold: v.hold, pose: flat(v.pose), to: v.to ? flat(v.to) : [] }));
const S = new Function(speech.replace('new Language(ENGLISH)', 'null') + '\nreturn { IPA, META };')();
const habits = js(src, 'const HABITS = ').map(([often, pose, seconds, rest]) => { const f = typeof pose === 'function'; return { often, left: flat(f ? pose('L') : pose), right: flat(f ? pose('R') : pose), sided: f, from: seconds[0], to: seconds[1], rest: !!rest }; });
const tour = js(src, 'const TOUR = ');

// ---- Reading text: English is built in, the other languages are files of their own, see tools/languages ----
const reading = { en: JSON.parse(read('src/mascaron/data/english.json')) };
const index = n => shapes.indexOf(n), mouth = /^(jawOpen|smile|upperUp|lowerDown|funnel|pucker|stretch|bite|lipsShut|lowerLipUp|tongue)/;
const out = {
  version: 1, shapes, mouth: shapes.map(n => (mouth.test(n) ? 1 : 0)),
  use: Object.fromEntries(['blinkL', 'blinkR', 'lidsUp', 'lidsDown', 'mouthClose', 'jawOpen', 'lipsShut', 'lowerLipUp', 'eyeWideL', 'eyeWideR', 'smileL', 'smileR', 'browInnerL', 'browInnerR', 'browOuterL', 'browOuterR', 'sneerL', 'sneerR', 'tongueShow'].map(n => [n, index(n)])),
  expressions, tour: tour.map(([n, s]) => [n, s]), habits, visemes, names: S.META, ipa: S.IPA, moves, reading, text: js(src, 'const DEFAULTS = ').text
};
mkdirSync(new URL('spec/', root), { recursive: true });
writeFileSync(new URL('spec/behaviour.json', root), JSON.stringify(out));
const { deflateRawSync } = await import('node:zlib'), all = JSON.stringify(out), z = x => deflateRawSync(JSON.stringify(x), { level: 9 }).length;
console.log('all', all.length, z(out), Object.fromEntries(['expressions', 'moves', 'habits', 'visemes', 'ipa', 'reading'].map(k => [k, z(out[k])])), 'most slots', Math.max(...Object.values(moves).map(m => m.slots)), 'most steps', Math.max(...Object.values(moves).map(m => m.each.length / 4)));
