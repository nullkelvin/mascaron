// Mascaron for JavaScript: loads a .masc file and draws the face on a canvas. No dependencies.
// Copyright 2026 The Mascaron authors, Apache License 2.0, http://www.apache.org/licenses/LICENSE-2.0

const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), CAMERA = 5.2, LOOK = [0.46, 0.4];
const ramp = (t, a, b) => { const k = clamp((t - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); };

// ---- The file ------------------------------------------------------------------------------------

async function unpack(bytes, sign, name) {
  const b = new Uint8Array(bytes), head = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (b.length < 12 || String.fromCharCode(...b.subarray(0, 4)) !== sign) throw new Error(`This is not a ${name} file`);
  if (b[4] !== 1) throw new Error(`This ${name} file has version ${b[4]}. This player reads version 1`);
  const size = head.getUint32(8, true);
  if (size > 64e6) throw new Error(`This ${name} file is too large`);
  const stream = new Blob([b.subarray(12)]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  const content = new Uint8Array(await new Response(stream).arrayBuffer());
  if (content.length !== size) throw new Error(`This ${name} file is damaged`);
  return content;
}
async function get(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer.arrayBuffer();
}
/** Reads the bytes of a .masc file. */
export async function read(bytes) { return new Face(await unpack(bytes, 'MASC', '.masc')); }
/** Loads a .masc file from an address. */
export async function load(url) { return read(await get(url)); }

/** What a .masc file holds: the dots, the mesh they sit on, and how it moves. */
export class Face {
  constructor(content) {
    const view = new DataView(content.buffer, content.byteOffset, content.length), part = {}, text = new TextDecoder();
    for (let i = 0; i < content.length;) {
      const n = view.getUint32(i + 4, true);
      part[text.decode(content.subarray(i, i + 4))] = content.subarray(i + 8, i + 8 + n);
      i += 8 + n;
    }
    const numbers = (name, scale = 1) => {
      const p = part[name], n = p[0] | p[1] << 8 | p[2] << 16 | p[3] << 24, stride = p[4], out = new Float64Array(n * stride);
      for (let c = 0, at = 5; c < stride; c++) {
        const steps = p[at++];
        for (let i = 0, v = 0; i < n; i++) {
          const x = p[at + i] | p[at + n + i] << 8;
          v = steps ? v + x & 65535 : x;
          out[i * stride + c] = (v > 32767 ? v - 65536 : v) / scale;
        }
        at += 2 * n;
      }
      return out;
    };
    Object.assign(this, JSON.parse(text.decode(part.META)));   // name, count, groups, contours, eyes, shapes, credits
    this.positions = numbers('DOTP', 1000); this.colors = numbers('DOTC', 255); this.normals = numbers('DOTN', 100); this.sizes = numbers('DOTS', 100);
    this.bind = numbers('BIND'); this.points = numbers('MESH', 1000); this.triangles = numbers('TRIS');
    const counts = numbers('SHPN'), all = numbers('SHPS');
    this.pull = []; for (let i = 0, at = 0; i < counts.length; at += counts[i++] * 4) this.pull.push(all.subarray(at, at + counts[i] * 4));
    this.behaviour = JSON.parse(text.decode(part.MOVE));
  }
}

// ---- Small programs for movement: see spec/masc-format.md --------------------------------------------

function once(p, inputs) {   // plain numbers
  const v = [...inputs, ...p.constants], o = p.once;
  for (let i = 0; i < o.length; i += 3) {
    const a = v[o[i + 1]], b = v[o[i + 2]];
    switch (o[i]) {
      case 0: v.push(a + b); break; case 1: v.push(a - b); break; case 2: v.push(a * b); break; case 3: v.push(a / b); break;
      case 4: v.push(Math.min(a, b)); break; case 5: v.push(Math.max(a, b)); break; case 6: v.push(Math.abs(a)); break; case 7: v.push(Math.floor(a)); break;
      case 8: v.push(Math.sqrt(a)); break; case 9: v.push(Math.sin(a)); break; case 10: v.push(Math.cos(a)); break; case 11: v.push(Math.exp(a)); break;
      case 12: v.push(Math.pow(Math.max(a, 0), b)); break; case 13: v.push(a < b ? 1 : 0); break;
    }
  }
  return v;
}
function each(p, v, slots, n) {   // the same for every dot: whole lists at a time
  const o = p.each;
  for (let i = 0; i < o.length; i += 4) {
    const d = slots[o[i + 1]];
    if (o[i] === 14) { d.fill(v[o[i + 2]]); continue; }
    const a = slots[o[i + 2]], b = slots[o[i + 3]];
    switch (o[i]) {
      case 0: for (let k = 0; k < n; k++) d[k] = a[k] + b[k]; break;
      case 1: for (let k = 0; k < n; k++) d[k] = a[k] - b[k]; break;
      case 2: for (let k = 0; k < n; k++) d[k] = a[k] * b[k]; break;
      case 3: for (let k = 0; k < n; k++) d[k] = a[k] / b[k]; break;
      case 4: for (let k = 0; k < n; k++) d[k] = Math.min(a[k], b[k]); break;
      case 5: for (let k = 0; k < n; k++) d[k] = Math.max(a[k], b[k]); break;
      case 6: for (let k = 0; k < n; k++) d[k] = Math.abs(a[k]); break;
      case 7: for (let k = 0; k < n; k++) d[k] = Math.floor(a[k]); break;
      case 8: for (let k = 0; k < n; k++) d[k] = Math.sqrt(a[k]); break;
      case 9: for (let k = 0; k < n; k++) d[k] = Math.sin(a[k]); break;
      case 10: for (let k = 0; k < n; k++) d[k] = Math.cos(a[k]); break;
      case 11: for (let k = 0; k < n; k++) d[k] = Math.exp(a[k]); break;
      case 12: for (let k = 0; k < n; k++) d[k] = Math.pow(Math.max(a[k], 0), b[k]); break;
      case 13: for (let k = 0; k < n; k++) d[k] = a[k] < b[k] ? 1 : 0; break;
    }
  }
}

// ---- Text and sounds -----------------------------------------------------------------------------------

const VOWELS = 'aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ';

/** How a language is read aloud: the content of a .lang file, see spec/lang-format.md. */
class Language {
  constructor(d) {
    Object.assign(this, { code: d.code, name: d.name, own: d.own, swap: d.swap, solid: d.solid, accent: d.accent, numbers: d.numbers, credits: d.credits });
    this.kinds = {}; this.rules = {}; this.gap = d.solid || d.glued ? '' : ' ';
    for (const k in d.kinds) for (const c of d.kinds[k]) this.kinds[c] = k;
    for (const c in d.rules) this.rules[c] = d.rules[c].split('|').map(r => { const [around, sounds] = r.split('='); return [...around.split('_'), sounds]; });
    this.words = new Map(d.words ? d.words.split(' ').map(x => x.split(':')) : []); this.common = new Set(d.common.split(' '));
    this.longest = 0; for (const w of this.words.keys()) this.longest = Math.max(this.longest, w.length);
  }
  // Capitals, marks and signs become the letters that the rules know
  tidy(text) {
    let out = '';
    for (let i = 0; i < text.length;) {
      let n = 3; while (n && this.swap[text.substr(i, n)] === undefined) n--;
      out += n ? this.swap[text.substr(i, n)] : text[i]; i += n || 1;
    }
    return out;
  }
  number(digits) {
    const r = this.numbers, small = r.small, n = +digits;
    if (digits.length > 12 || (digits[0] === '0' && digits.length > 1)) return [...digits].map(d => small[+d]).join(' ');
    if (r.years && n >= 1100 && n < 2100 && n % 1000 >= 100) { const [oh, hundred] = r.years, e = n % 100; return small[Math.floor(n / 100)] + ' ' + (e ? (e < 10 ? oh + ' ' : '') + small[e] : hundred); }
    const say = n => {
      if (n < 100) return small[n];
      if (n < 1000) { const [alone, before = alone] = r.hundreds[Math.floor(n / 100) - 1].split('/'); return n % 100 ? before + r.joiner + small[n % 100] : alone; }
      const [value, one, two, several, many = several] = r.units.find(u => n >= u[0]), c = Math.floor(n / value), rest = n % value;
      return (c === 1 ? one : c === 2 ? two : (c % 100 > 19 || c % 100 === 0 ? many : several).replace('*', say(c))) + (rest ? this.gap + say(rest) : '');
    };
    return say(n);
  }
  // Text with its numbers and signs written out
  plain(text) {
    const r = this.numbers;
    return this.tidy(text).replace(/([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))/g, '$1')
      .replace(/([0-9.,]*[0-9]) ?%/g, (_, n) => ` ${r.percent.replace('*', n)} `).replace(/%/g, ` ${r.percent.replace('*', '')} `).replace(/&/g, ` ${r.and} `)
      .replace(/([0-9])[.,]([0-9]+)/g, (_, a, b) => `${a} ${r.point} ${[...b].join(' ')}`).replace(/[0-9]+/g, d => ` ${this.number(d)} `);
  }
  // Whether a rule's surroundings match. A digit in them stands for a kind of letter
  fits(pattern, s, at) { for (let i = 0; i < pattern.length; i++) if (pattern[i] !== s[at + i] && pattern[i] !== this.kinds[s[at + i]]) return false; return true; }
  // The sounds of letters by the rules alone
  read(w) {
    const s = '###' + w + '###'; let out = '';
    for (let i = 3; i < w.length + 3; i++) { const hit = (this.rules[s[i]] || []).find(([left, right]) => this.fits(right, s, i + 1) && this.fits(left, s, i - left.length)); if (hit) out += hit[2]; }
    return out;
  }
  // The sounds of a word, or of a whole phrase in a language without spaces
  word(w) {
    let out = this.words.get(w);
    if (out === undefined && !this.solid) out = this.read(w);
    else if (out === undefined) {   // known words first, the longest that starts at each place. The rules read what is left in between
      let start = 0; out = '';
      for (let i = 0; i < w.length;) {
        let n = Math.min(this.longest, w.length - i); while (n > 1 && !this.words.has(w.substr(i, n))) n--;
        if (n > 1) { out += this.read(w.slice(start, i)) + this.words.get(w.substr(i, n)); start = i + n; }
        i += n > 1 ? n : 1;
      }
      out += this.read(w.slice(start));
    }
    if (out.includes('ˈ')) return out;
    const starts = []; for (let i = 0; i < out.length; i++) if (VOWELS.includes(out[i]) && !(i && VOWELS.includes(out[i - 1]))) starts.push(i);
    if (!starts.length) return out;
    const at = starts[this.accent > 0 ? 0 : Math.max(0, starts.length + this.accent)];
    return out.slice(0, at) + 'ˈ' + out.slice(at);
  }
}
// The loaded language that fits a text best
function guess(languages, text) {
  let best = 'en', most = -1;
  for (const [code, l] of languages) {
    const t = l.tidy(text); let score = 0;
    for (let i = 0; i < t.length; i++) {
      const from = i;
      for (; i < t.length && l.rules[t[i]]; i++) score += t[i] < '\x80' ? 1 : 4;
      if (l.common.has(t.slice(from, i))) score += 4 * (i - from);
    }
    if (score > most) { best = code; most = score; }
  }
  return best;
}
// Text to sounds, written in the phonetic alphabet
function readText(languages, text, lang) {
  text = String(text);
  if (!lang || lang === 'auto') lang = guess(languages, text);
  const own = languages.get(lang), en = languages.get('en'), out = []; let strange = false;
  if (!own) throw new Error(`The language "${lang}" isn't loaded. Load ${lang}.lang with learn(), or pass phonetic text with the language "ipa"`);
  text = own.plain(text);
  for (let i = 0; i < text.length;) {
    let j = i; const c = text[i], latin = k => { return en.rules[en.tidy(text[k])] !== undefined; };
    while (j < text.length && own.rules[text[j]]) j++;
    if (j > i) out.push(own.word(text.slice(i, j)));
    else if ('.!?…,;:–—'.includes(c)) out.push('.!?…'.includes(c) ? '.' : ',');
    else if (latin(i)) {   // a word in Latin letters, in a language that has others
      while (j < text.length && !own.rules[text[j]] && latin(j)) j++;
      out.push(en.word(en.tidy(text.slice(i, j))));
    } else if ((c >= '\u0370' && c < '\u2000') || (c >= '\u3040' && c < '\ud800')) strange = true;
    i = Math.max(j, i + 1);
  }
  if (strange && !out.some(s => s && s !== '.' && s !== ',')) throw new Error(`${own.name} can't be read in this alphabet. Choose another language, or pass phonetic text with the language "ipa"`);
  return out.filter(Boolean).join(' ').replace(/ ([.,])/g, '$1');
}

export class Reader {
  constructor(behaviour) { this.b = behaviour; this.languages = new Map(Object.entries(behaviour.reading).map(([code, d]) => [code, new Language(d)])); }
  /** Adds a language from the bytes of a .lang file. */
  async learn(bytes) { const l = new Language(JSON.parse(new TextDecoder().decode(await unpack(bytes, 'MASL', '.lang')))); this.languages.set(l.code, l); return l.code; }
  /** Text to sounds, written in the phonetic alphabet. */
  ipa(text, lang) { return readText(this.languages, text, lang); }
  /** Sounds to mouth shapes in time: [shape, strength, stress, from, to]. It can go on from the piece before. */
  cues(ipa, rate = 1, before = { stress: 0, fresh: true }) {
    const s = ipa.replace(/[AIOWYQᵊᵻ]/g, c => KOKORO[c]).replace(/\u0063\u0327/g, 'ç').normalize('NFD').replace(/c\u0327/g, 'ç').replace(/[\u0361\u035c]/g, ''), table = this.b.ipa, list = [];
    let t = 0, { stress, fresh } = before;
    const add = (id, strength, secs, st) => { list.push([id, strength, st, t, t += secs / rate]); };
    for (let i = 0; i < s.length;) {
      const key = table[s.substr(i, 3)] ? s.substr(i, 3) : table[s.substr(i, 2)] ? s.substr(i, 2) : s[i], hit = table[key];
      i += key.length;
      if (hit) {
        const strong = stress && hit[0] >= 1 && hit[0] <= 11 && !'jwɥ'.includes(key);
        add(hit[0], hit[1] * (strong ? 1.12 : 1), hit[2] * (s[i] === 'ː' ? 1.45 : 1) * (strong ? 1.2 : 1), strong ? (fresh ? 2 : 1) : 0);
        if (strong) { stress = 0; fresh = false; }
      } else if (key === 'ˈ' || key === "'") stress = 1;
      else if ('.!?…‖'.includes(key) && !(key === '.' && table[s[i]])) { add(0, 1, 0.5, 0); fresh = true; }
      else if (',;:|–—'.includes(key)) { add(0, 0.8, 0.26, 0); fresh = true; }
    }
    return { list, length: t + 0.18, stress, fresh };
  }
  /** One sound with a time: the number or the name of a mouth shape, or phonetic text of any length. The list is empty for marks alone, such as a stress. */
  piece(v, before) {
    const { names } = this.b, known = typeof v === 'string' ? names[v.toLowerCase()] : v, one = id => ({ ...before, list: [[id, 1, 0, 0, 1]] });
    if (known !== undefined) { if (!this.b.visemes[known]) throw new Error(`Unknown viseme "${v}": use 0 to 21, a name such as "PP" or phonetic text`); return one(known); }
    const line = this.cues(v, 1, before);
    if (line.list.some(c => c[0])) trim(line.list); else if (line.list.length || !v.trim()) line.list = one(0).list;   // a pause or a space
    return line;
  }
  /** Sounds with their times, [[sound, at], ...], to mouth shapes in time. */
  timed(sounds, length) {
    let before = { stress: 0, fresh: true }; const list = [];
    const items = [...sounds].sort((a, b) => a[1] - b[1]).map(([v, at]) => { before = this.piece(v, before); return [before.list, +at]; }).filter(([p]) => p.length);
    items.forEach(([p, at], i) => {
      const own = p[p.length - 1][4], many = p.length > 1, next = i + 1 < items.length ? items[i + 1][1] : Math.max(length, at + (many ? own : 0.14));
      const end = many || p[0][0] ? Math.min(next, at + (many ? 1.5 * own : 0.45)) : next;   // a shape never lingers: after a long gap the mouth relaxes
      for (const [id, strength, st, from, to] of p) list.push([id, strength, st, at + from / own * (end - at), at + to / own * (end - at)]);
    });
    return { list, length: Math.max(length, (list.length ? list[list.length - 1][4] : 0) + 0.18) };
  }
}
const trim = list => { while (list.length && !list[list.length - 1][0]) list.pop(); };   // without the pause at the end
/** Makes a line last as long as its voice. */
const fit = (line, length) => {
  if (!(length > 0 && length < 1e6)) return line;
  trim(line.list); const k = line.list.length ? length / line.list[line.list.length - 1][4] : 1;
  for (const c of line.list) { c[3] *= k; c[4] *= k; }
  line.length = length + 0.18; return line;
};
const KOKORO = { A: 'eɪ', I: 'aɪ', O: 'oʊ', W: 'aʊ', Y: 'ɔɪ', Q: 'əʊ', ᵊ: 'ə', ᵻ: 'ɪ' };   // Kokoro has letters of its own for some sounds

// ---- The player ------------------------------------------------------------------------------------------

/** Moves a face over time. Call step() for every frame, then paint() or use a view such as attach(). */
export class Player {
  constructor(face, options = {}) {
    Object.assign(this, { mode: 'mono', mono: [0.80, 0.93, 0.92], near: [1, 0.80, 0.62], far: [0.16, 0.36, 0.44], mid: null, background: null, zoom: 1, dotSize: 1, sway: true, idle: 1, blinks: true, glances: true, aspect: 1 }, options);
    const b = this.b = face.behaviour, n = this.count = face.count, S = this.S = b.shapes.length;
    this.face = face; this.reader = new Reader(b); this.expressions = Object.keys(b.expressions); this.animations = Object.keys(b.moves);
    this.seed = options.seed || 1 + Math.floor(Math.random() * 2147483645);
    this.pos = face.positions.slice(); this.visible = new Float64Array(n).fill(1); this.light = new Float64Array(n).fill(1);
    this.base = new Float64Array(S); this.weights = new Float64Array(S); this.head = [0, 0, 0]; this.eyes = [0, 0, 0];
    this.yaw = this.pitch = this.clock = 0; this.touched = this.covered = false; this.back = null; this.swayed = [0, 0];
    this.expression = 'neutral'; this.custom = null; this.since = 0; this.tour = -1; this.tourLeft = 0;
    this.held = null; this.line = null; this.lineAt = this.heard = this.quiet = 0; this.loop = this.hearing = false; this.nextBlink = 1.8; this.lids = [];
    this.paused = false; this.views = new Set();
    this.lookAt = null; this.spot = null; this.glance = [0, 0]; this.nextGlance = 1.2; this.act = this.waiting = null; this.gone = false;
    const phase = Array.from({ length: 12 }, () => this.between(0, 6.28));
    this.life = { t: 0, phase, next: this.between(0.8, 1.8), running: [], seat: [0, 0, 0], at: [0, 0, 0], speed: [0, 0, 0], shift: this.between(1.5, 3) };
    // the mesh at rest
    this.cur = face.points.slice(); this.light0 = this.lit(); this.R = [1, 0, 0, 0, 1, 0, 0, 0, 1];
    this.openings = [['eyeR', 'eyeR'], ['eyeL', 'eyeL'], ['mouth', 'mouth']].map(([g, c]) => ({ from: face.groups[g][0], n: face.groups[g][1], ring: face.contours[c] }));
    this.part = new Uint8Array(n);   // 1: lid shadow, 2: the clean eyeball under it
    for (const s of 'RL') { const [first, m] = face.groups['eye' + s], e = face.eyes[s]; this.part.fill(1, first, first + e.shadow); this.part.fill(2, first + m - e.under, first + m); }
    const R = face.eyes.R.ball, L = face.eyes.L.ball; this.middle = [(R[0] + L[0]) / 2000, (R[1] + L[1]) / 2000, 0.35]; this.apart = (L[0] - R[0]) / 2000;
    // for the dot animations: the face pulled out to a flat square
    this.flat = this.flatten(); this.owns = Float64Array.from({ length: n }, (_, i) => this.own(i));
    const bright = []; for (let i = 0; i < face.groups.skin[1]; i += 7) bright.push(this.own(i)); bright.sort((x, y) => x - y);
    this.lift = clamp(0.66 / Math.max(0.05, bright[Math.floor(bright.length * 0.8)]), 0.85, 2.6);
  }
  random() { return (this.seed = this.seed * 48271 % 2147483647) / 2147483647; }
  between(a, b) { return a + this.random() * (b - a); }
  own(i) { const c = this.face.colors; return c[i * 3] * 0.3 + c[i * 3 + 1] * 0.59 + c[i * 3 + 2] * 0.11; }

  // ---- What you can tell it
  /** An expression: see player.expressions. It stays until the next one, also while the face talks. */
  express(name) {
    if (!this.expressions.includes(name)) throw new Error(`Unknown expression "${name}". Try: ${this.expressions.join(', ')}`);
    if (this.tour >= 0 || this.loop) this.stop();
    this.begin(name);
  }
  /** Shows what the face can do: 'auto' goes through everything, 'talk' repeats a sample speech. */
  demo(name = 'auto') {
    if (name !== 'auto' && name !== 'talk') throw new Error(`Unknown demo "${name}". Try: auto, talk`);
    this.stop();
    if (name === 'talk') this.speech(); else { this.tour = 0; this.perform(); }
  }
  begin(name) { this.expression = name; this.custom = null; this.since = 0; }
  speech() { this.begin('neutral'); this.line = this.reader.cues(this.reader.ipa(this.b.text, 'en'), 1); this.lineAt = 0; this.loop = true; }
  perform() { const [name, secs] = this.b.tour[this.tour]; this.tourLeft = secs; this.hush(); if (name === 'talk') this.speech(); else this.begin(name); }
  /** Your own mix of shapes, such as { smile: 0.6, browOuterL: 1 }. */
  shape(mix) {
    this.express('neutral'); this.custom = new Float64Array(this.S);
    for (const n in mix) { const i = this.b.shapes.indexOf(n); if (i >= 0) this.custom[i] += mix[n]; else for (const j of [this.b.shapes.indexOf(n + 'L'), this.b.shapes.indexOf(n + 'R')]) { if (j < 0) throw new Error(`Unknown shape "${n}"`); this.custom[j] += mix[n]; } }
  }
  blink() { this.lids.push({ at: 0, side: 'both', hold: 0.05 }); }
  wink(side = 'right') { this.lids.push({ at: 0, side, hold: 0.28 }); }
  /** Turns the eyes: right and up, -1 to 1. Without numbers they wander again. */
  look(x, y = 0) { this.spot = null; this.lookAt = x === null || x === undefined ? null : [clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)]; this.since = 0; }
  /** Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves. */
  follow(x, y = 0) { this.lookAt = null; this.spot = x === null || x === undefined ? null : [x, y]; }
  /** Holds one of the 22 mouth shapes, for live speech. Without a number it lets go. */
  viseme(id, strength = 1) {
    if (id === null || id === undefined) { this.held = null; return; }
    if (this.tour >= 0 || this.loop) this.express('neutral');
    this.hush(); this.since = 0; this.held = new Float64Array(this.S);
    const v = this.b.visemes[this.visemeId(id)], add = (p, k) => { for (let i = 0; i < p.length; i += 2) this.held[p[i]] += p[i + 1] * k * strength; };
    add(v.pose, v.to.length ? 0.5 : 1); add(v.to, 0.5);
  }
  visemeId(v) { const n = typeof v === 'string' ? this.b.names[v.toLowerCase()] ?? (this.b.ipa[v] || [])[0] : v; if (!this.b.visemes[n]) throw new Error(`Unknown viseme "${v}": use 0 to 21, a name such as "PP" or a phonetic letter`); return n; }
  /**
   * Moves the lips with a voice: sounds with their times in seconds, as speech synthesizers give them, [[sound, at], ...].
   * A sound is a mouth shape, 0 to 21 or a name such as 'PP', or phonetic text: one letter, a whole word, or marks and pauses between them.
   * With `audio`, an <audio> element, it starts the sound and the lips follow it. The promise fails if the page may not play sound yet.
   * For any other sound pass `clock`: a function that says how far the sound is, in seconds.
   */
  speak(timed, { audio, clock, length = 0 } = {}) {
    return this.along(this.reader.timed(timed, length), audio, clock);
  }
  along(line, audio, clock) {
    Object.assign(line, { clock, audio, last: line.list.length ? line.list[line.list.length - 1][3] : 0 });
    this.talk(line);
    if (!audio) return Promise.resolve();
    line.clock = () => (audio.ended ? 0 : audio.currentTime); audio.currentTime = 0;
    return Promise.resolve(audio.play()).catch(e => { if (this.line === line) { this.stop(); throw e; } });
  }
  /** Adds a language to mime(): the address or the bytes of a .lang file. Returns its code. */
  async learn(file) { return this.reader.learn(typeof file === 'string' || file instanceof URL ? await get(file) : file); }
  /** The languages that mime() can read now. English is always there. */
  get languages() { return [...this.reader.languages.keys()]; }
  /**
   * Moves the lips to a text in a loaded language, or with the language 'ipa' to any language in the phonetic alphabet. It makes no sound.
   * If your voice doesn't tell the times that speak() needs, the lips can still go along with it: pass `audio` or `clock` as for speak(), and with
   * a clock also the `length` of the sound in seconds. Without a sound, { rate: 1.2 } is faster.
   */
  mime(text, lang = 'auto', options = {}) {
    const { rate = 1, length = 0, clock, audio } = typeof options === 'number' ? { rate: options } : options;
    const line = fit(this.reader.cues(lang === 'ipa' ? text : this.reader.ipa(text, lang), rate), length);
    if (audio && !(length > 0)) { const known = () => fit(line, audio.duration); if (audio.readyState > 0) known(); else audio.addEventListener('loadedmetadata', known, { once: true }); }
    return this.along(line, audio, clock);
  }
  talk(line) { if (this.tour >= 0 || this.loop) this.express('neutral'); this.hush(); this.held = null; this.line = line; this.lineAt = this.heard = this.quiet = 0; }
  hush() { const audio = this.line && this.line.audio; this.line = null; this.loop = false; if (audio) audio.pause(); }
  /** Ends the speech, a held mouth shape or a demo. */
  stop() { this.hush(); this.held = null; this.tour = -1; }
  get speaking() { return !!this.line; }
  /** How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face. */
  get mouthOpen() { const w = this.weights, use = this.b.use; return clamp(w[use.jawOpen] - w[use.mouthClose], 0, 1); }
  /** How strong a shape is now, by the names that shape() takes. Without L or R it is the average of both sides. */
  weight(name) {
    const at = n => this.b.shapes.indexOf(n), i = at(name), l = at(name + 'L'), r = at(name + 'R');
    if (i < 0 && (l < 0 || r < 0)) throw new Error(`Unknown shape "${name}"`);
    return i >= 0 ? this.weights[i] : (this.weights[l] + this.weights[r]) / 2;
  }
  /** Turns the head: left and right, up and down, in radians. */
  turn(yaw, pitch = 0, smoothly = true) { const to = [clamp(yaw, -1.15, 1.15), clamp(pitch, -0.7, 0.7)]; this.touched = true; this.back = smoothly ? to : null; if (!smoothly) [this.yaw, this.pitch] = to; this.since = 0; }
  /** The dots arrive, leave or play in place: see player.animations. */
  enter(name = 'gather', seconds) { this.start(name, 'enter', seconds); }
  exit(name = 'burst', seconds) { if (!this.leaving()) this.start(name, 'exit', seconds); }
  animate(name, seconds) { const m = this.b.moves[name]; if (m && m.group !== 'enter' && this.leaving()) this.start('dissolve', 'enter', 0.5); this.start(name, m ? m.group : 'fun', seconds); }
  leaving() { const a = this.waiting || this.act; return a ? a.way === 'exit' : this.gone; }
  start(name, way, seconds) {
    const m = this.b.moves[name];
    if (!m) throw new Error(`Unknown animation "${name}". Try: ${this.animations.join(', ')}`);
    const next = { move: m, way, t: 0, clock: 0, speed: 1, length: seconds >= 0 ? seconds : m.seconds };
    if (this.act) { this.waiting = next; this.act.speed = Math.max(this.act.speed, (this.act.length - this.act.t) / 0.3); } else this.run(next);
  }
  run(next) { this.act = next; this.gone = next.way === 'exit'; }

  // ---- One moment further
  /** Moves everything on by some seconds. */
  step(dt) {
    if (this.act) { const a = this.act; a.t += dt * a.speed; a.clock += dt; if (a.t >= a.length) { const next = this.waiting; this.act = this.waiting = null; if (next) this.run(next); } }
    if (this.sway && !this.touched) {
      this.clock += dt;
      this.yaw += (Math.sin(this.clock * 0.55) * 0.5 - this.yaw) * Math.min(1, dt * 3); this.pitch += (Math.sin(this.clock * 0.37) * 0.1 - this.pitch) * Math.min(1, dt * 3);
    } else if (this.back) {
      const k = 1 - Math.exp(-dt * 5); this.yaw += (this.back[0] - this.yaw) * k; this.pitch += (this.back[1] - this.pitch) * k;
      if (Math.abs(this.back[0] - this.yaw) + Math.abs(this.back[1] - this.pitch) < 1e-3) this.back = null;
    }
    this.behave(dt);
    this.deform(1 - Math.exp(-dt * 45));
  }
  mouthAt(t) {   // neighbouring shapes blend, firm ones win
    const out = new Float64Array(this.S); let total = 0, stress = 0;
    for (const [id, strength, st, from, to] of this.line.list) {
      if (to < t - 0.16) continue;
      if (from > t + 0.16) break;
      const v = this.b.visemes[id], d = t < from ? from - t : t > to ? t - to : 0, w = v.hold * Math.exp(-(d / 0.05) * (d / 0.05)), g = v.to.length ? clamp(((t - from) / Math.max(1e-9, to - from) - 0.3) / 0.5, 0, 1) : 0;
      for (let i = 0; i < v.pose.length; i += 2) out[v.pose[i]] += v.pose[i + 1] * (1 - g) * strength * w;
      for (let i = 0; i < v.to.length; i += 2) out[v.to[i]] += v.to[i + 1] * g * strength * w;
      total += w; if (d === 0 && st) stress = st;
    }
    if (total < 0.02) { out.fill(0); out[this.b.use.lipsShut] = 0.4; return [out, 0]; }
    const pull = Math.max(total, 0.6); for (let i = 0; i < out.length; i++) out[i] /= pull;
    return [out, stress];
  }
  // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
  living(dt, strength, quiet, target) {
    const L = this.life, use = this.b.use, drift = i => 0.55 * Math.sin(L.t * 0.43 + L.phase[i]) + 0.3 * Math.sin(L.t * 0.97 + L.phase[i + 4]) + 0.15 * Math.sin(L.t * 2.2 + L.phase[i + 8]);
    L.t += dt; let blink = false, nod = 0;
    if ((L.shift -= dt) <= 0) { const to = [this.between(-0.085, 0.085), this.between(-0.045, 0.05), this.between(-0.06, 0.06)]; blink = Math.abs(to[0] - L.seat[0]) > 0.07 && this.random() < 0.6; L.seat = to; L.shift = this.between(2.2, 6.5); }
    for (let i = 0; i < 3; i++) { L.speed[i] += ((L.seat[i] - L.at[i]) * 14 - L.speed[i] * 6.4) * dt; L.at[i] += L.speed[i] * dt; }
    const breath = Math.sin(L.t * 1.55 + 0.35 * Math.sin(L.t * 0.31));
    if ((L.next -= dt) <= 0) {
      const able = this.b.habits.filter(h => !(quiet && h.rest)); let r = this.random() * able.reduce((a, h) => a + h.often, 0), h = able[0];
      for (const x of able) if ((r -= x.often) <= 0) { h = x; break; }
      const hold = this.between(h.from, h.to), rise = this.between(0.14, 0.32), fall = this.between(0.3, 0.7), size = this.between(0.65, 1.2), pose = h.sided && this.random() >= 0.5 ? h.right : h.left;
      L.running.push({ at: 0, rise, hold, fall, size, pose, nod: this.between(-0.012, 0.018) });
      L.next = this.between(0.7, 3.4); if (this.random() < 0.2) L.next += 2;
    }
    const both = (n, v) => { target[use[n + 'L']] += v * strength; target[use[n + 'R']] += v * strength; };
    both('sneer', 0.05 * Math.max(0, breath)); both('browInner', 0.05 + 0.05 * drift(3)); both('browOuter', 0.05 + 0.05 * drift(2));
    L.running = L.running.filter(h => {
      h.at += dt; const k = ramp(h.at, 0, h.rise) * (1 - ramp(h.at, h.rise + h.hold, h.rise + h.hold + h.fall)) * h.size;
      for (let i = 0; i < h.pose.length; i += 2) target[h.pose[i]] += h.pose[i + 1] * k * strength;
      nod += h.nod * k; return h.at < h.rise + h.hold + h.fall;
    });
    return { blink, head: [L.at[0] + 0.02 * drift(0), L.at[1] + 0.012 * drift(1) + 0.007 * breath + nod, L.at[2] + 0.014 * drift(2)].map(v => v * strength) };
  }
  // How far the line is: by its own time, or as far as its sound.
  hear(dt) {
    const line = this.line; this.hearing = true;
    if (!line.clock) this.lineAt += dt;
    else {
      const at = Math.max(0, +line.clock() || 0);
      if (at !== this.heard) {
        if (!at) { this.line = null; return; }   // back at the start: the sound has ended
        this.heard = this.lineAt = at; this.quiet = 0;
      } else if (at && (this.quiet += dt) < 0.25) this.lineAt += dt;   // many players only tell their place now and then
      this.hearing = at > 0 && this.quiet < 0.25;   // waiting, paused or over: the mouth rests
      if (at && !this.hearing && !line.audio && at > line.last - 0.3) { this.line = null; return; }
    }
    if (this.lineAt >= line.length && !line.audio) { if (this.loop) this.lineAt = 0; else this.line = null; }
  }
  behave(dt) {
    const b = this.b, use = b.use, S = this.S;
    this.since += dt;
    if (this.tour >= 0 && (this.tourLeft -= dt) <= 0) { this.tour = (this.tour + 1) % b.tour.length; this.perform(); }
    const e = b.expressions[this.expression], moving = e.moving && !this.custom;
    let target = new Float64Array(S), turn = [0, 0, 0], own = null;
    if (this.custom) target.set(this.custom);
    else {
      const v = once(e, [this.since]), n = e.shapes.length, o = e.out;
      e.shapes.forEach((s, i) => { target[s] = v[o[i]]; });
      turn = [0, 1, 2].map(i => (o[n + i] < 0 ? 0 : v[o[n + i]])); if (o[n + 3] >= 0) own = [v[o[n + 3]], v[o[n + 4]]];
    }
    if (this.line) this.hear(dt);
    const line = !!this.line && this.hearing, busy = line || !!this.held || !!this.custom || this.expression !== 'neutral'; let quick = moving ? 20 : 9, said = null, stress = 0;
    if (line) [said, stress] = this.mouthAt(this.lineAt + 0.02); else if (this.held) said = this.held;
    if (said) { for (let i = 0; i < S; i++) target[i] = target[i] * 0.6 + said[i]; quick = 55; }
    if (line) {
      const s = this.lineAt, beat = stress === 2 ? 1 : 0;
      for (const n of ['L', 'R']) { target[use['browOuter' + n]] += 0.05 + 0.25 * beat; target[use['browInner' + n]] += 0.05 + 0.18 * beat; }
      turn = [turn[0] + 0.05 * Math.sin(s * 1.1) + 0.02 * Math.sin(s * 2.7), turn[1] + 0.035 * Math.sin(s * 2.1) + (stress ? 0.012 : 0), turn[2] + 0.03 * Math.sin(s * 0.8)];
    }
    let drift = [0, 0, 0];
    if (this.idle) {
      const strength = Math.min(2, this.idle) * (line ? 0.7 : moving ? 0.4 : this.expression === 'neutral' || this.custom ? 1 : 0.75), L = this.life, extra = new Float64Array(S), now = this.living(dt, strength, busy, extra);
      const tone = line ? 1 : 1 + 0.07 * strength * (0.55 * Math.sin(L.t * 0.43 + L.phase[1]) + 0.3 * Math.sin(L.t * 0.97 + L.phase[5]) + 0.15 * Math.sin(L.t * 2.2 + L.phase[9]));
      for (let i = 0; i < S; i++) target[i] = target[i] * tone + extra[i];
      drift = now.head; turn = turn.map((v, i) => v + drift[i]);
      if (now.blink && this.blinks) { this.blink(); this.nextBlink = Math.max(this.nextBlink, 1.2); }
    }
    if (this.blinks && (this.nextBlink -= dt) <= 0) { this.blink(); if (this.random() < 0.15) this.nextBlink = 0.35; else this.nextBlink = 2 + this.random() * 3.5; }
    const shut = [0, 0]; let squeeze = 0;   // left, right
    this.lids = this.lids.filter(l => {
      l.at += dt; const c = 0.075, end = c + l.hold, v = l.at < c ? l.at / c : l.at < end ? 1 : 1 - (l.at - end) / 0.15;
      if (v <= 0 && l.at > end) return false;
      const k = v * v * (3 - 2 * v);
      if (l.side !== 'left') shut[1] = Math.max(shut[1], k); if (l.side !== 'right') shut[0] = Math.max(shut[0], k); if (l.side !== 'both') squeeze = Math.max(squeeze, k);
      return true;
    });
    if (this.glances && (this.nextGlance -= dt) <= 0) {
      const far = this.random() < (line ? 0.45 : 0.25), side = this.random() < 0.5 ? -1 : 1, x = this.random(), y = this.random();
      this.glance = far ? [side * (0.25 + x * 0.3), (y - 0.4) * 0.4] : [(x - 0.5) * 0.1, (y - 0.5) * 0.08];
      this.nextGlance = far ? 0.4 + this.random() * 0.8 : 0.7 + this.random() * 2.4;
    }
    if (line) own = null;
    const wander = this.glances ? this.glance : [0, 0], rolling = this.expression === 'eyeroll' && own && Math.hypot(own[0], own[1]) > 0.02, goal = this.spot && !rolling ? this.eyesTo(this.spot) : null, look = this.eyes;
    const gaze = goal ? [goal.eyes[0] + wander[0] * 0.06, goal.eyes[1] + wander[1] * 0.06] : this.lookAt ? this.lookAt.slice() : own ? [own[0] + wander[0] * 0.15, own[1] + wander[1] * 0.15] : wander.slice();
    for (let i = 0; i < 2; i++) this.swayed[i] += (drift[i] - this.swayed[i]) * (1 - Math.exp(-dt * 5));
    if (!goal && !this.lookAt) { gaze[0] -= this.swayed[0] / LOOK[0]; gaze[1] += this.swayed[1] / LOOK[1]; }
    if (goal) { turn[0] += clamp(goal.body[0] * 0.3, -0.4, 0.4); turn[1] -= clamp(goal.body[1] * 0.3, -0.3, 0.3); }
    look[2] += ((goal ? goal.meet : 0) - look[2]) * (1 - Math.exp(-dt * 12));
    const jump = 1 - Math.exp(-dt * (this.expression === 'eyeroll' || this.expression === 'bored' ? 16 : 32));
    for (let i = 0; i < 2; i++) look[i] += (gaze[i] - look[i]) * jump;
    if (squeeze) target[this.lids.some(l => l.side === 'left') ? use.smileL : use.smileR] += 0.4 * squeeze;
    target[use.lidsUp] = Math.max(0, look[1]) * 0.9; target[use.lidsDown] = Math.max(0, -look[1]) * (goal ? 0.42 : 0.9);
    const ease = 1 - Math.exp(-dt * quick), soft = 1 - Math.exp(-dt * 9), w = this.weights, base = this.base;
    for (let i = 0; i < S; i++) {
      const lid = i === use.blinkL ? 0 : i === use.blinkR ? 1 : -1, rate = i === use.lidsUp || i === use.lidsDown ? jump : b.mouth[i] || (lid >= 0 && moving) ? ease : soft;
      base[i] += (target[i] - base[i]) * rate; w[i] = lid >= 0 ? Math.max(base[i], shut[lid]) : base[i];
    }
    w[use.mouthClose] = w[use.jawOpen] * clamp(Math.max(w[use.lipsShut], w[use.lowerLipUp]), 0, 1);   // lips that have to meet do so whatever the jaw is doing
    w[use.eyeWideL] *= 1 - shut[0]; w[use.eyeWideR] *= 1 - shut[1]; w[use.lidsUp] *= 1 - Math.max(shut[0], shut[1]); w[use.lidsDown] *= 1 - Math.max(w[use.blinkL], w[use.blinkR], 0);
    for (let i = 0; i < 3; i++) this.head[i] += (turn[i] - this.head[i]) * (1 - Math.exp(-dt * (moving && this.since > 0.5 ? 14 : 5)));
  }
  eyesTo([x, y]) {
    const fit = Math.min(1, this.aspect / 0.98), z = 1.5, s = (CAMERA - z) / (CAMERA * this.zoom * 0.76 * fit), goal = [x * this.aspect * s, y * s, z], p = this.middle;
    const from = R => {
      const d = [0, 1, 2].map(i => goal[i] - (R[i] * p[0] + R[3 + i] * p[1] + R[6 + i] * p[2])), v = [0, 3, 6].map(c => R[c] * d[0] + R[c + 1] * d[1] + R[c + 2] * d[2]);
      return [Math.atan2(v[0], Math.max(0.05, v[2])), Math.atan2(v[1], Math.hypot(v[0], Math.max(0.05, v[2])))];
    };
    const now = from(rotation(this.yaw + this.head[0], this.pitch + this.head[1], this.head[2])), body = from(rotation(this.yaw, this.pitch, 0));
    const soft = (v, m) => { const k = Math.abs(v / m); return Math.sign(v) * (k < 0.7 ? k : 0.7 + 0.4 * Math.tanh((k - 0.7) / 0.4)); };
    return { eyes: [soft(now[0], LOOK[0]), soft(now[1], LOOK[1])], meet: 0.3 * Math.atan2(this.apart, Math.hypot(goal[0] - p[0], goal[1] - p[1], z - p[2])) / LOOK[0], body };
  }

  // ---- The mesh moves, the dots follow
  lit() {   // light on each control point
    const c = this.cur, T = this.face.triangles, n = new Float64Array(c.length), out = new Float64Array(c.length / 3);
    for (let t = 0; t < T.length; t += 3) {
      const a = T[t] * 3, b = T[t + 1] * 3, d = T[t + 2] * 3, ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2];
      let x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
      if (z < 0) { x = -x; y = -y; z = -z; }
      n[a] += x; n[a + 1] += y; n[a + 2] += z; n[b] += x; n[b + 1] += y; n[b + 2] += z; n[d] += x; n[d + 1] += y; n[d + 2] += z;
    }
    for (let i = 0; i < out.length; i++) out[i] = (n[i * 3] * -0.42 + n[i * 3 + 1] * 0.5 + n[i * 3 + 2] * 0.76) / (Math.sqrt(n[i * 3] * n[i * 3] + n[i * 3 + 1] * n[i * 3 + 1] + n[i * 3 + 2] * n[i * 3 + 2]) || 1);
    return out;
  }
  deform(k) {
    const f = this.face, rest = f.points, c = this.cur, w = this.weights, use = this.b.use, B = f.bind, T = f.triangles, P = f.positions, pos = this.pos, look = this.eyes;
    c.set(rest);
    for (let s = 0; s < this.S; s++) { const m = f.pull[s], v = w[s] / 1000; if (Math.abs(w[s]) >= 0.002) for (let i = 0; i < m.length; i += 4) { const p = m[i] * 3; c[p] += m[i + 1] * v; c[p + 1] += m[i + 2] * v; c[p + 2] += m[i + 3] * v; } }
    const light = this.lit(), light0 = this.light0;
    for (let i = 0; i < this.count; i++) {
      const t = B[i * 3] * 3, v = B[i * 3 + 1] / 100, q = B[i * 3 + 2] / 100, u = 1 - v - q, a = T[t], b = T[t + 1], d = T[t + 2];
      for (let j = 0; j < 3; j++) pos[i * 3 + j] = P[i * 3 + j] + u * (c[a * 3 + j] - rest[a * 3 + j]) + v * (c[b * 3 + j] - rest[b * 3 + j]) + q * (c[d * 3 + j] - rest[d * 3 + j]);
      this.light[i] = clamp(1 + 1.1 * (u * (light[a] - light0[a]) + v * (light[b] - light0[b]) + q * (light[d] - light0[d])), 0.5, 1.35);
    }
    this.turnEye('R', look[0] + look[2]); this.turnEye('L', look[0] - look[2]);
    for (const [g, s] of [['lidR', use.blinkR], ['lidL', use.blinkL]]) { const [first, n] = f.groups[g]; this.visible.fill(clamp((w[s] + 0.7 * w[use.lidsDown] - 0.15) / 0.5, 0, 1), first, first + n); }
    // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
    const R = this.R = rotation(this.yaw + this.head[0], this.pitch + this.head[1], this.head[2]), turned = clamp((Math.hypot(look[0], look[1]) - 0.1) / 0.15, 0, 1);
    const seen = (a, i) => { const s = CAMERA / (CAMERA - (R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2])); return [(R[0] * a[i] + R[3] * a[i + 1] + R[6] * a[i + 2]) * s, (R[1] * a[i] + R[4] * a[i + 1] + R[7] * a[i + 2]) * s]; };
    // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
    const out = f.tongue && w[use.tongueShow] > 0.01 ? w[use.tongueShow] : 0, front = c[f.contours.mouth.reduce((a, b) => (c[b * 3 + 1] < c[a * 3 + 1] ? b : a)) * 3 + 2];
    for (const o of this.openings) {
      const ring = o.ring.map(p => seen(c, p * 3)), m = ring.length;
      for (let i = o.from; i < o.from + o.n; i++) {
        const [x, y] = seen(pos, i * 3); let inside = 0;
        for (let a = 0, b = m - 1; a < m; b = a++) if ((ring[a][1] > y) !== (ring[b][1] > y) && x < (ring[b][0] - ring[a][0]) * (y - ring[a][1]) / (ring[b][1] - ring[a][1]) + ring[a][0]) inside = 1 - inside;
        if (f.tongue && B[i * 3] >= f.tongue[0]) inside = inside || pos[i * 3 + 2] > front ? Math.min(1, out) : 0;
        this.visible[i] += (inside * (this.part[i] === 1 ? 1 - turned : this.part[i] === 2 ? turned : 1) - this.visible[i]) * k;
      }
    }
    const [first, n] = f.groups.skin;
    if (out) this.cover(k, seen, first, n, front); else if (this.covered) this.visible.fill(1, first, first + n);
    this.covered = !!out;
  }
  cover(k, seen, first, n, front) {   // hides the skin behind the tongue and a little beyond its edge, which gives it an outline
    const f = this.face, T = f.triangles, c = this.cur, pos = this.pos, R = this.R, depth = (a, i) => R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2], list = [];
    for (let t = f.tongue[0]; t < f.tongue[0] + f.tongue[1]; t++) {
      const [a, b, d] = [0, 1, 2].map(j => { const p = T[t * 3 + j] * 3; return [...seen(c, p), depth(c, p), c[p + 2]]; }), size = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
      if (Math.abs(size) > 1e-9) list.push([a, b, d, size]);
    }
    for (let i = first; i < first + n; i++) {
      const [x, y] = seen(pos, i * 3), z = depth(pos, i * 3);
      const hidden = list.some(([a, b, d, size]) => {
        const v = ((x - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (y - a[1])) / size, q = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / size;
        return v >= -0.25 && q >= -0.25 && v + q <= 1.25 && z < a[2] + v * (b[2] - a[2]) + q * (d[2] - a[2]) && a[3] + v * (b[3] - a[3]) + q * (d[3] - a[3]) > front;
      });
      this.visible[i] += ((hidden ? 0 : 1) - this.visible[i]) * k;
    }
  }
  turnEye(side, x0) {   // every eyeball dot sits on a ball that turns behind the lids
    const [first, n] = this.face.groups['eye' + side], [cx, cy, r] = this.face.eyes[side].ball.map(v => v / 1000), P = this.face.positions, pos = this.pos;
    const a = x0 * LOOK[0], b = this.eyes[1] * LOOK[1], ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(b), sb = Math.sin(b);
    for (let i = first * 3; i < (first + n) * 3; i += 3) {
      const x = (P[i] - cx) / r, y = (P[i + 1] - cy) / r, z = Math.sqrt(Math.max(0, 1 - x * x - y * y)), y1 = y * cb + z * sb, z1 = z * cb - y * sb;
      pos[i] = P[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = P[i + 1] + r * (y1 - y); pos[i + 2] = P[i + 2] + r * (z1 * ca - x * sa - z);
    }
  }
  flatten() {
    const P = this.face.positions, n = this.count, rows = 48, lo = new Float64Array(rows), hi = new Float64Array(rows), X = new Float64Array(n), Y = new Float64Array(n); let low = Infinity, high = -Infinity;
    for (let i = 0; i < n; i++) { low = Math.min(low, P[i * 3 + 1]); high = Math.max(high, P[i * 3 + 1]); }
    const at = i => (P[i * 3 + 1] - low) / (high - low), side = (l, y) => { const f = clamp(y * rows - 0.5, 0, rows - 1.001), r = Math.floor(f); return l[r] + (l[r + 1] - l[r]) * (f - r); };
    for (let i = 0; i < n; i++) { const r = Math.min(rows - 1, Math.floor(at(i) * rows)); lo[r] = Math.min(lo[r], P[i * 3]); hi[r] = Math.max(hi[r], P[i * 3]); }
    for (let i = 0; i < n; i++) { const y = at(i), a = side(lo, y), b = side(hi, y); X[i] = clamp((P[i * 3] - a) / Math.max(0.05, b - a) * 2 - 1, -1, 1); Y[i] = y * 2 - 1; }
    return [X, Y];
  }

  // ---- The picture
  /** Works out the dots for a picture of this size and returns how many there are. Read them with dot(). */
  dots(width, height) {
    const N = this.count, f = this.face, F = f.normals, C = f.colors, act = this.act, move = act && act.move, pos = this.pos, [r0, r1, r2, r3, r4, r5, r6, r7, r8] = this.R;
    this.aspect = width / height;
    if (this.gone && !act) return 0;
    const fit = Math.min(1, this.aspect / 0.98), tall = 1 / (0.76 * this.zoom * fit), px = 0.92 * fit * this.zoom * height * this.dotSize, scale = 0.76 * fit * this.zoom, dye = this.mode === 'photo' ? 0 : this.mode === 'depth' ? 2 : 1, { mono, near, far } = this, mid = this.mid || near.map((v, j) => (v + far[j]) / 2);
    let S = null, o = null;
    if (move) {
      const k = act.length > 0 ? Math.min(1, act.t / act.length) : 1, v = once(move, [act.way === 'enter' ? 1 - k : k, act.clock, tall * this.aspect, tall]);
      S = this.slots = this.slots || []; o = move.out; while (S.length < move.slots) S.push(new Float64Array(N));
      for (let i = 0; i < N; i++) {
        let x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2]; S[6][i] = x; S[7][i] = y;
        if (move.view) { const t = x, u = y, q = a, r = b; x = r0 * t + r3 * u + r6 * z; y = r1 * t + r4 * u + r7 * z; z = r2 * t + r5 * u + r8 * z; a = r0 * q + r3 * r + r6 * c; b = r1 * q + r4 * r + r7 * c; c = r2 * q + r5 * r + r8 * c; }
        S[0][i] = x; S[1][i] = y; S[2][i] = z; S[3][i] = a; S[4][i] = b; S[5][i] = c; S[8][i] = i * 0.61803398875 % 1; S[9][i] = i * 0.7548776662 % 1; S[10][i] = i * 0.5698402910 % 1; S[11][i] = this.flat[0][i]; S[12][i] = this.flat[1][i];
      }
      each(move, v, S, N);
    }
    const out = this.table = this.table || new Float64Array(N * 7), depth = this.depth = this.depth || new Float64Array(N), get = j => (o[j] >= 0 ? S[o[j]] : j < 6 ? S[j] : null), g = move && Array.from({ length: 15 }, (_, j) => get(j));
    let n = 0, low = Infinity, high = -Infinity;
    for (let i = 0; i < N; i++) {
      const alive = this.visible[i]; if (alive < 0.05) continue;
      let x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2], fade = 1, glow = 0, grow = 1, loose = 0, dyed = 0, even = 0; const deep = z;
      if (move) { x = g[0][i]; y = g[1][i]; z = g[2][i]; a = g[3][i]; b = g[4][i]; c = g[5][i]; if (g[6]) fade = g[6][i]; if (g[7]) glow = g[7][i]; if (g[8]) grow = g[8][i]; if (g[9]) loose = g[9][i]; if (g[10]) dyed = g[10][i]; if (g[11]) even = g[11][i]; }
      if (!move || !move.view) { const t = x, u = y, q = a, r = b; x = r0 * t + r3 * u + r6 * z; y = r1 * t + r4 * u + r7 * z; z = r2 * t + r5 * u + r8 * z; a = r0 * q + r3 * r + r6 * c; b = r1 * q + r4 * r + r7 * c; c = r2 * q + r5 * r + r8 * c; }
      const w = CAMERA - z; if (w < 0.1) continue;
      const close = CAMERA / w, lum = Math.min(1, this.owns[i] * this.lift) * (1 - even) + 0.72 * even, facing = (c * w - a * x - b * y) / Math.sqrt(x * x + y * y + w * w) * (1 - loose) + loose, alpha = clamp(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(alive, 0, 0.6);
      if (alpha < 0.12) continue;
      const bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * this.light[i] * (1 + glow), D = dye === 2 ? ramp(deep, -0.75, 0.8) : 0, at = n * 7;
      for (let j = 0; j < 3; j++) {
        let q = dye === 0 ? Math.pow(C[i * 3 + j], 0.96) * 1.12 + 0.035 : dye === 1 ? mono[j] * (0.16 + 1.05 * lum) : (D < 0.5 ? far[j] + (mid[j] - far[j]) * D * 2 : mid[j] + (near[j] - mid[j]) * (D * 2 - 1)) * (0.5 + 0.75 * lum);
        if (dyed) q += ((g[12 + j] ? g[12 + j][i] : 1) * (0.3 + 0.85 * lum) - q) * dyed;
        out[at + 3 + j] = clamp(q * bright, 0, 1);
      }
      out[at] = (x * close * scale / this.aspect + 1) * width / 2; out[at + 1] = (1 - y * close * scale) * height / 2; out[at + 2] = Math.max(1, px * close * grow * f.sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive)); out[at + 6] = alpha;
      if (z < low) low = z; if (z > high) high = z; depth[n++] = z;
    }
    // From back to front, in one pass over 4096 steps of depth. That is much faster than sorting.
    const count = new Int32Array(4097), order = this.order = this.order || new Int32Array(N), k = 4095 / Math.max(1e-9, high - low);
    for (let i = 0; i < n; i++) count[Math.floor((depth[i] - low) * k) + 1]++;
    for (let i = 0; i < 4096; i++) count[i + 1] += count[i];
    for (let i = 0; i < n; i++) order[count[Math.floor((depth[i] - low) * k)]++] = i;
    return n;
  }
  /** One dot of the last dots() call: 0 x, 1 y, 2 size in pixels, 3 red, 4 green, 5 blue, 6 opacity from 0 to 1. The dots at the back come first. */
  dot(number, what) { return this.table[this.order[number] * 7 + what]; }
  /** Draws the face into a picture: 4 bytes per pixel, red, green, blue, opacity, with the colours already multiplied by the opacity. */
  paint(width, height, pixels = new Uint8ClampedArray(width * height * 4)) {
    const g = this.background, n = this.dots(width, height), out = this.table, words = new Uint32Array(pixels.buffer, pixels.byteOffset, width * height);
    words.fill(g ? (255 << 24 | Math.round(g[2] * 255) << 16 | Math.round(g[1] * 255) << 8 | Math.round(g[0] * 255)) >>> 0 : 0);
    for (let k = 0; k < n; k++) {
      const at = this.order[k] * 7, x = out[at], y = out[at + 1], half = out[at + 2] / 2, r = out[at + 3] * 255, gr = out[at + 4] * 255, b = out[at + 5] * 255, alpha = out[at + 6];
      const x0 = Math.max(0, Math.floor(x - half)), x1 = Math.min(width - 1, Math.ceil(x + half)), y0 = Math.max(0, Math.floor(y - half)), y1 = Math.min(height - 1, Math.ceil(y + half));
      for (let v = y0; v <= y1; v++) for (let u = x0; u <= x1; u++) {
        const dx = (u + 0.5 - x) / half, dy = (v + 0.5 - y) / half, d = dx * dx + dy * dy; if (d >= 1) continue;
        const a = d < 0.6084 ? alpha : alpha * (1 - ramp(Math.sqrt(d), 0.78, 1)), i = (v * width + u) * 4, rest = 1 - a;
        pixels[i] = r * a + pixels[i] * rest; pixels[i + 1] = gr * a + pixels[i + 1] * rest; pixels[i + 2] = b * a + pixels[i + 2] * rest; pixels[i + 3] = 255 * a + pixels[i + 3] * rest;
      }
    }
    return pixels;
  }
  /**
   * Shows the face on a <canvas> and keeps it moving while it can be seen. Returns a function that stops it.
   * With { webgl: true } the graphics card draws the dots, which is much faster for a large face. Without WebGL in the browser it draws them itself.
   */
  attach(canvas, { webgl = false } = {}) {
    let last = 0, raf = 0, seen = true;
    const wake = () => { if (seen && !raf) { last = 0; raf = requestAnimationFrame(frame); } }, draw = (webgl && onCard(this, canvas, wake)) || onPage(this, canvas);
    const frame = now => {
      const k = Math.min(devicePixelRatio || 1, 2), w = Math.max(1, Math.round(canvas.clientWidth * k)), h = Math.max(1, Math.round(canvas.clientHeight * k));
      raf = seen && !this.paused ? requestAnimationFrame(frame) : 0;
      if (!this.paused) this.step(Math.min(0.05, (now - (last || now)) / 1000)); last = now;
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      draw(w, h);
    };
    const watch = new IntersectionObserver(([e]) => { seen = e.isIntersecting; wake(); }), size = new ResizeObserver(wake); watch.observe(canvas); size.observe(canvas); this.views.add(wake);
    wake();
    return () => { seen = false; cancelAnimationFrame(raf); watch.disconnect(); size.disconnect(); this.views.delete(wake); };
  }
  /** A face shown with attach() holds still and takes no computing time, until resume(). A voice goes on. */
  pause() { this.paused = true; }
  resume() { this.paused = false; this.views.forEach(wake => wake()); }
}

