/*
 * A 3D face made of dots that can talk, laugh, blink and pull faces. Made with Mascaron.
 * No dependencies (plain WebGL).
 *
 * The code: Copyright 2026 The Mascaron authors, Apache License 2.0,
 * http://www.apache.org/licenses/LICENSE-2.0. That licence doesn't cover the face itself.
 *
 *   <div data-mascaron style="height:600px"></div>
 *   <script src="portrait.js"></script>
 *
 * or by hand:
 *   const face = Mascaron.mount(document.querySelector('#box'), { mode: 'photo', expression: 'smile' });
 *   face.express('laugh');         // any name in Mascaron.expressions; it stays until the next one, also while she talks
 *   face.demo();                   // everything in turn; face.demo('talk') repeats a sample speech
 *   face.blink();  face.wink();    // one-off, on top of the current expression
 *   face.shape({ smile: 0.5, browOuterL: 1 });  // your own mix, see rig.shapes in the data; L and R are the person's own
 *   face.look(0.5, 0.2);  face.look(null);      // turn the eyes (right, up; -1 to 1); let them wander again
 *
 * Eyes that follow something. Points are [x, y] in the face's box: -1 to 1, right and up.
 *   face.follow('pointer');                       // the mouse or a finger, anywhere on the page
 *   face.follow(document.querySelector('#buy'));  // an element, also while it moves
 *   face.follow([0.8, 0.5]);                      // a point
 *   face.follow([[-1, 0], [0, 1], [1, 0]], { duration: 4, loop: true, move: 'curve' });  // a path; or 'line', 'jump'
 *   face.follow(t => [Math.sin(t), 0]);           // your own function of the seconds since it began
 *   face.follow(null);                            // stop
 *   face.set({ mode: 'photo' });  face.rotate(0.5, 0);  face.destroy();
 *
 * Dot animations, see Mascaron.animations. Each returns a promise that resolves when it ends.
 *   face.enter('rain');  face.exit('shatter');    // arrive and leave; each of these works both ways
 *   face.animate('heart', { duration: 5 });       // for fun, in place
 *
 * Several faces on one page: load their files one after another and choose with
 *   <div data-mascaron="anna"></div>   or   Mascaron.mount(box, { face: 'anna' })
 *
 * Talking. mime() moves the lips without a sound, speak() goes with a voice. Each returns a promise that resolves when the line ends.
 *   face.mime('Nice to meet you', { lang: 'en' }); // without a sound; { rate: 1.2 } is faster
 *   face.mime('Nice to meet you', { lang: 'en', audio }); // along with a voice that has no timing; or { clock, length }
 *   await Mascaron.learn('ro.lang');              // other languages come as small files
 *   face.mime('Bună ziua!', { lang: 'ro' });
 *   face.mime('bɔ̃ʒuʁ', { lang: 'ipa' });          // any language, as phonetic text
 *   face.speak([['ʃ', 0.12], ['həˈloʊ', 0.4]]);   // timed phonetic text, seconds; 0-21 or 'PP' works too, and { sound, at }
 *   face.speak(Mascaron.azure(events), { audio }); // Azure viseme events: starts an <audio> element, and the lips follow it
 *   face.speak(shapes, { clock: () => seconds });  // any other sound: say how far it is, in seconds
 *   face.viseme(16);  face.viseme(null);          // hold one of the 22 mouth shapes, for live streams; let go
 *   Mascaron.ipa('Bună ziua', 'ro');              // what the text reader makes of a text
 *
 * The JSON is at the bottom of this file and available as Mascaron.faces[name]:
 *   positions [x,y,z, ...]  x right, y up, z toward the viewer; the face is 2000 units tall
 *   colors    [r,g,b, ...]  0-255
 *   normals   [x,y,z, ...]  unit vectors x 100
 *   sizes     relative dot size x 100
 *   rig.points / triangles  control mesh; rig.bind [triangle, v x 100, w x 100, ...] ties each dot to it
 *   rig.shapes              name -> [point, dx,dy,dz, ...], how far each control point moves at weight 1
 *   rig.groups              name -> [first dot, how many]
 *   rig.eyes                ball: centre x, y and radius; shadow: dots that belong to the lids; under: how many
 *                           dots at the end of the group replace that shadow when the eye turns
 *
 * Expression shapes, teeth and tongue are derived from ICT-FaceKit,
 * Copyright (c) 2020 USC Institute for Creative Technologies, MIT License:
 *   Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
 *   associated documentation files (the "Software"), to deal in the Software without restriction, including
 *   without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 *   copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
 *   following conditions: The above copyright notice and this permission notice shall be included in all
 *   copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
 *   KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
 *   PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR
 *   ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 *   OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 *
 * The English words also contain work from ipa-dict, Copyright (c) 2016 dohliam, MIT License (the same text as
 * for ICT-FaceKit), and the number words from CLDR, Copyright (c) 2004-2026 Unicode, Inc., Unicode License V3:
 * https://www.unicode.org/license.txt
 *
 * English word list derived from the CMU Pronouncing Dictionary:
 *   Copyright (C) 1993-2015 Carnegie Mellon University. All rights reserved.
 *
 *   Redistribution and use in source and binary forms, with or without
 *   modification, are permitted provided that the following conditions
 *   are met:
 *
 *   1. Redistributions of source code must retain the above copyright
 *      notice, this list of conditions and the following disclaimer.
 *      The contents of this file are deemed to be source code.
 *
 *   2. Redistributions in binary form must reproduce the above copyright
 *      notice, this list of conditions and the following disclaimer in
 *      the documentation and/or other materials provided with the
 *      distribution.
 *
 *   This work was supported in part by funding from the Defense Advanced
 *   Research Projects Agency, the Office of Naval Research and the National
 *   Science Foundation of the United States of America, and by member
 *   companies of the Carnegie Mellon Sphinx Speech Consortium. We acknowledge
 *   the contributions of many volunteers to the expansion and improvement of
 *   this dictionary.
 *
 *   THIS SOFTWARE IS PROVIDED BY CARNEGIE MELLON UNIVERSITY ``AS IS'' AND
 *   ANY EXPRESSED OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
 *   THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
 *   PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL CARNEGIE MELLON UNIVERSITY
 *   NOR ITS EMPLOYEES BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
 *   SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
 *   LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
 *   DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
 *   THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
 *   (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
 *   OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */
