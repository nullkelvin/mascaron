  // ---- Mouth shapes --------------------------------------------------------------------------
  // The 22 visemes, numbered as in Azure text-to-speech, so its events can drive the face directly.
  // A shape with `to` glides from the first pose to the second. `hold` is how firmly it resists its neighbours:
  // lips must really close for p, b, m, while h simply borrows the shape of the next vowel.
  const VISEMES = [
    { id: 0, ipa: 'rest', hold: 0.9, pose: { lipsShut: 0.55 } },
    { id: 1, ipa: 'æ ə ʌ', hold: 1, pose: { jawOpen: 0.25, lowerDown: 0.2, stretch: 0.14 } },
    { id: 2, ipa: 'ɑ', hold: 1.2, pose: { jawOpen: 0.47, lowerDown: 0.22 } },
    { id: 3, ipa: 'ɔ', hold: 1.4, pose: { jawOpen: 0.38, funnel: 0.45, pucker: 0.35 } },
    { id: 4, ipa: 'ɛ ʊ', hold: 1, pose: { jawOpen: 0.23, stretch: 0.32, lowerDown: 0.18, tongueHigh: 0.35 } },
    { id: 5, ipa: 'ɝ', hold: 1.3, pose: { jawOpen: 0.16, funnel: 0.3, pucker: 0.45, lipsShut: 0.1, tongueHigh: 0.4, tongueBack: 0.3 } },
    { id: 6, ipa: 'j i ɪ', hold: 1.1, pose: { jawOpen: 0.08, stretch: 0.52, smile: 0.24, lowerDown: 0.2, tongueHigh: 1 } },
    { id: 7, ipa: 'w u', hold: 2, pose: { jawOpen: 0.07, pucker: 1.4, funnel: 0.08, lipsShut: 0.5, tongueBack: 0.4 } },
    { id: 8, ipa: 'o', hold: 1.5, pose: { jawOpen: 0.26, funnel: 0.35, pucker: 0.95, lipsShut: 0.1 } },
    { id: 9, ipa: 'aʊ', hold: 1.3, pose: { jawOpen: 0.46, lowerDown: 0.2 }, to: { jawOpen: 0.09, pucker: 1.2, funnel: 0.1, lipsShut: 0.35 } },
    { id: 10, ipa: 'ɔɪ', hold: 1.3, pose: { jawOpen: 0.36, funnel: 0.45, pucker: 0.4 }, to: { jawOpen: 0.1, stretch: 0.45, smile: 0.2, tongueHigh: 0.9 } },
    { id: 11, ipa: 'aɪ', hold: 1.2, pose: { jawOpen: 0.46, lowerDown: 0.22 }, to: { jawOpen: 0.12, stretch: 0.42, smile: 0.2, tongueHigh: 0.9 } },
    { id: 12, ipa: 'h', hold: 0.3, pose: { jawOpen: 0.22, lowerDown: 0.12 } },
    { id: 13, ipa: 'ɹ', hold: 1.4, pose: { jawOpen: 0.11, funnel: 0.35, pucker: 0.5, lipsShut: 0.15, tongueUp: 0.4 } },
    { id: 14, ipa: 'l', hold: 1, pose: { jawOpen: 0.2, lowerDown: 0.24, tongueUp: 1 } },
    { id: 15, ipa: 's z', hold: 1.7, pose: { jawOpen: 0.02, stretch: 0.34, lowerDown: 0.3, upperUp: 0.14, tongueHigh: 0.4 } },
    { id: 16, ipa: 'ʃ tʃ dʒ ʒ', hold: 3, pose: { jawOpen: 0.03, funnel: 0.42, pucker: 0.6, lowerDown: 0.22, upperUp: 0.12, tongueHigh: 0.4 } },
    { id: 17, ipa: 'ð', hold: 3, pose: { jawOpen: 0.16, lowerDown: 0.28, upperUp: 0.12, tongueOut: 1 } },
    { id: 18, ipa: 'f v', hold: 10, pose: { jawOpen: 0.04, lowerLipUp: 1, bite: 0.28, upperUp: 0.34 } },
    { id: 19, ipa: 'd t n θ', hold: 0.9, pose: { jawOpen: 0.11, lowerDown: 0.26, stretch: 0.14, tongueUp: 0.85 } },
    { id: 20, ipa: 'k ɡ ŋ', hold: 0.5, pose: { jawOpen: 0.2, stretch: 0.12, lowerDown: 0.14, tongueBack: 1 } },
    { id: 21, ipa: 'p b m', hold: 14, pose: { lipsShut: 1.08 } }
  ];
  // The 15 names used by Meta / Oculus lip sync.
  const META = { sil: 0, pp: 21, ff: 18, th: 17, dd: 19, kk: 20, ch: 16, ss: 15, nn: 19, rr: 13, aa: 2, e: 4, ih: 6, i: 6, oh: 8, o: 8, ou: 7, u: 7 };

  // Every IPA letter goes to the shape that looks like it: [viseme, strength, seconds].
  // Where Azure files a sound under a shape that looks different (θ with t, ʊ with ɛ), this uses the closer look.
  const IPA = {};
  const V = 0.115, D = 0.18, C = 0.075, L = 0.062;
  const put = (letters, id, strength, secs) => letters.split(' ').forEach(k => { IPA[k] = [id, strength, secs]; });
  put('æ', 1, 1.35, V); put('ʌ ɐ ɜ ɞ', 1, 1.05, V); put('ə ɘ ɵ', 1, 0.75, 0.08);
  put('a ɑ ɶ', 2, 1, V); put('ɔ ɒ', 3, 1, V); put('œ', 3, 0.8, V); put('ɛ', 4, 1, V); put('e', 4, 0.9, V);
  put('ɝ ɚ', 5, 1, V); put('i', 6, 1, V); put('ɪ', 6, 0.75, 0.09); put('ɨ', 6, 0.5, V); put('ɯ', 6, 0.6, V);
  put('u y', 7, 1, V); put('ʊ ʏ ʉ', 7, 0.7, 0.09); put('o', 8, 1, V); put('ø', 8, 0.95, V); put('ɤ', 1, 0.9, V);
  put('aʊ au̯ aw', 9, 1, D); put('ɔɪ ɔʏ oɪ', 10, 1, D); put('aɪ ai̯', 11, 1, D);
  put('h ɦ ʔ ħ ʕ ʜ ʢ ʡ', 12, 1, 0.055); put('ɹ ɻ', 13, 1, C);
  put('l ɫ ɭ ʎ ɬ ɮ ʟ ɺ ǁ', 14, 1, C); put('s z', 15, 1, C); put('ʃ ʒ ʂ ʐ ɕ ʑ ɧ', 16, 1, 0.085);
  put('tʃ dʒ tʂ dʐ tɕ dʑ ʧ ʤ ʨ ʥ', 16, 1, 0.1); put('ts dz ʦ ʣ', 15, 1, 0.095); put('θ ð', 17, 1, 0.085);
  put('f v ɱ ʋ ⱱ', 18, 1, 0.08); put('pf', 18, 1, 0.1); put('t d n ɾ ʈ ɖ ɳ ɽ ɗ ǀ ǃ ǂ', 19, 1, L); put('r', 19, 1, C);
  put('k g ɡ ŋ x ɣ q ɢ χ ʁ ʀ ɴ ç ʝ c ɟ ɲ ɰ ɠ ʄ ʛ', 20, 1, 0.07); put('j', 6, 0.85, 0.055); put('w ʍ', 7, 0.95, 0.07); put('ɥ', 7, 0.9, 0.06);
  put('p b m ɸ β ɓ ʙ ʘ', 21, 1, 0.085);

  // Kokoro has letters of its own for some sounds
  const KOKORO = { A: 'eɪ', I: 'aɪ', O: 'oʊ', W: 'aʊ', Y: 'ɔɪ', Q: 'əʊ', ᵊ: 'ə', ᵻ: 'ɪ' };

  // IPA text to mouth cues. Stress and length marks count; tones, ties and other marks are skipped. It can go on from the piece before.
  function readIPA(text, rate, before) {
    const cues = [], k = 1 / (rate || 1), s = text.replace(/[AIOWYQᵊᵻ]/g, c => KOKORO[c]).replace(/ç/g, '\u0001').normalize('NFD').replace(/\u0001|c\u0327/g, 'ç').replace(/[\u0361\u035c]/g, '');
    let t = 0, stress = before ? before.stress : 0, fresh = before ? before.fresh : true;
    const add = (id, strength, secs, st) => { cues.push({ id, strength, start: t, end: t += secs * k, stress: st || 0 }); };
    for (let i = 0; i < s.length;) {
      const key = IPA[s.substr(i, 3)] ? s.substr(i, 3) : IPA[s.substr(i, 2)] ? s.substr(i, 2) : s[i], hit = IPA[key];
      i += key.length;
      if (hit) {
        const vowel = hit[0] >= 1 && hit[0] <= 11 && key !== 'j' && key !== 'w' && key !== 'ɥ';
        const long = s[i] === 'ː' ? 1.45 : 1;
        add(hit[0], hit[1] * (vowel && stress ? 1.12 : 1), hit[2] * long * (vowel && stress ? 1.2 : 1), vowel && stress ? (fresh ? 2 : 1) : 0);   // 2: first beat of a phrase
        if (vowel && stress) { stress = 0; fresh = false; }
      } else if (key === 'ˈ' || key === "'") stress = 1;
      else if (/[.!?…‖]/.test(key) && !(key === '.' && IPA[s[i]])) { add(0, 1, 0.5); fresh = true; }
      else if (/[,;:|–—]/.test(key)) { add(0, 0.8, 0.26); fresh = true; }
    }
    return { cues, length: t + 0.18, stress, fresh };
  }

  // One sound with a time: the number or the name of a mouth shape, or phonetic text of any length. Nothing comes back for marks alone, such as a stress.
  function readPiece(v, before) {
    const one = id => ({ cues: [{ id, strength: 1, start: 0, end: 1, stress: 0 }], stress: before.stress, fresh: before.fresh });
    if (typeof v === 'number' || META[v.toLowerCase()] !== undefined) return one(visemeId(v));
    const line = readIPA(v, 1, before);
    if (line.cues.some(c => c.id)) trim(line.cues);
    else if (line.cues.length || !v.trim()) line.cues = one(0).cues;   // a pause or a space
    return line;
  }
  // Without the pause at the end
  function trim(cues) { while (cues.length && !cues[cues.length - 1].id) cues.pop(); }

  // Timed sounds: [{ sound: 'ʃ', at: 0.12 }], [{ viseme: 16, at: 0.12 }] or [['ʃ', 0.12]], seconds from the start.
  function readTimed(list, length) {
    let before = { stress: 0, fresh: true };
    const items = list.map(x => (Array.isArray(x) ? { sound: x[0], at: x[1] } : x)).map(x => ({ at: +x.at || 0, to: x.to, x })).sort((a, b) => a.at - b.at)
      .filter(it => {
        const x = it.x;
        before = readPiece(x.viseme !== undefined ? visemeId(x.viseme) : typeof x.sound === 'number' ? x.sound : String(x.sound || ''), before);
        it.parts = before.cues; if (x.strength) it.parts.forEach(c => { c.strength *= x.strength; });
        return it.parts.length;
      }), cues = [];
    items.forEach((it, n) => {
      const next = items[n + 1], parts = it.parts, span = parts[parts.length - 1].end, many = parts.length > 1, end = it.to || (next ? next.at : Math.max(length || 0, it.at + (many ? span : 0.14)));
      // a shape never lingers: after a long gap in the list the mouth relaxes
      const stop = it.to || !(many || parts[0].id) ? end : Math.min(end, it.at + (many ? 1.5 * span : 0.45));
      for (const p of parts) cues.push({ id: p.id, strength: p.strength, stress: p.stress, start: it.at + p.start / span * (stop - it.at), end: it.at + p.end / span * (stop - it.at) });
    });
    return { cues, length: Math.max(length || 0, (cues.length ? cues[cues.length - 1].end : 0) + 0.18) };
  }
  // Makes a line last as long as its voice
  function fit(line, length) {
    if (!(length > 0 && length < 1e6)) return line;
    trim(line.cues);
    const k = line.cues.length ? length / line.cues[line.cues.length - 1].end : 1;
    for (const c of line.cues) { c.start *= k; c.end *= k; }
    line.length = length + 0.18; return line;
  }
  function visemeId(v) {
    const id = typeof v === 'number' ? v : META[String(v).toLowerCase()] !== undefined ? META[String(v).toLowerCase()] : IPA[v] ? IPA[v][0] : NaN;
    if (!VISEMES[id]) throw new Error('Unknown viseme "' + v + '": use 0-21, a Meta name such as "PP", or an IPA letter');
    return id;
  }

  // The mouth at time t: neighbouring shapes blend, firm ones win.
  function mouthAt(line, t) {
    const out = {};
    let total = 0, stress = 0;
    for (const c of line.cues) {
      if (c.end < t - 0.16) continue;
      if (c.start > t + 0.16) break;
      const v = VISEMES[c.id], d = t < c.start ? c.start - t : t > c.end ? t - c.end : 0, w = v.hold * Math.exp(-Math.pow(d / 0.05, 2));
      const g = v.to ? Math.max(0, Math.min(1, ((t - c.start) / Math.max(1e-9, c.end - c.start) - 0.3) / 0.5)) : 0;
      for (const n in v.pose) out[n] = (out[n] || 0) + v.pose[n] * (1 - g) * c.strength * w;
      if (g) for (const n in v.to) out[n] = (out[n] || 0) + v.to[n] * g * c.strength * w;
      total += w;
      if (d === 0 && c.stress) stress = c.stress;
    }
    if (total < 0.02) return { pose: { lipsShut: 0.4 }, stress: 0 };
    const pull = Math.max(total, 0.6);
    for (const n in out) out[n] /= pull;
    return { pose: out, stress };
  }

  // ---- Text to sounds ----------------------------------------------------------------------------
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
  // English is built in. Mascaron.learn() adds the others, from .lang files
  const LANGUAGES = new Map([['en', new Language(ENGLISH)]]);
  async function learn(file) {
    if (typeof file === 'string' || file instanceof URL) { const answer = await fetch(file); if (!answer.ok) throw new Error(file + ': ' + answer.status); file = await answer.arrayBuffer(); }
    const b = new Uint8Array(file), head = new DataView(b.buffer, b.byteOffset, b.byteLength);
    if (b.length < 12 || String.fromCharCode(...b.subarray(0, 4)) !== 'MASL') throw new Error('This is not a .lang file');
    if (b[4] !== 1) throw new Error('This .lang file has version ' + b[4] + '. This face reads version 1');
    const size = head.getUint32(8, true);
    if (size > 64e6) throw new Error('This .lang file is too large');
    const text = new Uint8Array(await new Response(new Blob([b.subarray(12)]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer());
    if (text.length !== size) throw new Error('This .lang file is damaged');
    const l = new Language(JSON.parse(new TextDecoder().decode(text)));
    LANGUAGES.set(l.code, l);
    return l.code;
  }
  const toIPA = (text, lang) => readText(LANGUAGES, text, lang);