// Two ways to draw on a canvas: with the picture of paint(), or with WebGL.
function onPage(player, canvas) {
  const c = canvas.getContext('2d'); let image = null;
  return (w, h) => {
    if (!image || image.width !== w || image.height !== h) image = c.createImageData(w, h);
    const p = player.paint(w, h, image.data);
    if (!player.background) for (let i = 3; i < p.length; i += 4) { const a = p[i]; if (a && a < 255) { p[i - 3] = p[i - 3] * 255 / a; p[i - 2] = p[i - 2] * 255 / a; p[i - 1] = p[i - 1] * 255 / a; } }   // a canvas wants plain colours
    c.putImageData(image, 0, 0);
  };
}
const PLACE = `attribute vec3 at; attribute vec4 dye; uniform vec2 size; varying vec4 colour; varying float wide;
void main() { gl_Position = vec4(at.x / size.x * 2. - 1., 1. - at.y / size.y * 2., 0., 1.); gl_PointSize = at.z + 1.; wide = at.z; colour = dye; }`;
const ROUND = `precision mediump float; varying vec4 colour; varying float wide;
void main() { float d = length(gl_PointCoord - .5) * 2. * (wide + 1.) / wide, a = (1. - smoothstep(.78, 1., d)) * colour.a; gl_FragColor = vec4(colour.rgb * a, a); }`;
function onCard(player, canvas, wake) {
  const gl = canvas.getContext('webgl', { antialias: false, depth: false }); if (!gl) return null;
  let program = null, size = null; const data = new Float32Array(player.count * 7);
  const prepare = () => {
    program = gl.createProgram();
    for (const [type, code] of [[gl.VERTEX_SHADER, PLACE], [gl.FRAGMENT_SHADER, ROUND]]) { const s = gl.createShader(type); gl.shaderSource(s, code); gl.compileShader(s); gl.attachShader(program, s); }
    gl.linkProgram(program); gl.useProgram(program); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    for (const [name, count, first] of [['at', 3, 0], ['dye', 4, 12]]) { const a = gl.getAttribLocation(program, name); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, count, gl.FLOAT, false, 28, first); }
    size = gl.getUniformLocation(program, 'size'); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  };
  canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); program = null; });   // the browser may take it away, and gives it back later
  canvas.addEventListener('webglcontextrestored', wake);
  return (w, h) => {
    if (gl.isContextLost()) return;
    if (!program) prepare();
    const n = player.dots(w, h), g = player.background;
    for (let i = 0; i < n; i++) { const from = player.order[i] * 7; for (let j = 0; j < 7; j++) data[i * 7 + j] = player.table[from + j]; }
    gl.viewport(0, 0, w, h); gl.clearColor(...(g || [0, 0, 0]), g ? 1 : 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(size, w, h); gl.bufferData(gl.ARRAY_BUFFER, data.subarray(0, n * 7), gl.STREAM_DRAW); gl.drawArrays(gl.POINTS, 0, n);
  };
}