(function (root) {
  'use strict';
  if (root.Mascaron) {   // already loaded by another face on this page
    if (typeof module !== 'undefined' && module.exports) module.exports = root.Mascaron;
    return;
  }

  const DEFAULTS = {
    face: null,            // name of the face, when several are loaded; otherwise the first one
    mode: 'mono',          // 'mono' | 'photo' | 'depth'
    expression: 'neutral', // starting expression
    blink: true,           // blink naturally now and then
    glance: true,          // eyes make small natural movements
    idle: 1,               // small random movements of the head and face: 0 for none, up to 2 for more
    follow: null,          // what the eyes follow from the start, see follow()
    lang: 'auto',          // language of mime(): 'en', the code of a language from learn(), 'ipa', or 'auto' to guess
    text: 'Hello, nice to meet you. I am made of thousands of little dots, and every one of them can move.',
    dotSize: 1,            // multiplier
    // colours: '#3a7bd5', any other CSS colour, or [r,g,b] from 0 to 1
    background: null,      // null for transparent
    mono: [0.80, 0.93, 0.92], // 'mono' mode: colour of all dots
    near: [1.00, 0.80, 0.62], // 'depth' mode: colour of the closest dots
    far: [0.16, 0.36, 0.44],  // 'depth' mode: colour of the furthest dots
    mid: null,             // 'depth' mode: a colour halfway between them, null for none
    seed: null,            // a number from 1 to 2147483646 makes blinks and small movements repeat exactly
    sway: true,            // slow idle rotation until the user drags
    intro: true,           // how the dots arrive at the start: any animation of Mascaron.animations.enter or .exit, true for 'gather', false for none
    zoom: 1
  };
  const MODES = { photo: 0, mono: 1, depth: 2 };
  function rgb(v) {
    if (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)) return v.slice();
    const c = document.createElement('canvas').getContext('2d');
    const read = from => { c.fillStyle = from; c.fillStyle = String(v); return c.fillStyle; };   // the browser knows every way to write a colour
    const hex = read('#000000');
    if (hex[0] !== '#' || hex !== read('#ffffff')) throw new Error('"' + v + '" is not a colour. Use one like \'#3a7bd5\' or [0.2, 0.5, 0.8]');
    return [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  }
  // Settings as given, with their colours as [r, g, b]. null brings a colour back to its default.
  function readSettings(given) {
    const next = Object.assign({}, given);
    for (const n of ['mono', 'near', 'far', 'mid', 'background']) if (n in next) next[n] = next[n] === null || next[n] === undefined ? DEFAULTS[n] : rgb(next[n]);
    return next;
  }
  const MAX_YAW = 1.15, MAX_PITCH = 0.7;

  // ---- Expressions ---------------------------------------------------------------------------
  // Weights for rig.shapes. `head` is [turn, nod, tilt] in radians. A function gets the seconds since it began.
  // `look` is where the eyes go, [right, up] from -1 to 1. A name without L or R moves both sides.

  const mix = (a, b, k) => {
    const out = {};
    for (const n in a) if (n !== 'head' && n !== 'look') out[n] = a[n] * (1 - k);
    for (const n in b) if (n !== 'head' && n !== 'look') out[n] = (out[n] || 0) + b[n] * k;
    return out;
  };
  // 0 to 1 between two moments, smoothly; and a hump that rises, stays and falls
  const ramp = (t, a, b) => { const k = Math.max(0, Math.min(1, (t - a) / (b - a))); return k * k * (3 - 2 * k); };
  const hump = (t, a, b, c, d) => ramp(t, a, b) * (1 - ramp(t, c, d));

  const EXPRESSIONS = {
    neutral: {},
    smile: { smile: 0.8, squint: 0.35, browOuter: 0.12, head: [0, -0.02, 0.04] },
    laugh(t) {
      // bursts of "ha-ha-ha" with a breath in between
      const c = t % 3.4, on = Math.min(1, c / 0.25) * Math.min(1, Math.max(0, (2.5 - c) / 0.6));
      const ha = on * (0.5 + 0.5 * Math.sin(c * 2 * Math.PI * 4.3 - 1.2));
      return {
        smile: 0.85 + 0.12 * on, squint: 0.55 + 0.45 * on, upperUp: 0.12 * on, jawOpen: 0.14 + 0.2 * on + 0.24 * ha,
        blink: 0.1 + 0.2 * on, browInner: 0.15 * on, browOuter: 0.3 * on,
        head: [0.03 * Math.sin(t * 1.3), -0.09 * on - 0.035 * ha, 0.05 * Math.sin(t * 0.9)]
      };
    },
    smirk: { smileL: 0.68, dimpleL: 0.35, smileR: 0.1, lipsShut: 0.75, squintL: 0.45, squintR: 0.2, blink: 0.1, browOuterR: 0.4, head: [-0.07, -0.01, 0.07], look: [0.14, 0] },
    cheeky(t) {
      // a grin, and every few seconds a wink with the tongue out for one second
      const c = t % 5.2, out = hump(c, 0, 0.2, 1, 1.25);
      return {
        smile: 0.8, upperUp: 0.1, jawOpen: 0.08 + 0.42 * out, tongueShow: out * (1 + 0.05 * Math.sin(t * 6.3)), blinkL: 0.82 * out, squintL: 0.25, browDownL: 0.2 * out,
        browOuterR: 0.2 + 0.7 * out, browInnerR: 0.4 * out, eyeWideR: 0.45 * out, head: [0.05 * Math.sin(t * 1.1), -0.03 * out, 0.05 + 0.08 * out + 0.03 * Math.sin(t * 2.1)]
      };
    },
    shy(t) {
      // looks away, peeks up, looks away again
      const c = t % 5, peek = hump(c, 2.4, 2.8, 3.7, 4.1);
      return {
        smile: 0.42 + 0.12 * peek, dimple: 0.35, lipsShut: 0.85, squint: 0.25, browInner: 0.55, blink: 0.1 * (1 - peek),
        head: [0.2 - 0.06 * peek, 0.14 - 0.02 * peek, 0.1], look: [0.5 - 0.95 * peek, -0.6 + 0.95 * peek]
      };
    },
    kiss(t) {
      const c = t % 3, near = hump(c, 0.2, 0.7, 1.25, 1.45), pop = hump(c, 1.3, 1.4, 1.5, 1.9);
      return {
        pucker: 1.45 * near + 0.5 * pop, funnel: 0.1 * near, lipsShut: near, jawOpen: 0.1 * pop, blink: ramp(c, 0.3, 0.7) * (1 - ramp(c, 1.6, 1.9)),
        browInner: 0.35 * near, browOuter: 0.25 * near, smile: 0.4 * ramp(c, 1.6, 2) * (1 - ramp(c, 2.7, 3)), head: [0, -0.05 * near, 0.09 * near]
      };
    },
    surprised: { jawOpen: 0.55, funnel: 0.35, eyeWide: 1, browInner: 1, browOuter: 1, head: [0, -0.06, 0] },
    fear(t) {
      // brows up and together, lips pulled back, eyes darting, a tremble
      const shake = Math.sin(t * 47) * 0.5 + Math.sin(t * 61) * 0.5, c = t % 4.4;
      const dart = 0.75 * hump(c, 1.3, 1.38, 1.9, 1.98) - 0.75 * hump(c, 2.05, 2.13, 2.8, 2.88);
      return {
        browInner: 1.25, browDown: 0.75, browOuter: 0.1, eyeWide: 1.15, stretch: 1 + 0.06 * shake, lowerDown: 0.65, frown: 0.45, jawOpen: 0.13 + 0.02 * shake, tongueBack: 0.5,
        head: [0.03 + 0.006 * shake - 0.05 * dart, -0.09 + 0.004 * shake, 0.03], look: [dart, 0]
      };
    },
    sad: { frown: 1, shrug: 0.45, lipsShut: 0.7, browInner: 1, browDown: 0.35, blink: 0.24, head: [0.03, 0.12, 0.06], look: [0, -0.25] },
    pain(t) {
      const wave = 0.5 + 0.5 * Math.sin(t * 2.1), shake = Math.sin(t * 43);
      return {
        browDown: 1, browInner: 0.4, squint: 0.85 + 0.15 * wave, blink: 0.6 + 0.35 * wave, sneer: 0.45 + 0.25 * wave, stretch: 0.6 + 0.2 * wave, upperUp: 0.3 + 0.1 * wave, lowerDown: 0.2, jawOpen: 0.04,
        head: [0.06 + 0.03 * wave, 0.05 + 0.05 * wave + 0.003 * shake, 0.07 * wave]
      };
    },
    angry: { browDown: 1, sneer: 0.55, squint: 0.55, lipsShut: 0.4, frown: 0.55, lowerDown: 0.35, head: [0, 0.08, 0] },
    disgust: { sneer: 0.85, upperUp: 0.3, lipsShut: 0.45, browDown: 0.75, squint: 0.65, frown: 0.6, head: [-0.08, -0.05, 0.04] },
    contempt: { smileR: 0.45, dimpleR: 0.5, mouthRight: 0.22, sneerR: 0.3, lipsShut: 0.9, blink: 0.26, browDownR: 0.2, browOuterL: 0.25, head: [0.1, -0.11, -0.05], look: [-0.3, -0.25] },
    pout(t) {
      // a sulk: chin and lower lip pushed up and out, corners down, brows knitted, eyes looking up from a lowered head
      const c = t % 5.5, huff = hump(c, 3.2, 3.5, 3.9, 4.6);
      return {
        shrug: 1.25 + 0.15 * huff, pucker: 0.5, frown: 0.85, lipsShut: 0.95, puff: 0.35 + 0.45 * huff, squint: 0.3, eyeWide: 0.35, blink: 0.05,
        browInner: 1.15 + 0.15 * huff, browDown: 0.7, browOuter: 0.1, sneer: 0.12 * huff, head: [0.06, 0.17 + 0.03 * huff, -0.09], look: [-0.1, 0.5]
      };
    },
    thinking(t) {
      // eyes up to one side, then to the other, lips pressed to a corner
      const c = t % 6.4, b = ramp(c, 3, 3.25) - ramp(c, 6.05, 6.3);
      return {
        lipsShut: 0.9, mouthRight: 0.55 - 0.35 * b, pucker: 0.35 + 0.15 * b, browInner: 0.35, browOuterL: 0.45 - 0.3 * b, browDownR: 0.4 - 0.2 * b, squint: 0.2,
        head: [0.09 - 0.17 * b, -0.05, 0.08 - 0.05 * b], look: [0.6 - 1.15 * b, 0.62 + 0.05 * Math.sin(t * 1.7)]
      };
    },
    confused: { browDownR: 0.95, browInnerL: 0.75, browOuterL: 0.95, squintR: 0.6, eyeWideL: 0.25, mouthLeft: 0.35, frownR: 0.45, frownL: 0.2, upperUpL: 0.18, jawOpen: 0.05, head: [0.05, 0.02, -0.17] },
    sceptical: { browOuterR: 1.25, browInnerR: 0.55, browDownL: 0.75, squintL: 0.5, blinkL: 0.12, lipsShut: 0.95, dimple: 0.35, frown: 0.35, mouthLeft: 0.2, head: [-0.17, 0.05, 0.05], look: [0.4, 0.05] },
    bored(t) {
      // half-closed eyes, a wandering look, now and then a sigh
      const c = t % 7, sigh = hump(c, 3.6, 4.2, 4.6, 5.6);
      return {
        blink: 0.36 + 0.12 * sigh, frown: 0.35, lipsShut: 0.75 * (1 - sigh), puff: 0.7 * sigh, funnel: 0.25 * sigh, pucker: 0.4 * sigh, browOuter: 0.15 + 0.2 * sigh, browInner: 0.2 * sigh,
        head: [0.05 * Math.sin(t * 0.5), 0.05 + 0.03 * sigh, 0.15], look: [0.55 * (ramp(c, 0.4, 1.2) - ramp(c, 2.6, 3.4)) - 0.5 * hump(c, 5.6, 6, 6.7, 7), -0.12 + 0.45 * hump(c, 0.4, 1.2, 2.6, 3.4)]
      };
    },
    eyeroll(t) {
      // the eyes travel in an arc over the top
      const c = t % 3.6, k = ramp(c, 0.35, 1.5), on = hump(c, 0.15, 0.4, 1.5, 1.8), a = Math.PI * (1 - k);
      return {
        browOuter: 0.55 * on, browInner: 0.3 * on, blink: 0.16 + 0.25 * hump(c, 1.35, 1.6, 1.8, 2.1), lipsShut: 0.9, dimpleR: 0.5, frown: 0.25, mouthRight: 0.15,
        head: [0.12 * on * (k - 0.5) * 2, -0.07 * on, 0.06 * on], look: [0.7 * Math.cos(a) * on, 1.05 * Math.sin(a) * on]
      };
    },
    sleepy(t) {
      // the lids sink, the head follows, then a start
      const c = t % 5.2, sink = ramp(c, 0.3, 3.6) * (1 - ramp(c, 4, 4.18)), start = hump(c, 4, 4.15, 4.4, 5);
      return {
        blink: 0.38 + 0.6 * sink - 0.33 * start, browInner: 0.25 + 0.4 * start, browOuter: 0.15 + 0.5 * start, lipsShut: 0.5 * (1 - sink), jawOpen: 0.05 * sink, frown: 0.15,
        head: [0.04 * sink, 0.26 * sink - 0.04 * start, 0.09 * sink], look: [0, -0.3 * sink]
      };
    },
    yawn(t) {
      const c = t % 6.2, open = ramp(c, 0.4, 1.9) * (1 - ramp(c, 3.3, 4.1)), after = hump(c, 4, 4.3, 5, 5.6);
      return {
        jawOpen: 1.05 * open, funnel: 0.25 * open, blink: 0.2 + 0.72 * open + 0.15 * after, squint: 0.55 * open, browInner: 0.7 * open, browOuter: 0.45 * open, sneer: 0.25 * open, tongueBack: 0.8 * open,
        lipsShut: 0.9 * after, stretch: 0.25 * after, head: [0.02 * open, -0.17 * open + 0.03 * after, 0.05 * open]
      };
    }
  };
  const NAMES = Object.keys(EXPRESSIONS);
  const TOUR = [['smile', 2.6], ['talk', 6.5], ['laugh', 5.4], ['thinking', 6.2], ['surprised', 2.2], ['fear', 3.4], ['neutral', 1], ['confused', 2.4], ['sceptical', 2.4], ['eyeroll', 3], ['contempt', 2.2],
    ['angry', 2.2], ['disgust', 2], ['pain', 2.8], ['sad', 2.6], ['neutral', 1], ['shy', 4.8], ['smirk', 2.2], ['cheeky', 2.6], ['kiss', 2.9], ['pout', 1.8], ['bored', 5.6], ['yawn', 5.8], ['sleepy', 5], ['neutral', 1.5]];

/*SPEECH*/
  // ---- Dot animations --------------------------------------------------------------------------
  // name: [group, seconds]. Those that enter and exit are the same thing played backwards, so each works both ways.
  const MOVES = {
    gather: ['enter', 1.8], rain: ['enter', 2.6], bubbles: ['enter', 2.8], zip: ['enter', 2], whirl: ['enter', 2.6], galaxy: ['enter', 3.6], print: ['enter', 3.8], warp: ['enter', 2.2], cloth: ['enter', 3.4],
    burst: ['exit', 1.8], dust: ['exit', 3], sand: ['exit', 3], blackhole: ['exit', 2.8], smoke: ['exit', 3], shatter: ['exit', 2.4], beam: ['exit', 2.4], dissolve: ['exit', 1.4],
    ripple: ['fun', 3], jelly: ['fun', 2.6], twist: ['fun', 3.4], ball: ['fun', 5.5], heart: ['fun', 5], orbit: ['fun', 6], helix: ['fun', 6], glitch: ['fun', 2], disco: ['fun', 6], snowglobe: ['fun', 5.5]
  };
  const MOVE_NAMES = Object.keys(MOVES), group = g => MOVE_NAMES.filter(n => MOVES[n][0] === g);
  const is = name => 'uMove == ' + (MOVE_NAMES.indexOf(name) + 1);
  // Where every dot is on the face pulled out to a flat square, -1 to 1 each way: every row is stretched to the full width.
  function flatten(pos) {
    const n = pos.length / 3, rows = 48, lo = new Array(rows).fill(0), hi = new Array(rows).fill(0), flat = new Float32Array(n * 2);
    let low = Infinity, high = -Infinity;
    for (let i = 0; i < n; i++) { low = Math.min(low, pos[i * 3 + 1]); high = Math.max(high, pos[i * 3 + 1]); }
    const at = i => (pos[i * 3 + 1] - low) / (high - low);
    for (let i = 0; i < n; i++) { const r = Math.min(rows - 1, Math.floor(at(i) * rows)); lo[r] = Math.min(lo[r], pos[i * 3]); hi[r] = Math.max(hi[r], pos[i * 3]); }
    const side = (list, y) => { const f = Math.max(0, Math.min(rows - 1.001, y * rows - 0.5)), r = Math.floor(f); return list[r] + (list[r + 1] - list[r]) * (f - r); };
    for (let i = 0; i < n; i++) {
      const y = at(i), a = side(lo, y), b = side(hi, y);
      flat[i * 2] = Math.max(-1, Math.min(1, (pos[i * 3] - a) / Math.max(0.05, b - a) * 2 - 1));
      flat[i * 2 + 1] = y * 2 - 1;
    }
    return flat;
  }
  const MOVE_CODE = `
    uniform int uMove;                  // which animation, 0 for none
    uniform float uK, uClock;           // uK: 0 on the face, 1 gone (or from start to end, for those that stay); uClock: seconds since it began
    uniform vec2 uBox;                  // half the width and height of the view, at the face
    attribute vec3 aSeed; attribute vec2 aFlat;
    float fade, glow, grow, loose, dye, even; vec3 tint;   // loose: off the face, so seen from all sides; even: without the light and dark of the photo
    float go(float order, float part) { return clamp((uK - order * (1. - part)) / part, 0., 1.); }   // every dot has its moment: order 0 leaves first and returns last
    float held(float order) { return smoothstep(.1 * order, .2 + .1 * order, uK) * (1. - smoothstep(.7 + .1 * order, .9 + .1 * order, uK)); }
    float rnd(vec2 v) { return fract(sin(dot(v, vec2(12.9898, 78.233))) * 43758.5453); }
    vec2 spin(vec2 v, float a) { float c = cos(a), s = sin(a); return vec2(c * v.x - s * v.y, s * v.x + c * v.y); }
    // Those that turn with the head
    void moveHead(inout vec3 p, inout vec3 n) {
      float k, h = clamp((p.y + 1.) * .5, 0., 1.), end = 1. - smoothstep(.9, 1., uK);
      vec3 r = aSeed;
      if (${is('gather')}) {
        float a = r.x * 6.2832;
        k = go(1. - r.x, .625); k *= k * k;
        p = mix(p, p * 1.5 + vec3(cos(a * 7.), sin(a * 11.), cos(a * 5.)) * 1.3, k);
        loose = k; fade = mix(1., .35, k) * end;
      } else if (${is('whirl')}) {
        k = smoothstep(0., 1., go(.5 * (1. - h) + .3 * r.y, .4));
        float d = .1 + .95 * pow(h, 1.5) + .16 * r.z * r.z, a = r.x * 6.2832 + uClock * (9. - 4. * h);
        vec3 g = vec3(cos(a) * d + .14 * sin(uClock * 2.3 + h * 4.), h * 2.3 - 1.12, sin(a) * d);
        p = mix(p, g, k); p.xz = spin(p.xz, -2.5 * k * (1. - k)); loose = min(1., k * 3.); fade = 1. - smoothstep(.86, 1., uK);
      } else if (${is('galaxy')}) {
        k = smoothstep(0., 1., go(.55 * r.x + .15 * h, .3));
        float z = rnd(r.xz) - .5, d = .04 + 1.4 * pow(rnd(r.yx), .75), a = floor(r.y * 3.) * 2.0944 + d * 3.4 + z * abs(z) * 6.5 - uClock * (.5 + .5 / (d + .3));
        vec3 g = vec3(cos(a) * d, (fract(r.z * 7.) - .5) * .3 * exp(-d * 1.6), sin(a) * d);
        g.yz = spin(g.yz, .95); g.xy = spin(g.xy, .25);
        p = mix(p, g, k); p.xy = spin(p.xy, sin(k * 3.1416) * .8);
        loose = k; fade = 1. - smoothstep(.93, 1., uK); glow = k * .7 * exp(-d * 2.);
      } else if (${is('cloth')}) {
        k = smoothstep(0., 1., go(.45 * (1. - abs(aFlat.x)) + .2 * h, .35));
        vec2 s = aFlat * vec2(min(uBox.x * .8, uBox.y * 1.05), uBox.y * .8);
        float a = s.x * 3.2 - uClock * 3.2 + s.y * 1.1;
        p = mix(p, vec3(s.x, s.y + .04 * sin(a * .7), .2 + .17 * sin(a)), k);
        n = normalize(mix(n, vec3(-.55 * cos(a), 0., 1.), k)); glow = -.35 * k * cos(a); fade = 1. - smoothstep(.9, 1., uK); loose = k;
      } else if (${is('ripple')}) {
        float d = length(p.xy - vec2(0., -.05)), a = d * 17. - uK * 44., w = smoothstep(0., .3, uK * 3.4 - d) * (1. - smoothstep(.55, 1., uK)) * (.25 + .75 * smoothstep(0., .4, d));
        p += n * .035 * w * sin(a); glow = .42 * w * sin(a);
      } else if (${is('jelly')}) {
        float a = sin(uK * 34.) * exp(-2.2 * uK) * (1. - uK) * .22;
        p.y *= 1. + a; p.xz *= 1. - .7 * a; p.x += .2 * exp(-2. * uK) * (1. - uK) * sin(uK * 27.) * p.y * p.y;
      } else if (${is('twist')}) {
        float b = uK - .48, w = b < 0. ? smoothstep(0., .42, uK) : exp(-9. * b) * cos(30. * b) * (1. - smoothstep(.4, .52, b)), a = w * p.y * 4.6;
        p.z -= .25; p.xz = spin(p.xz, a) * (1. - .25 * abs(w) * (1. - abs(p.y))); p.z += .25; n.xz = spin(n.xz, a); loose = .75 * min(1., abs(w) * 2.);
      } else if (${is('ball')}) {
        k = held(.5 * (1. - h) + .5 * r.x);
        float a = r.x * 6.2832, y = r.y * 2. - 1., c = sqrt(max(0., 1. - y * y)), stripe = step(.5, fract(r.x * 3.));
        a += uClock * 2.6; vec3 g = vec3(sin(a) * c, y, cos(a) * c); g.xy = spin(g.xy, .3);
        float hop = abs(sin(uClock * 3.4)), flat_ = 1. - .16 * exp(-hop * 9.);
        p = mix(p, g * .72 * vec3(1. / sqrt(flat_), flat_, 1. / sqrt(flat_)) + vec3(0., (hop - .5) * .75, 0.), k);
        n = normalize(mix(n, g, k)); even = k; glow = k * (abs(y) > .93 ? .3 : stripe * .75 - .5);
      } else if (${is('heart')}) {
        k = held(.3 * h + .7 * r.x);
        float s = pow(fract(r.y + .04 * rnd(r.xy)), .56), a = (r.x + .04 * rnd(r.yz)) * 6.2832, c = cos(a), q = sin(a), beat = fract(uClock * 1.15), b = exp(-beat * 9.) * sin(beat * 24.) + .7 * exp(-max(0., beat - .22) * 12.) * step(.22, beat) * sin((beat - .22) * 24.);
        vec3 g = vec3(16. * q * q * q, 13. * c - 5. * cos(2. * a) - 2. * cos(3. * a) - cos(4. * a) + 2.5, 0.) * s / 17.;
        g.z = .42 * sqrt(max(0., 1. - s * s)); g *= 1. + .13 * b; g.xz = spin(g.xz, .35 * sin(uClock * 1.3));
        p = mix(p, g, k); n = normalize(mix(n, normalize(vec3(g.xy * .5, .8)), k));
        tint = vec3(1., .2, .32); dye = .92 * k; even = k; glow = .25 * k * b;
      } else if (${is('orbit')}) {
        k = r.z < .42 ? held(r.x) : 0.;
        float d = min(1., uBox.x / 1.62) * (1.12 + .36 * floor(r.y * 5.) / 5. + .05 * r.x), a = r.x * 6.2832 + uClock * 2.1 / d;
        vec3 g = vec3(cos(a) * d, (fract(r.y * 9.) - .5) * .02, sin(a) * d + .1);
        g.yz = spin(g.yz, .3); g.xy = spin(g.xy, -.22 + .05 * sin(uClock));
        p = mix(p, g, k); loose = k; glow = .35 * k;
      } else if (${is('helix')}) {
        k = held(.6 * h + .4 * r.x);
        float side = r.z < .4 ? 0. : 3.1416, y = r.x * 2. - 1., d = .46;
        if (r.z > .8) { y = (floor(r.x * 13.) + .5) / 6.5 - 1.; d *= r.y * 2. - 1.; side = 0.; }
        float a = y * 4.4 + side + uClock * 2.4;
        vec3 j = (vec3(rnd(r.xy), rnd(r.yz), rnd(r.zx)) - .5) * (r.z > .8 ? .03 : .15);
        p = mix(p, vec3(cos(a) * d, y * 1.12, sin(a) * d) + j, k); loose = k; glow = k * .45 * sin(a);
      } else if (${is('disco')}) {
        k = smoothstep(0., .1, uK) * (1. - smoothstep(.88, 1., uK));
        float beat = uClock * 6.2832, side = sin(beat * .5);
        p.y += k * (.075 * abs(side) - .03); p.xy = spin(p.xy, k * .1 * sin(beat * .5)); p += n * k * .035 * max(0., sin(p.y * 9. - beat * 1.5));
        tint = .55 + .45 * cos(6.2832 * (p.y * .45 + p.x * .3 - uClock * .45 + vec3(0., .33, .67))); dye = .9 * k; glow = k * .9 * pow(max(0., sin(uClock * 5. + r.x * 60.)), 14.);
      }
    }
    // Those that belong to the screen, such as falling down
    void moveView(inout vec3 p) {
      float k, h = clamp((aPos.y + 1.) * .5, 0., 1.), w = aPos.x * .55 + .5;
      vec3 r = aSeed;
      if (${is('rain')}) {
        k = 1. - go(1. - .7 * h - .3 * r.x, .42);
        float f = min(1., k / .68), b = clamp((k - .68) / .32, 0., 1.);
        p.y += (uBox.y + .15 - p.y) * (1. - f * f) + .1 * sin(b * 3.1416) * (1. - b) * (.5 + r.y); p.x += (r.y - .5) * .12 * (1. - f);
        loose = 1. - f; grow = 1. - .25 * (1. - f);
      } else if (${is('bubbles')}) {
        k = go(.65 * h + .35 * r.x, .5);
        p.y -= (uBox.y + .15 + p.y) * k * k; p.x += .16 * smoothstep(0., .4, k) * sin(uClock * 3.4 + r.y * 6.2832); p.z += .3 * k * (r.z - .5);
        loose = min(1., k * 3.); grow = 1. + 1.1 * smoothstep(0., .5, k) * r.z * r.z;
      } else if (${is('zip')}) {
        k = go(.9 * h + .1 * r.x, .4);
        p.x += (mod(floor((aPos.y + 1.) * 17.), 2.) * 2. - 1.) * (uBox.x + 1.1) * k * k * k; loose = k; glow = .8 * k * (1. - k);
      } else if (${is('print')}) {
        float at = 1. - h, line = .04; k = clamp((uK * 1.05 - at) / line, 0., 1.);
        vec2 head = vec2(sin(uClock * 21.) * .85, p.y + .1);
        p.xy = mix(p.xy, head, k * k * step(k, .999)); p.z += .35 * k; loose = k;
        fade = k < 1. ? 1. - .6 * k : 0.; glow = 1.1 * exp(-max(0., at - uK * 1.05) * 18.) * smoothstep(0., .05, uK);
      } else if (${is('warp')}) {
        k = go(.8 * r.x + .2 * r.y, .5); k *= k;
        p.xy = p.xy * (1. + 1.1 * k) + normalize(p.xy + .001) * .55 * k; p.z += 3.3 * k;
        loose = k; fade = 1. - smoothstep(.8, 1., k); glow = .5 * k;
      } else if (${is('burst')}) {
        k = go(.1 * length(p), .9);
        float f = 1. - (1. - k) * (1. - k) * (1. - k), pull = sin(clamp(uK / .14, 0., 1.) * 3.1416) * .09;
        vec3 d = normalize(p + (r - .5) * .9 + vec3(0., 0., .1));
        k = smoothstep(.08, 1., uK); f = 1. - pow(1. - k, 3.);
        p = p * (1. - pull) + d * f * (.9 + 2.4 * r.x * r.x); p.y -= .7 * k * k; p.z = min(p.z, 3.2);
        loose = min(1., f * 3.); fade = 1. - smoothstep(.4 + .3 * r.y, 1., k); glow = 1.3 * exp(-abs(uK - .12) * 26.); grow = 1. - .4 * k;
      } else if (${is('dust')}) {
        k = go(.72 * (1. - w) + .28 * r.x, .42);
        float a = aPos.y * 6. + r.y * 2. + uClock * 1.4;
        p.x += 2.3 * k * k * (.6 + .8 * r.z); p.y += k * (.28 * sin(a + k * 4.) + .5 * k * (r.x - .25)); p.z += .4 * k * cos(a * 1.3);
        loose = min(1., k * 5.); grow = 1. - .55 * k; fade = 1. - smoothstep(.45, 1., k);
      } else if (${is('sand')}) {
        k = clamp((uK / .9 - (.55 * h + .3 * r.x) * .62) / .38, 0., 1.);
        float x = p.x * (.75 + .5 * r.y) + (r.z - .5) * .5, ground = -uBox.y * .94 + .42 * r.y * max(0., 1. - x * x * .75);
        float y = p.y - 4.2 * k * k, land = 1. - smoothstep(ground, ground + .35, y);
        p.x = mix(p.x, x, smoothstep(0., .8, k)); p.y = max(y, ground); p.z = mix(p.z, p.z * .5, k);
        loose = min(1., k * 6.); grow = 1. - .2 * k; fade = 1. - smoothstep(.88 + .06 * r.x, .94 + .06 * r.x, uK); glow = -.12 * land;
      } else if (${is('blackhole')}) {
        float d = length(p.xy); k = go(min(1., d * .8) * .88 + .12 * r.x, .4);
        float f = k * k; p.xy = spin(p.xy * (1. - f), 5.5 * f + 1.2 * smoothstep(0., .6, uK) * (1. - min(1., d))); p.z *= 1. - f;
        loose = min(1., k * 3.); grow = 1. - .65 * f; glow = 1.1 * f; fade = 1. - smoothstep(.93, 1., f);
      } else if (${is('smoke')}) {
        k = go(.6 * (1. - h) + .4 * r.x, .5);
        float a = aPos.y * 3.5 + aPos.x * 2. - uClock * 1.1;
        p.y += 1.7 * pow(k, 1.6); p.x = p.x * (1. - .45 * k) + .62 * k * sin(p.y * 2.7 - uClock * 1.7 + r.y * 1.1) + .16 * k * (r.z - .5); p.z += .35 * k * cos(a * 1.4 + r.z * 2.);
        loose = min(1., k * 4.); grow = 1. + .7 * k; fade = pow(1. - k, 1.3); glow = -.25 * k;
      } else if (${is('shatter')}) {
        vec2 size = vec2(2.7, 2.3), c = floor(aPos.xy * size + .33 * sin(aPos.yx * vec2(5.1, 4.3) + 1.)), mid = (c + .5) / size;
        vec3 z = vec3(rnd(c), rnd(c + 7.3), rnd(c + 19.1)); float hit = length(mid - vec2(-.2, .25));
        k = clamp((uK - .1 - .1 * hit) / .75, 0., 1.);
        vec3 m = vec3(mid, .35), q = p - m; q.xy = spin(q.xy, (z.x - .5) * 5. * k); q.yz = spin(q.yz, (z.y - .3) * 7. * k); q.xz = spin(q.xz, (z.z - .5) * 5. * k);
        p = m + q + vec3((mid - vec2(-.2, .25)) * (.05 * smoothstep(0., .06, uK - .05 * hit) + .9 * k), .5 * k * z.x);
        p.y -= (2.2 + z.y) * k * k * 1.5; loose = min(1., k * 5.); fade = 1. - smoothstep(.93, 1., uK); glow = .9 * exp(-abs(uK - .06 - .05 * hit) * 40.);
      } else if (${is('beam')}) {
        float col = floor(p.x * 24.); k = go(.55 * rnd(vec2(col, 3.)) + .1 * r.x, .35);
        p.x = mix(p.x, (col + .5) / 24., smoothstep(0., .3, k)); p.y += (uBox.y + 1.) * k * k * k; loose = min(1., k * 4.);
        glow = 1.5 * smoothstep(0., .3, k) * (.7 + .3 * sin(uClock * 17. + r.y * 40.)); grow = 1. - .3 * k; fade = 1. - smoothstep(.75, 1., k);
      } else if (${is('dissolve')}) {
        k = go(r.x, .3); grow = 1. - .8 * k; fade = 1. - k; p.z += .12 * k;
      } else if (${is('glitch')}) {
        float beat = floor(uK * 18.), on = step(.03, uK) * step(uK, .92) * step(.26, fract(uK * 3.1 + .3)),   // three slow bursts, no flicker
          row = floor(p.y * (5. + 6. * rnd(vec2(beat, 5.))) + beat * .37), move = (rnd(vec2(row, beat)) - .5) * step(.5, rnd(vec2(row, beat + 9.)));
        p.x += on * (move * .85 + (r.x < .33 ? -.045 : r.x < .66 ? .045 : 0.));
        tint = r.x < .33 ? vec3(1., .35, .45) : r.x < .66 ? vec3(.1, .9, 1.) : vec3(1.); dye = on * (r.x < .66 ? .8 : 0.);
      } else if (${is('snowglobe')}) {
        float shake = smoothstep(0., .03, uK) * (1. - smoothstep(.16, .22, uK));
        k = smoothstep(.06, .24, uK) * (1. - smoothstep(.45 + .3 * (.7 * h + .3 * r.x), .72 + .28 * (.7 * h + .3 * r.x), uK));
        vec3 z = vec3(rnd(r.xy), rnd(r.yz), rnd(r.zx));
        float a = z.x * 6.2832 + uClock * (1.5 + z.y), d = 1.12 * pow(z.y, .4), y = fract(z.z - uClock * .16) * 2. - 1.;
        vec3 g = vec3(cos(a) * d * sqrt(1. - .85 * y * y), y * 1.12, sin(a) * d * .7 * sqrt(1. - .85 * y * y));
        p = mix(p, g, k); p.xy = spin(p.xy, shake * .16 * sin(uClock * 24.)); p.x += shake * .1 * sin(uClock * 24. + .7);
        loose = min(1., k * 3.); glow = .3 * k; grow = 1. - .15 * k; fade = 1. - .85 * k * smoothstep(.85, 1., abs(y));
      }
    }`;

  // ---- Shaders -------------------------------------------------------------------------------
  const VERT = `
    attribute vec3 aPos, aCol, aNor;
    attribute float aSize;
    attribute vec2 aLive;               // x: visible 0-1, y: change in light as the skin bends
    uniform mat3 uRot;
    uniform float uZoom, uAspect, uPx, uDot, uMode, uLift;
    uniform vec3 uMono, uNear, uFar, uMid;
    varying vec3 vCol; varying float vA;
    ${MOVE_CODE}
    void main() {
      vec3 p = aPos, n = aNor;
      fade = 1.; glow = 0.; grow = 1.; loose = 0.; dye = 0.; even = 0.; tint = vec3(1.);
      if (uMove > 0) moveHead(p, n);
      p = uRot * p; n = uRot * n;
      if (uMove > 0) moveView(p);
      float cam = 5.2, w = cam - p.z, fit = min(1., uAspect / .98);
      vec2 s = p.xy * cam / w * uZoom * .76 * fit;
      gl_Position = vec4(s.x / uAspect, s.y, clamp(-p.z * .3, -.99, .99), 1.);
      float own = dot(aCol, vec3(.3, .59, .11)), lum = mix(min(1., own * uLift), .72, even);   // uLift: dark skin stays readable in one colour
      float facing = mix(dot(n, normalize(vec3(-p.xy, w))), 1., loose);
      float depth = smoothstep(-.75, .8, aPos.z);
      vec3 photo = pow(aCol, vec3(.96)) * 1.12 + .035;
      vCol = uMode < .5 ? photo : uMode < 1.5 ? uMono * (.16 + 1.05 * lum) : (depth < .5 ? mix(uFar, uMid, depth * 2.) : mix(uMid, uNear, depth * 2. - 1.)) * (.5 + .75 * lum);
      vCol = mix(vCol, tint * (.3 + .85 * lum), dye);
      vCol = min(vCol * (.72 + .28 * smoothstep(0., .8, facing)) * aLive.y * (1. + glow), 1.);
      vA = clamp(fade, 0., 1.) * smoothstep(-.12, .12, facing) * smoothstep(0., .6, aLive.x);
      gl_PointSize = aLive.x < .05 ? 0. : max(1., uPx * uDot * .92 * fit * uZoom * cam / w * grow * aSize * (.0056 + .0040 * lum) * (.5 + .5 * aLive.x));
      if (aLive.x < .05) gl_Position = vec4(2., 2., 2., 1.);
    }`;
  const FRAG = `
    precision mediump float;
    varying vec3 vCol; varying float vA;
    void main() {
      float d = length(gl_PointCoord - .5) * 2.;
      float a = (1. - smoothstep(.78, 1., d)) * vA;
      if (a < .12) discard;
      gl_FragColor = vec4(vCol * a, a);
    }`;

  function program(gl) {
    const p = gl.createProgram();
    [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]].forEach(([type, src]) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    });
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return p;
  }

  const clamp = (v, m) => Math.max(-m, Math.min(m, v));
  const MAX_LOOK = [0.46, 0.4];   // how far the eyes turn at 1, in radians

  // Column-major rotation: tilt, then turn, then nod.
  function rotation(yaw, pitch, roll) {
    const cy = Math.cos(yaw), sy = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch), cr = Math.cos(roll), sr = Math.sin(roll);
    const row = [
      [cy * cr, -cy * sr, sy],
      [sp * sy * cr + cp * sr, -sp * sy * sr + cp * cr, -sp * cy],
      [-cp * sy * cr + sp * sr, cp * sy * sr + sp * cr, cp * cy]
    ];
    return new Float32Array([row[0][0], row[1][0], row[2][0], row[0][1], row[1][1], row[2][1], row[0][2], row[1][2], row[2][2]]);
  }

  // ---- Rig: control points move, dots follow -------------------------------------------------
  function createRig(data) {
    const { points, triangles, bind, shapes, groups, contours, eyes, tongue } = data.rig;
    const count = data.count, nP = points.length / 3, nT = triangles.length / 3;
    const rest = Float32Array.from(points, v => v / 1000), cur = rest.slice();
    const pos = Float32Array.from(data.positions, v => v / 1000), restPos = pos.slice();
    const live = new Float32Array(count * 2).fill(1);
    const light = [-0.42, 0.5, 0.76];

    function lit(out) { // light on each control point, from the area-weighted normal
      const n = new Float32Array(nP * 3);
      for (let t = 0; t < nT; t++) {
        const a = triangles[t * 3] * 3, b = triangles[t * 3 + 1] * 3, c = triangles[t * 3 + 2] * 3;
        const ux = cur[b] - cur[a], uy = cur[b + 1] - cur[a + 1], uz = cur[b + 2] - cur[a + 2];
        const vx = cur[c] - cur[a], vy = cur[c + 1] - cur[a + 1], vz = cur[c + 2] - cur[a + 2];
        let x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
        if (z < 0) { x = -x; y = -y; z = -z; }
        for (const i of [a, b, c]) { n[i] += x; n[i + 1] += y; n[i + 2] += z; }
      }
      for (let i = 0; i < nP; i++) {
        const l = Math.hypot(n[i * 3], n[i * 3 + 1], n[i * 3 + 2]) || 1;
        out[i] = (n[i * 3] * light[0] + n[i * 3 + 1] * light[1] + n[i * 3 + 2] * light[2]) / l;
      }
      return out;
    }
    const light0 = lit(new Float32Array(nP)), light1 = new Float32Array(nP);
    let covered = false;

    // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
    const openings = [['eyeR', 'eyeR'], ['eyeL', 'eyeL'], ['mouth', 'mouth']].map(([g, c]) => ({ from: groups[g][0], n: groups[g][1], ring: contours[c], px: [], py: [] }));
    const sx = (R, a, i) => R[0] * a[i] + R[3] * a[i + 1] + R[6] * a[i + 2];
    const sy = (R, a, i) => R[1] * a[i] + R[4] * a[i + 1] + R[7] * a[i + 2];
    const sz = (R, a, i) => R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2];

    // Every eyeball dot sits on a ball; turning the eye turns the ball behind the lids.
    const part = new Int8Array(count);   // 1: lid shadow, 2: the clean eyeball under it
    if (eyes) for (const s of 'RL') {
      const [first, n] = groups['eye' + s];
      eyes[s].shadow.forEach(i => { part[first + i] = 1; });
      part.fill(2, first + n - eyes[s].under, first + n);
    }
    const turnEye = (group, { ball }, look) => {
      const [first, n] = groups[group], cx = ball[0] / 1000, cy = ball[1] / 1000, r = ball[2] / 1000;
      const a = look[0] * MAX_LOOK[0], b = look[1] * MAX_LOOK[1], ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(b), sb = Math.sin(b);
      for (let i = first * 3, e = (first + n) * 3; i < e; i += 3) {
        const x = (restPos[i] - cx) / r, y = (restPos[i + 1] - cy) / r, z = Math.sqrt(Math.max(0, 1 - x * x - y * y));
        const y1 = y * cb + z * sb, z1 = z * cb - y * sb;
        pos[i] = restPos[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = restPos[i + 1] + r * (y1 - y); pos[i + 2] = restPos[i + 2] + r * (z1 * ca - x * sa - z);
      }
    };

    function update(weights, R, k, look) {
      cur.set(rest);
      for (const name in weights) {
        const w = weights[name], s = shapes[name];
        if (!s || Math.abs(w) < 0.002) continue;
        for (let i = 0; i < s.length; i += 4) {
          const p = s[i] * 3;
          cur[p] += s[i + 1] * w / 1000; cur[p + 1] += s[i + 2] * w / 1000; cur[p + 2] += s[i + 3] * w / 1000;
        }
      }
      lit(light1);
      for (let i = 0; i < count; i++) {
        const t = bind[i * 3] * 3, v = bind[i * 3 + 1] / 100, w = bind[i * 3 + 2] / 100, u = 1 - v - w;
        const a = triangles[t], b = triangles[t + 1], c = triangles[t + 2];
        for (let j = 0; j < 3; j++) {
          pos[i * 3 + j] = restPos[i * 3 + j] + u * (cur[a * 3 + j] - rest[a * 3 + j]) + v * (cur[b * 3 + j] - rest[b * 3 + j]) + w * (cur[c * 3 + j] - rest[c * 3 + j]);
        }
        const d = u * (light1[a] - light0[a]) + v * (light1[b] - light0[b]) + w * (light1[c] - light0[c]);
        live[i * 2 + 1] = Math.max(0.5, Math.min(1.35, 1 + 1.1 * d));
      }
      if (eyes) { turnEye('eyeR', eyes.R, [look[0] + look[2], look[1]]); turnEye('eyeL', eyes.L, [look[0] - look[2], look[1]]); }   // look[2]: how much they meet
      for (const [g, name] of [['lidR', 'blinkR'], ['lidL', 'blinkL']]) {
        const on = Math.max(0, Math.min(1, ((weights[name] || 0) + 0.7 * (weights.lidsDown || 0) - 0.15) / 0.5));
        for (let i = groups[g][0], e = i + groups[g][1]; i < e; i++) live[i * 2] = on;
      }
      const turned = eyes ? Math.max(0, Math.min(1, (Math.hypot(look[0], look[1]) - 0.1) / 0.15)) : 0;
      // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
      const out = tongue && weights.tongueShow > 0.01 ? weights.tongueShow : 0, front = cur[contours.mouth.reduce((a, b) => cur[b * 3 + 1] < cur[a * 3 + 1] ? b : a) * 3 + 2];
      for (const o of openings) {
        const m = o.ring.length;
        for (let i = 0; i < m; i++) {
          const p = o.ring[i] * 3, f = 5.2 / (5.2 - sz(R, cur, p));
          o.px[i] = sx(R, cur, p) * f; o.py[i] = sy(R, cur, p) * f;
        }
        for (let i = o.from, e = i + o.n; i < e; i++) {
          const f = 5.2 / (5.2 - sz(R, pos, i * 3)), x = sx(R, pos, i * 3) * f, y = sy(R, pos, i * 3) * f;
          let inside = 0;
          for (let a = 0, b = m - 1; a < m; b = a++) {
            if ((o.py[a] > y) !== (o.py[b] > y) && x < (o.px[b] - o.px[a]) * (y - o.py[a]) / (o.py[b] - o.py[a]) + o.px[a]) inside = 1 - inside;
          }
          if (tongue && bind[i * 3] >= tongue[0]) inside = inside || pos[i * 3 + 2] > front ? Math.min(1, out) : 0;
          live[i * 2] += (inside * (part[i] === 1 ? 1 - turned : part[i] === 2 ? turned : 1) - live[i * 2]) * k;
        }
      }
      const [first, n] = groups.skin;
      if (out) {
        const list = [];
        for (let t = tongue[0]; t < tongue[0] + tongue[1]; t++) {
          const [a, b, c] = [0, 1, 2].map(j => { const p = triangles[t * 3 + j] * 3, z = sz(R, cur, p), f = 5.2 / (5.2 - z); return [sx(R, cur, p) * f, sy(R, cur, p) * f, z, cur[p + 2]]; });
          const size = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
          if (Math.abs(size) > 1e-9) list.push([a, b, c, size]);
        }
        for (let i = first; i < first + n; i++) {
          const z = sz(R, pos, i * 3), f = 5.2 / (5.2 - z), x = sx(R, pos, i * 3) * f, y = sy(R, pos, i * 3) * f;
          let shown = 1;
          for (const [a, b, c, size] of list) {   // a little beyond its edge, which gives it an outline
            const v = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / size, w = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / size;
            if (v >= -0.25 && w >= -0.25 && v + w <= 1.25 && z < a[2] + v * (b[2] - a[2]) + w * (c[2] - a[2]) && a[3] + v * (b[3] - a[3]) + w * (c[3] - a[3]) > front) { shown = 0; break; }
          }
          live[i * 2] += (shown - live[i * 2]) * k;
        }
        covered = true;
      } else if (covered) {
        for (let i = first; i < first + n; i++) live[i * 2] = 1;
        covered = false;
      }
    }
    // "smile" means smileL and smileR
    const names = Object.keys(shapes), pairs = {};
    names.forEach(n => { if (n.endsWith('L') && shapes[n.slice(0, -1) + 'R']) pairs[n.slice(0, -1)] = [n, n.slice(0, -1) + 'R']; });
    const expand = mixture => {
      const out = {};
      const add = (n, v) => { out[n] = (out[n] || 0) + v; };
      for (const n in mixture) if (shapes[n]) add(n, mixture[n]); else if (pairs[n]) pairs[n].forEach(m => add(m, mixture[n]));
      return out;
    };
    const between = eyes ? [(eyes.R.ball[0] + eyes.L.ball[0]) / 2000, (eyes.R.ball[1] + eyes.L.ball[1]) / 2000, 0.35] : null, apart = eyes ? (eyes.L.ball[0] - eyes.R.ball[0]) / 2000 : 0;
    return { pos, live, update, names, expand, between, apart };
  }

  // ---- Small signs of life ---------------------------------------------------------------------
  // Nobody holds still. The head drifts, breathing moves it a little, and now and then something small happens.
  // [how often, shapes, seconds it lasts (from, to), only with a resting mouth]. A function gets a random side.
  const HABITS = [
    [3, { browInner: 0.24, browOuter: 0.3 }, [0.15, 0.6]],
    [2.2, s => ({ ['browOuter' + s]: 0.42, ['browInner' + s]: 0.14 }), [0.2, 0.7]],
    [2, { browDown: 0.24, squint: 0.16 }, [0.4, 1.3]],
    [1.6, { squint: 0.3 }, [0.3, 1]],
    [1, { sneer: 0.14 }, [0.1, 0.3]],
    [3, { lipsShut: 0.85, dimple: 0.16 }, [0.4, 1.4], true],
    [2.6, s => ({ ['smile' + s]: 0.22, ['dimple' + s]: 0.2 }), [0.25, 0.9], true],
    [2, { smile: 0.24, squint: 0.12 }, [0.8, 2.2], true],
    [1.6, s => ({ [s === 'L' ? 'mouthLeft' : 'mouthRight']: 0.3, lipsShut: 0.5 }), [0.3, 0.9], true],
    [2, { jawOpen: 0.06, lowerDown: 0.08 }, [0.4, 1.2], true],
    [1.6, { lipsShut: 0.95, shrug: 0.3, stretch: 0.1 }, [0.2, 0.35], true],   // a swallow
    [1, { pucker: 0.3, lipsShut: 0.6 }, [0.3, 0.8], true]
  ];
  function createIdle(random) {
    const rnd = (a, b) => a + random() * (b - a), phase = Array.from({ length: 12 }, () => rnd(0, 6.28));
    const drift = (t, i) => 0.55 * Math.sin(t * 0.43 + phase[i]) + 0.3 * Math.sin(t * 0.97 + phase[i + 4]) + 0.15 * Math.sin(t * 2.2 + phase[i + 8]);
    let t = 0, next = rnd(0.8, 1.8), running = [], seat = [0, 0, 0], at = [0, 0, 0], speed = [0, 0, 0], shift = rnd(1.5, 3);
    // quiet: something else moves the mouth (talking, another expression). -> { pose, head, blink }
    return function idle(dt, strength, quiet) {
      t += dt;
      let blink = false;
      if ((shift -= dt) <= 0) {   // sit a little differently
        const to = [rnd(-0.085, 0.085), rnd(-0.045, 0.05), rnd(-0.06, 0.06)];
        blink = Math.abs(to[0] - seat[0]) > 0.07 && random() < 0.6;
        seat = to; shift = rnd(2.2, 6.5);
      }
      for (let i = 0; i < 3; i++) {   // a soft spring, so the head starts and stops gently
        speed[i] += ((seat[i] - at[i]) * 14 - speed[i] * 6.4) * dt;
        at[i] += speed[i] * dt;
      }
      const breath = Math.sin(t * 1.55 + 0.35 * Math.sin(t * 0.31));
      if ((next -= dt) <= 0) {
        const able = HABITS.filter(h => !(quiet && h[3])), sum = able.reduce((a, h) => a + h[0], 0);
        let r = random() * sum, h = able[0];
        for (const x of able) if ((r -= x[0]) <= 0) { h = x; break; }
        const hold = rnd(h[2][0], h[2][1]), rise = rnd(0.14, 0.32);
        running.push({ at: 0, rise, hold, fall: rnd(0.3, 0.7), size: rnd(0.65, 1.2), shapes: typeof h[1] === 'function' ? h[1](random() < 0.5 ? 'L' : 'R') : h[1], nod: rnd(-0.012, 0.018) });
        next = rnd(0.7, 3.4) + (random() < 0.2 ? 2 : 0);
      }
      const pose = { sneer: 0.05 * Math.max(0, breath), browInner: 0.05 + 0.05 * drift(t, 3), browOuter: 0.05 + 0.05 * drift(t, 2) };
      let nod = 0;
      running = running.filter(h => {
        h.at += dt;
        const k = hump(h.at, 0, h.rise, h.rise + h.hold, h.rise + h.hold + h.fall) * h.size;
        for (const n in h.shapes) pose[n] = (pose[n] || 0) + h.shapes[n] * k;
        nod += h.nod * k;
        return h.at < h.rise + h.hold + h.fall;
      });
      for (const n in pose) pose[n] *= strength;
      return {
        blink, pose, tone: 1 + 0.07 * strength * drift(t, 1),
        head: [at[0] + 0.02 * drift(t, 0), at[1] + 0.012 * drift(t, 1) + 0.007 * breath + nod, at[2] + 0.014 * drift(t, 2)].map(v => v * strength)
      };
    };
  }

  // ---- Paths for the eyes --------------------------------------------------------------------
  // points: [x, y] or { x, y } or { x, y, at: seconds }. -> { length, at(seconds) }
  // `where` turns a point into [x, y]; it lets a point be something that moves, such as an element.
  function path(points, options, where) {
    const o = Object.assign({ loop: true, move: 'curve' }, options), n = points.length;
    if (!n) throw new Error('A path needs at least one point');
    if (!['curve', 'line', 'jump'].includes(o.move)) throw new Error("move is 'curve', 'line' or 'jump'");
    const get = where || (p => (Array.isArray(p) ? p : [p.x, p.y]));
    const timed = n > 1 && points.every(p => p && typeof p.at === 'number'), closed = o.loop && !timed;
    const start = [0];
    let length;
    if (timed) {
      points.forEach((p, i) => { start[i] = p.at - points[0].at; });
      if (start.some((s, i) => i && s <= start[i - 1])) throw new Error('The times of a path have to increase');
      length = o.duration || start[n - 1] + (o.move === 'jump' ? 0.8 : 0);
    } else {
      // steady speed, except when jumping: then every point gets the same time
      const legs = closed || o.move === 'jump' ? n : n - 1, size = [];
      for (let i = 0; i < legs; i++) {
        const a = get(points[i]) || [0, 0], b = get(points[(i + 1) % n]) || [0, 0];
        size.push(o.move === 'jump' ? 1 : Math.max(0.02, Math.hypot(b[0] - a[0], b[1] - a[1])));
      }
      const sum = size.reduce((a, b) => a + b, 0) || 1;
      length = o.duration || Math.max(1, 0.8 * n);
      for (let i = 1; i <= legs; i++) start[i] = start[i - 1] + size[i - 1] / sum * length;
    }
    const pick = i => get(points[closed ? (i + n) % n : Math.max(0, Math.min(n - 1, i))]);
    return {
      length, loop: o.loop,
      at(t) {
        t = o.loop ? t % length : Math.min(t, length);
        let i = 0;
        while (i + 1 < start.length && start[i + 1] <= t) i++;
        if (o.move === 'jump' || i + 1 >= start.length) return pick(o.move === 'jump' ? Math.min(i, n - 1) : i);
        const k = (t - start[i]) / (start[i + 1] - start[i]), b = pick(i), c = pick(i + 1);
        if (!b || !c) return b || c;
        if (o.move === 'line' || n < 3) return [b[0] + (c[0] - b[0]) * k, b[1] + (c[1] - b[1]) * k];
        const a = pick(i - 1) || b, d = pick(i + 2) || c;   // a smooth curve through all points
        return [0, 1].map(j => 0.5 * (2 * b[j] + (c[j] - a[j]) * k + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * k * k + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * k * k * k));
      }
    };
  }

  // ---- Viewer --------------------------------------------------------------------------------
  // The same seed gives the same blinks and small movements, in every Mascaron player.
  const numbers = seed => () => (seed = seed * 48271 % 2147483647) / 2147483647;

  function mount(el, options) {
    const o = Object.assign({}, DEFAULTS, readSettings(options));
    const data = Mascaron.faces[o.face || Object.keys(Mascaron.faces)[0]];
    if (!data) throw new Error('No face called "' + o.face + '". Loaded: ' + Object.keys(Mascaron.faces).join(', '));
    const blank = () => {
      const c = document.createElement('canvas');
      c.style.cssText = 'display:block;width:100%;height:100%;cursor:grab;touch-action:none';
      c.tabIndex = 0;
      c.setAttribute('role', 'img');
      c.setAttribute('aria-label', '3D face made of dots. Drag or use the arrow keys to turn it.');
      return c;
    };
    const context = c => c.getContext('webgl', { alpha: true, antialias: false, premultipliedAlpha: true });
    let canvas = blank();
    el.appendChild(canvas);
    let gl = context(canvas);
    if (!gl) { canvas.remove(); el.textContent = 'This view needs WebGL, which is off in this browser.'; return null; }

    const random = numbers(o.seed || 1 + Math.floor(Math.random() * 2147483645));
    const rig = createRig(data), still = {
      aCol: Float32Array.from(data.colors, v => v / 255),
      aNor: Float32Array.from(data.normals, v => v / 100),
      aSize: Float32Array.from(data.sizes, v => v / 100),
      aSeed: Float32Array.from({ length: data.count * 3 }, (_, i) => (Math.floor(i / 3) * [0.61803398875, 0.7548776662, 0.5698402910][i % 3]) % 1),
      aFlat: flatten(rig.pos)
    };
    let prog, u, buffers, posBuffer, liveBuffer;
    const attribute = (name, size, array, moving) => {
      const loc = gl.getAttribLocation(prog, name), b = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, array, moving ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW);
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, size, gl.FLOAT, false, 0, 0);
      buffers.push(b);
      return b;
    };
    // Hands the dots to the graphics card: at the start, and again when the browser has thrown them away.
    function load() {
      prog = program(gl); u = {}; buffers = [];
      gl.useProgram(prog);
      ['uRot', 'uZoom', 'uAspect', 'uPx', 'uDot', 'uMode', 'uLift', 'uMono', 'uNear', 'uFar', 'uMid', 'uMove', 'uK', 'uClock', 'uBox']
        .forEach(n => { u[n] = gl.getUniformLocation(prog, n); });
      posBuffer = attribute('aPos', 3, rig.pos, true);
      liveBuffer = attribute('aLive', 2, rig.live, true);
      attribute('aCol', 3, still.aCol); attribute('aNor', 3, still.aNor); attribute('aSize', 1, still.aSize);
      attribute('aSeed', 3, still.aSeed); attribute('aFlat', 2, still.aFlat);
      gl.enable(gl.DEPTH_TEST);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    }
    load();
    // how bright the skin is, for the one-colour modes
    const bright = [];
    for (let i = 0, n = data.rig.groups.skin[1]; i < n; i += 7) bright.push((data.colors[i * 3] * 0.3 + data.colors[i * 3 + 1] * 0.59 + data.colors[i * 3 + 2] * 0.11) / 255);
    bright.sort((a, b) => a - b);
    const lift = Math.max(0.85, Math.min(2.6, 0.66 / Math.max(0.05, bright[Math.floor(bright.length * 0.8)])));

    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    let yaw = 0, pitch = 0, vy = 0, vp = 0, touched = false, drag = null, back = null;   // back: where rotate() is gliding to
    let clock = 0, last = 0, raf = 0, dead = false;

    // ---- What the face is doing
    let act = null, waiting = null, gone = false;   // the dot animation that runs, the one to start after it, and whether the face has left
    const weights = {}, head = [0, 0, 0], look = [0, 0, 0];
    rig.names.forEach(n => { weights[n] = 0; });
    let expr = 'neutral', custom = null, since = 0, tour = -1, tourLeft = 0;
    let held = null;                  // a mouth shape set by viseme()
    let line = null, lineAt = 0, lineDone = null, lineLoop = false;
    let heard = 0, quiet = 0, hearing = false;   // a line with a sound: where that was last, how long it has stood still, whether it can be heard
    let nextBlink = 1.8, lids = [];   // lids: running blinks { at, side, hold }
    let lookAt = null, glance = [0, 0], nextGlance = 1.2;   // lookAt: set by look()
    let aim = null, spot = null;   // aim: what follow() was given; spot: where that is now, in the box

    function begin(name) { expr = name; custom = null; since = 0; }
    function endLine() { line = null; if (lineDone) { const f = lineDone; lineDone = null; f(); } }
    function stopTalking() { if (line && line.audio) line.audio.pause(); endLine(); }
    function startTalking(next, loop) { stopTalking(); held = null; line = next; lineAt = heard = quiet = 0; lineLoop = loop; }
    const showing = () => tour >= 0 || !!line && lineLoop;   // a demo runs
    const read = (text, opts) => { const lang = (opts && opts.lang) || o.lang; return readIPA(lang === 'ipa' ? text : toIPA(text, lang), opts && opts.rate); };
    function express(name) {
      if (!NAMES.includes(name)) throw new Error('Unknown expression "' + name + '". Try: ' + NAMES.join(', '));
      if (showing()) stopTalking();
      o.expression = name; tour = -1;
      begin(name); wake();
    }
    function speech() { begin('neutral'); startTalking(read(o.text), true); }
    function demo(name) {
      if (name === undefined) name = 'auto';
      if (name !== 'auto' && name !== 'talk') throw new Error('Unknown demo "' + name + '". Try: auto, talk');
      stopTalking(); held = null; tour = -1;
      if (name === 'talk') speech(); else { tour = 0; perform(TOUR[0]); }
      wake();
    }
    function perform(step) {
      tourLeft = step[1];
      stopTalking();
      if (step[0] === 'talk') speech(); else begin(step[0]);
    }
    // How far the line is: by its own time, or as far as its sound.
    function hear(dt) {
      hearing = true;
      if (!line.clock) lineAt += dt;
      else {
        const at = Math.max(0, +line.clock() || 0);
        if (at !== heard) {
          if (!at) return endLine();   // back at the start: the sound has ended
          heard = lineAt = at; quiet = 0;
        } else if (at && (quiet += dt) < 0.25) lineAt += dt;   // many players only tell their place now and then
        hearing = at > 0 && quiet < 0.25;   // waiting, paused or over: the mouth rests
        if (at && !hearing && !line.audio && at > line.last - 0.3) return endLine();
      }
      if (lineAt >= line.length && !line.audio) { if (lineLoop) lineAt = 0; else endLine(); }
    }
    const idle = createIdle(random), sway = [0, 0];   // sway: how far idle has turned the head
    const blink = (side, hold) => { lids.push({ at: 0, side: side || 'both', hold: hold || 0.05 }); wake(); };

    // ---- Following
    const inBox = (px, py) => { const b = canvas.getBoundingClientRect(); return [(px - b.left) / b.width * 2 - 1, 1 - (py - b.top) / b.height * 2]; };
    const isElement = p => !!p && typeof p.getBoundingClientRect === 'function';
    const place = page => p => {
      if (isElement(p)) { const b = p.getBoundingClientRect(); return inBox(b.left + b.width / 2, b.top + b.height / 2); }
      if (!p) return null;
      const x = Array.isArray(p) ? p[0] : p.x, y = Array.isArray(p) ? p[1] : p.y;
      if (!Number.isFinite(x) || !Number.isFinite(y)) throw new Error('A point is [x, y], { x, y } or an element');
      return page ? inBox(x, y) : [x, y];
    };
    function unfollow() { const a = aim; aim = null; spot = null; if (a) { a.stop(); a.done(); } }
    function follow(what, options) {
      unfollow();
      if (what === null || what === undefined || what === false) { wake(); return Promise.resolve(); }
      const opts = options || {}, point = place(opts.units === 'page');
      let at, length = Infinity, stop = () => {};
      if (what === 'pointer' || what === 'mouse') {
        let seen = null, timer = 0;
        const move = e => { clearTimeout(timer); seen = [e.clientX, e.clientY]; };
        const lift = e => { if (e.pointerType !== 'mouse') timer = setTimeout(() => { seen = null; }, 1200); };   // a finger that left the screen
        const leave = e => { if (e.pointerType === 'mouse') seen = null; };
        const page = document.documentElement;
        [['pointermove', move], ['pointerdown', move], ['pointerup', lift], ['pointercancel', lift]].forEach(([n, f]) => root.addEventListener(n, f, { passive: true, capture: true }));
        page.addEventListener('pointerleave', leave);
        stop = () => {
          clearTimeout(timer);
          [['pointermove', move], ['pointerdown', move], ['pointerup', lift], ['pointercancel', lift]].forEach(([n, f]) => root.removeEventListener(n, f, { capture: true }));
          page.removeEventListener('pointerleave', leave);
        };
        at = () => seen && inBox(seen[0], seen[1]);
      } else if (typeof what === 'function') at = t => point(what(t));
      else if (isElement(what) && what.getPointAtLength && opts.duration) {   // along a line of an SVG drawing
        const total = what.getTotalLength(), loop = opts.loop !== false;
        if (!loop) length = opts.duration;
        at = t => {
          const p = what.getPointAtLength(total * (loop ? t % opts.duration : Math.min(t, opts.duration)) / opts.duration), m = what.getScreenCTM();
          return inBox(p.x * m.a + p.y * m.c + m.e, p.x * m.b + p.y * m.d + m.f);
        };
      } else if (isElement(what) || typeof what.x === 'number' || (Array.isArray(what) && typeof what[0] === 'number')) { point(what); at = () => point(what); }
      else if (Array.isArray(what)) {
        const line = path(what, opts, point);
        if (!line.loop) length = line.length;
        at = line.at;
      } else throw new Error("follow() takes 'pointer', an element, a point, a list of points or a function");
      lookAt = null;
      aim = { at, length, stop, t: 0, head: calm ? 0 : opts.head === undefined ? 0.3 : +opts.head };
      const ended = new Promise(ok => { aim.done = ok; });
      wake();
      return ended;
    }
    // From a place in the box to eye angles. The target floats a little in front of the face.
    function eyesTo([x, y]) {
      const aspect = canvas.clientWidth / Math.max(1, canvas.clientHeight), fit = Math.min(1, aspect / 0.98), z = 1.5, s = (5.2 - z) / (5.2 * o.zoom * 0.76 * fit);
      const goal = [x * aspect * s, y * s, z];
      const from = (R, p) => {   // direction from point p of the head, in the head's own frame
        const d = [0, 1, 2].map(i => goal[i] - (R[i] * p[0] + R[3 + i] * p[1] + R[6 + i] * p[2]));
        const v = [0, 3, 6].map(c => R[c] * d[0] + R[c + 1] * d[1] + R[c + 2] * d[2]);
        return [Math.atan2(v[0], Math.max(0.05, v[2])), Math.atan2(v[1], Math.hypot(v[0], Math.max(0.05, v[2])))];
      };
      const now = from(rotation(yaw + head[0], pitch + head[1], head[2]), rig.between), body = from(rotation(yaw, pitch, 0), rig.between);
      const soft = (v, m) => { const k = Math.abs(v / m); return Math.sign(v) * (k < 0.7 ? k : 0.7 + 0.4 * Math.tanh((k - 0.7) / 0.4)); };   // eyes slow down near their limit
      const near = Math.hypot(goal[0] - rig.between[0], goal[1] - rig.between[1], z - rig.between[2]);
      return { eyes: [soft(now[0], MAX_LOOK[0]), soft(now[1], MAX_LOOK[1])], meet: 0.3 * Math.atan2(rig.apart, near) / MAX_LOOK[0], body };
    }

    function behave(dt) {
      since += dt;
      if (aim) {
        aim.t += dt;
        spot = aim.at(aim.t) || null;
        if (aim.t >= aim.length) unfollow();
      }
      if (tour >= 0 && (tourLeft -= dt) <= 0) { tour = (tour + 1) % TOUR.length; perform(TOUR[tour]); }
      const pose = custom || (typeof EXPRESSIONS[expr] === 'function' ? EXPRESSIONS[expr](since) : EXPRESSIONS[expr]);
      const moving = typeof EXPRESSIONS[expr] === 'function' && !custom;   // these set their own pace
      let target = pose, turn = pose.head || [0, 0, 0], quick = moving ? 20 : 9;
      if (line) hear(dt);
      const talks = !!line && hearing;
      const said = talks ? mouthAt(line, lineAt + 0.02) : held ? { pose: held, stress: 0 } : null;
      if (said) {
        target = mix(pose, {}, 0.4);
        for (const n in said.pose) target[n] = (target[n] || 0) + said.pose[n];
        quick = 55;
      }
      if (talks) {
        const s = lineAt, beat = said.stress === 2 ? 1 : 0;
        target.browOuter = (target.browOuter || 0) + 0.05 + 0.25 * beat;
        target.browInner = (target.browInner || 0) + 0.05 + 0.18 * beat;
        turn = [turn[0] + 0.05 * Math.sin(s * 1.1) + 0.02 * Math.sin(s * 2.7), turn[1] + 0.035 * Math.sin(s * 2.1) + (said.stress ? 0.012 : 0), turn[2] + 0.03 * Math.sin(s * 0.8)];
      }
      // small signs of life, on top of whatever the face is doing
      const life = calm || !o.idle ? null : idle(dt, Math.min(2, +o.idle) * (talks ? 0.7 : moving ? 0.4 : expr === 'neutral' || custom ? 1 : 0.75), !!(talks || held || custom || expr !== 'neutral'));
      if (life) {
        const still = target;
        target = {};
        for (const n in still) if (n !== 'head' && n !== 'look') target[n] = still[n] * (talks ? 1 : life.tone);
        for (const n in life.pose) target[n] = (target[n] || 0) + life.pose[n];
        turn = turn.map((v, i) => v + life.head[i]);
        if (life.blink && o.blink) { blink(); nextBlink = Math.max(nextBlink, 1.2); }
      }
      // lids: natural blinks plus the ones asked for
      if (o.blink && !calm && (nextBlink -= dt) <= 0) { blink(); if (random() < 0.15) nextBlink = 0.35; else nextBlink = 2 + random() * 3.5; }
      const shut = { L: 0, R: 0 };
      let squeeze = 0;
      lids = lids.filter(b => {
        b.at += dt;
        const c = 0.075, e = c + b.hold, v = b.at < c ? b.at / c : b.at < e ? 1 : 1 - (b.at - e) / 0.15;
        if (v <= 0 && b.at > e) return false;
        const k = v * v * (3 - 2 * v);
        if (b.side !== 'left') shut.R = Math.max(shut.R, k);
        if (b.side !== 'right') shut.L = Math.max(shut.L, k);
        if (b.side !== 'both') squeeze = Math.max(squeeze, k);
        return true;
      });
      // eyes: told where to look, or part of the expression, or wandering a little by themselves
      if (o.glance && !calm && (nextGlance -= dt) <= 0) {
        const far = random() < (talks ? 0.45 : 0.25), side = random() < 0.5 ? -1 : 1;
        glance = far ? [side * (0.25 + random() * 0.3), (random() - 0.4) * 0.4] : [(random() - 0.5) * 0.1, (random() - 0.5) * 0.08];
        nextGlance = far ? 0.4 + random() * 0.8 : 0.7 + random() * 2.4;
      }
      const own = !talks && pose.look, wander = o.glance && !calm ? glance : [0, 0];
      const rolling = expr === 'eyeroll' && own && Math.hypot(own[0], own[1]) > 0.02;   // the one look that wins over following
      const goal = spot && rig.between && !rolling ? eyesTo(spot) : null;
      const gaze = goal ? [goal.eyes[0] + wander[0] * 0.06, goal.eyes[1] + wander[1] * 0.06] : lookAt ? lookAt.slice() : (own ? [own[0] + wander[0] * 0.15, own[1] + wander[1] * 0.15] : wander.slice());
      // the small head movements turn the head, not the gaze: the eyes stay on whoever they look at
      for (let i = 0; i < 2; i++) sway[i] += ((life ? life.head[i] : 0) - sway[i]) * (1 - Math.exp(-dt * 5));
      if (!goal && !lookAt) { gaze[0] -= sway[0] / MAX_LOOK[0]; gaze[1] += sway[1] / MAX_LOOK[1]; }
      if (goal && aim) turn = [turn[0] + clamp(goal.body[0] * aim.head, 0.4), turn[1] - clamp(goal.body[1] * aim.head, 0.3), turn[2]];   // the head helps
      look[2] += ((goal ? goal.meet : 0) - look[2]) * (1 - Math.exp(-dt * 12));
      const jump = 1 - Math.exp(-dt * (expr === 'eyeroll' || expr === 'bored' ? 16 : 32));
      for (let i = 0; i < 2; i++) look[i] += (gaze[i] - look[i]) * jump;
      if (squeeze) target = Object.assign({}, target, { [lids.some(b => b.side === 'left') ? 'smileL' : 'smileR']: 0.4 * squeeze });
      target = rig.expand(target);
      target.lidsUp = Math.max(0, look[1]) * 0.9;
      target.lidsDown = Math.max(0, -look[1]) * (goal ? 0.42 : 0.9);   // keep the eyes visible while they follow something
      const ease = 1 - Math.exp(-dt * quick), soft = 1 - Math.exp(-dt * 9);
      for (const n of rig.names) {
        const lid = n === 'blinkL' || n === 'blinkR', rate = n === 'lidsUp' || n === 'lidsDown' ? jump : MOUTH_SHAPES.test(n) ? ease : lid && moving ? ease : soft;
        base[n] += ((target[n] || 0) - base[n]) * rate;
        weights[n] = lid ? Math.max(base[n], shut[n.slice(5)]) : base[n];
      }
      // lips that have to meet do so whatever the jaw is doing
      weights.mouthClose = weights.jawOpen * Math.max(0, Math.min(1, Math.max(weights.lipsShut, weights.lowerLipUp)));
      // a wide-open eye must still be able to close
      weights.eyeWideL *= 1 - shut.L; weights.eyeWideR *= 1 - shut.R; weights.lidsUp *= 1 - Math.max(shut.L, shut.R);
      weights.lidsDown *= 1 - Math.max(weights.blinkL, weights.blinkR, 0);
      for (let i = 0; i < 3; i++) head[i] += ((calm ? 0 : turn[i]) - head[i]) * (1 - Math.exp(-dt * (moving && since > 0.5 ? 14 : 5)));
    }
    const base = {};
    rig.names.forEach(n => { base[n] = 0; });
    const MOUTH_SHAPES = /^(jawOpen|smile|upperUp|lowerDown|funnel|pucker|stretch|bite|lipsShut|lowerLipUp|tongue)/;

    function draw(k) {
      const dpr = Math.min(root.devicePixelRatio || 1, 2);
      const W = Math.max(1, Math.round(canvas.clientWidth * dpr)), H = Math.max(1, Math.round(canvas.clientHeight * dpr));
      if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
      const R = rotation(yaw + head[0], pitch + head[1], head[2]);
      rig.update(weights, R, typeof k === 'number' ? k : 1, look);
      if (gl.isContextLost()) return;   // see lost()
      gl.bindBuffer(gl.ARRAY_BUFFER, posBuffer); gl.bufferSubData(gl.ARRAY_BUFFER, 0, rig.pos);
      gl.bindBuffer(gl.ARRAY_BUFFER, liveBuffer); gl.bufferSubData(gl.ARRAY_BUFFER, 0, rig.live);
      gl.viewport(0, 0, W, H);
      const b = o.background;
      gl.clearColor(b ? b[0] : 0, b ? b[1] : 0, b ? b[2] : 0, b ? 1 : 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniformMatrix3fv(u.uRot, false, R); gl.uniform1f(u.uZoom, o.zoom);
      gl.uniform1f(u.uAspect, W / H); gl.uniform1f(u.uPx, H); gl.uniform1f(u.uDot, o.dotSize);
      gl.uniform1f(u.uMode, o.mode in MODES ? MODES[o.mode] : 1); gl.uniform1f(u.uLift, lift);
      const high = 1 / (0.76 * o.zoom * Math.min(1, W / H / 0.98)), k01 = act ? Math.min(1, act.t / act.length) : 0;
      gl.uniform1i(u.uMove, act ? act.id : 0); gl.uniform1f(u.uK, act && act.way === 'enter' ? 1 - k01 : k01); gl.uniform1f(u.uClock, act ? act.clock : 0); gl.uniform2f(u.uBox, high * W / H, high);
      gl.uniform3fv(u.uMono, o.mono); gl.uniform3fv(u.uNear, o.near); gl.uniform3fv(u.uFar, o.far); gl.uniform3fv(u.uMid, o.mid || o.near.map((v, i) => (v + o.far[i]) / 2));
      if (act || !gone) gl.drawArrays(gl.POINTS, 0, data.count);
    }

    // ---- Running the dot animations
    function endAct() {
      const ended = act, next = waiting;
      act = waiting = null;
      if (next) begun(next);
      ended.done();
    }
    function begun(next) { act = next; gone = next.way === 'exit'; if (!next.length) endAct(); }
    // way: 'enter', 'exit' or 'fun'. An animation that is still running gets a moment to finish.
    function start(name, way, options) {
      if (!MOVES[name]) throw new Error('Unknown animation "' + name + '". Try: ' + MOVE_NAMES.join(', '));
      if (way !== 'fun' && MOVES[name][0] === 'fun') throw new Error('"' + name + '" plays in place. Use animate(\'' + name + '\')');
      if (calm) { if (way === 'fun') return Promise.resolve(); name = 'dissolve'; options = { duration: Math.min(0.4, options && options.duration >= 0 ? options.duration : 0.4) }; }
      const next = { id: MOVE_NAMES.indexOf(name) + 1, way, t: 0, clock: 0, speed: 1, length: options && options.duration >= 0 ? +options.duration : MOVES[name][1] };
      const ended = new Promise(ok => { next.done = ok; });
      if (act) {
        if (waiting) waiting.done();
        waiting = next;
        act.speed = Math.max(act.speed, (act.length - act.t) / 0.3);
      } else begun(next);
      wake();
      return ended;
    }
    const leaving = () => (waiting || act || { way: gone ? 'exit' : 'enter' }).way === 'exit';
    const enter = (name, options) => start(name || 'gather', 'enter', options);
    const exit = (name, options) => leaving() ? Promise.resolve() : start(name || 'burst', 'exit', options);
    function animate(name, options) {
      const way = MOVES[name] ? MOVES[name][0] : 'fun';
      return way !== 'enter' && leaving() ? enter('dissolve', { duration: 0.5 }).then(() => start(name, way, options)) : start(name, way, options);
    }

    // Move everything on by dt seconds. The animation loop calls this; so can you, to render frame by frame.
    function step(dt) {
      if (act) {
        act.t += dt * act.speed; act.clock += dt;
        if (act.t >= act.length) endAct();
      }
      if (o.sway && !calm && !touched) {
        clock += dt;
        yaw += (Math.sin(clock * 0.55) * 0.5 - yaw) * Math.min(1, dt * 3);
        pitch += (Math.sin(clock * 0.37) * 0.1 - pitch) * Math.min(1, dt * 3);
      } else if (back && !drag) {
        const k = 1 - Math.exp(-dt * 5);
        yaw += (back[0] - yaw) * k; pitch += (back[1] - pitch) * k;
        if (Math.abs(back[0] - yaw) + Math.abs(back[1] - pitch) < 1e-3) back = null;
      } else if (!drag) {
        yaw = clamp(yaw + vy, MAX_YAW); pitch = clamp(pitch + vp, MAX_PITCH);
        vy *= 0.9; vp *= 0.9;
      } else { vy *= 0.8; vp *= 0.8; } // a pause before letting go means no fling
      behave(dt);
      draw(1 - Math.exp(-dt * 45));
    }
    function busy() {
      if (gone && !act && !line && !aim) return false;   // nothing to see
      if ((o.sway || o.blink || o.glance || o.idle) && !calm) return true;
      if (act || drag || line || aim || tour >= 0 || lids.length || (typeof EXPRESSIONS[expr] === 'function' && !custom) || Math.abs(vy) + Math.abs(vp) > 1e-4) return true;
      return since < 1.5; // let a new expression settle
    }
    function frame(now) {
      raf = 0;
      if (dead) return;
      const dt = Math.min(0.05, (now - (last || now)) / 1000);
      last = now;
      step(dt);
      if (busy()) wake(); else last = 0;
    }
    function wake() { if (!raf && !dead) raf = requestAnimationFrame(frame); }

    const down = e => { drag = [e.clientX, e.clientY]; touched = true; vy = vp = 0; back = null; canvas.setPointerCapture(e.pointerId); canvas.style.cursor = 'grabbing'; wake(); };
    const move = e => {
      if (!drag) return;
      vy = (e.clientX - drag[0]) * 0.006; vp = (e.clientY - drag[1]) * 0.006;
      yaw = clamp(yaw + vy, MAX_YAW); pitch = clamp(pitch + vp, MAX_PITCH);
      drag = [e.clientX, e.clientY];
    };
    const up = () => { drag = null; vy *= 0.4; vp *= 0.4; canvas.style.cursor = 'grab'; wake(); };
    const key = e => {
      const k = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
      if (!k) return;
      e.preventDefault(); touched = true; back = null; vy = k[0] * 0.02; vp = k[1] * 0.02; wake();
    };
    // Browsers take the drawing away when too many 3D pictures are open at once, or when the graphics card restarts.
    // Some give it back later. If not, a face that is in view moves to a new canvas.
    let rescue = 0, wait = 600, lostAt = 0;
    function lost(e) {
      e.preventDefault();   // without this it never comes back
      canvas.style.visibility = 'hidden';   // a lost canvas can turn white
      const now = performance.now();
      if (now - lostAt > 60000) wait = 600;
      lostAt = now;
      clearTimeout(rescue); rescue = setTimeout(replace, wait);
    }
    function found() { clearTimeout(rescue); if (dead) return; load(); draw(); canvas.style.visibility = ''; wake(); }
    function replace() {
      if (dead || !gl.isContextLost()) return;
      const box = canvas.getBoundingClientRect();
      const inView = !document.hidden && box.width && box.bottom > 0 && box.right > 0 && box.top < root.innerHeight && box.left < root.innerWidth;
      const next = inView && blank(), fresh = next && context(next);
      if (inView) wait = Math.min(8000, wait * 1.6);   // slower and slower, in case two pages keep taking it from each other
      if (!fresh || fresh.isContextLost()) { rescue = setTimeout(replace, inView ? wait : 600); return; }
      const active = document.activeElement === canvas;
      resize.unobserve(canvas); canvas.replaceWith(next);
      canvas = next; gl = fresh; drag = null;
      listen(); resize.observe(canvas); if (active) canvas.focus({ preventScroll: true });
      found();
    }
    function listen() {
      canvas.addEventListener('pointerdown', down);
      canvas.addEventListener('pointermove', move);
      canvas.addEventListener('pointerup', up);
      canvas.addEventListener('pointercancel', up);
      canvas.addEventListener('keydown', key);
      canvas.addEventListener('webglcontextlost', lost);
      canvas.addEventListener('webglcontextrestored', found);
    }
    listen();
    // Runs a line on top of the current expression, following the sound file if there is one.
    function talk(next, opts) {
      if (showing()) express('neutral');
      const audio = opts && opts.audio;
      startTalking(next, false);
      if (audio) { audio.currentTime = 0; next.audio = audio; next.clock = () => (audio.ended ? 0 : audio.currentTime); }
      else if (opts && opts.clock) { next.clock = opts.clock; next.last = next.cues.length ? next.cues[next.cues.length - 1].start : 0; }
      const done = new Promise(ok => { lineDone = ok; });
      wake();
      return audio ? Promise.resolve(audio.play()).then(() => done, err => { if (line !== next) return done; stopTalking(); throw err; }) : done;
    }
    const resize = new ResizeObserver(wake);
    resize.observe(canvas);
    express(o.expression);
    if (o.follow) follow(o.follow);
    if (o.intro && !calm) enter(o.intro === true ? 'gather' : o.intro);

    return {
      get canvas() { return canvas; },
      get options() { return Object.assign({}, o); },
      express, demo,
      get speaking() { return !!line; },
      get mouthOpen() { return Math.max(0, Math.min(1, weights.jawOpen - weights.mouthClose)); },   // 0 is closed, a wide "ah" about 0.45, a yawn 1
      weight(name) {
        const w = name in weights ? weights[name] : name + 'L' in weights ? (weights[name + 'L'] + weights[name + 'R']) / 2 : NaN;
        if (w !== w) throw new Error('Unknown shape "' + name + '"');
        return w;
      },
      blink() { blink('both'); },
      wink(side) { blink(side === 'left' ? 'left' : 'right', 0.28); },
      mime(text, opts) {
        const next = fit(read(String(text), opts), opts && opts.length), audio = opts && opts.audio;
        if (audio && !(opts.length > 0)) { const known = () => fit(next, audio.duration); if (audio.readyState > 0) known(); else audio.addEventListener('loadedmetadata', known, { once: true }); }
        return talk(next, opts);
      },
      speak(sounds, opts) { return talk(readTimed(sounds, opts && opts.length), opts); },
      viseme(id, strength) {
        if (id === null || id === undefined) { held = null; wake(); return; }
        const v = VISEMES[visemeId(id)], pose = v.to ? mix(v.pose, v.to, 0.5) : v.pose;
        if (showing()) express('neutral'); stopTalking();
        held = {};
        for (const n in pose) held[n] = pose[n] * (strength === undefined ? 1 : strength);
        since = 0; wake();
      },
      stop() { stopTalking(); held = null; tour = -1; wake(); },   // speech, a held mouth shape or a demo
      look(x, y) { unfollow(); lookAt = x === null || x === undefined ? null : [clamp(x, 1.2), clamp(y || 0, 1.2)]; since = 0; wake(); },
      follow,
      get target() { return spot && spot.slice(); },   // where the eyes are aiming, in the box
      shape(mixture) { express('neutral'); custom = Object.assign({}, mixture); wake(); },
      set(next) {
        Object.assign(o, readSettings(next));
        if (next.sway) { touched = false; vy = vp = 0; back = null; }
        if (next.expression) express(next.expression);
        if ('follow' in next) follow(next.follow);
        wake();
      },
      rotate(y, p, smoothly) {
        touched = true; vy = vp = 0; back = null;
        const to = [clamp(y, MAX_YAW), clamp(p || 0, MAX_PITCH)];
        if (smoothly && !calm) back = to; else [yaw, pitch] = to;
        since = 0; wake();
      },
      enter, exit, animate,
      get gone() { return leaving(); },   // true once the face has left, or is leaving
      assemble() { return enter(); },
      pause() { cancelAnimationFrame(raf); raf = 1; },
      resume() { raf = 0; last = 0; wake(); },
      step,
      render: draw,
      destroy() {
        dead = true; clearTimeout(rescue); [act, waiting].forEach(m => m && m.done()); cancelAnimationFrame(raf); resize.disconnect(); stopTalking(); unfollow();
        buffers.forEach(b => gl.deleteBuffer(b)); gl.deleteProgram(prog); canvas.remove();
      }
    };
  }

  const Mascaron = {
    mount, expressions: NAMES, faces: {},
    animations: { enter: group('enter'), exit: group('exit'), fun: group('fun') },
    visemes: VISEMES.map(v => ({ id: v.id, ipa: v.ipa })),
    learn, ipa: toIPA,
    get languages() { return [...LANGUAGES.values()].map(l => ({ code: l.code, name: l.name, own: l.own })); },
    path,   // path(points, { duration, loop, move }).at(seconds): the line follow() takes, to draw it for example
    // Azure viseme events ({ audioOffset, visemeId }, offsets in 100 ns ticks) to timed shapes.
    azure: events => events.map(e => ({ viseme: e.visemeId, at: e.audioOffset / 1e7 }))
  };
  root.Mascaron = Mascaron;
  if (typeof module !== 'undefined' && module.exports) module.exports = Mascaron;

  if (typeof document !== 'undefined') {
    const auto = () => document.querySelectorAll('[data-mascaron]').forEach(el => { if (!el.firstChild) mount(el, { face: el.getAttribute('data-mascaron') || null }); });
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', auto);
    else setTimeout(auto);
  }
})(typeof window !== 'undefined' ? window : globalThis);

(typeof window !== 'undefined' ? window : globalThis).Mascaron.faces[/*NAME*/] = /*DATA*/;