/** <mascaron-face src="ana.masc" mode="photo" expression="smile" webgl></mascaron-face>. Its `player` does the rest. */
if (typeof customElements !== 'undefined' && !customElements.get('mascaron-face')) customElements.define('mascaron-face', class extends HTMLElement {
  async connectedCallback() {
    const canvas = document.createElement('canvas'); canvas.style.cssText = 'display:block;width:100%;height:100%';
    canvas.setAttribute('role', 'img'); canvas.setAttribute('aria-label', this.getAttribute('aria-label') || 'A face made of dots');
    if (getComputedStyle(this).display === 'inline') this.style.display = 'block';
    this.replaceChildren(canvas); this.alive = true;
    const face = await load(this.getAttribute('src')); if (!this.alive) return;
    this.player = new Player(face, { mode: this.getAttribute('mode') || 'mono' });
    await Promise.all((this.getAttribute('languages') || '').split(/\s+/).filter(Boolean).map(file => this.player.learn(file)));
    if (this.getAttribute('expression')) this.player.express(this.getAttribute('expression'));
    this.stop = this.player.attach(canvas, { webgl: this.hasAttribute('webgl') }); this.dispatchEvent(new Event('ready'));
  }
  disconnectedCallback() { this.alive = false; if (this.stop) this.stop(); }
});

// Column by column: tilt, then turn, then nod.
function rotation(yaw, pitch, roll) {
  const cy = Math.cos(yaw), sy = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch), cr = Math.cos(roll), sr = Math.sin(roll);
  return [cy * cr, sp * sy * cr + cp * sr, -cp * sy * cr + sp * sr, -cy * sr, -sp * sy * sr + cp * cr, cp * sy * sr + sp * cr, sy, -sp * cy, cp * cy];
}
