# A face in one JavaScript file

For a web page that uses npm, take the [JavaScript player](../players/js/readme.md) and a `.masc` file. This page is about the other way: one file that holds the face and its own player, with nothing to install.

```bash
mascaron portrait.jpg --js     # writes portrait.masc and portrait.js
mascaron ana.masc --js         # or from a face that you have already
```

The file is about 1 MB. It can do a little more than the players: it draws with WebGL, follows the mouse by itself and lets you drag the head. It's also what `mascaron --open` shows in your browser, with buttons for everything.

## Use a face in a page

```html
<div data-mascaron style="height: 600px"></div>
<script src="portrait.js"></script>
```

Or create it yourself, to control it:

```html
<div id="box" style="height: 600px"></div>
<script src="portrait.js"></script>
<script>
  const face = Mascaron.mount(document.querySelector('#box'), { mode: 'photo', expression: 'smile' });
</script>
```

The background is transparent. Use a ground darker than the skin, because it shows through the brows and pupils.

### Several faces

Load one file per face and choose by name:

```html
<div data-mascaron="anna" style="height: 500px"></div>
<div data-mascaron="mihai" style="height: 500px"></div>
<script src="anna.js"></script>
<script src="mihai.js"></script>
```

In code, that is `Mascaron.mount(box, { face: 'anna' })`. `Object.keys(Mascaron.faces)` lists what is loaded.

### In React

The file sets a global `Mascaron`, so import it once for its side effect.

```jsx
import { useEffect, useRef } from 'react';
import './portrait.js';

export function Face({ expression = 'neutral' }) {
  const box = useRef(null);
  const face = useRef(null);

  useEffect(() => {
    face.current = window.Mascaron.mount(box.current);
    return () => face.current.destroy();
  }, []);

  useEffect(() => { face.current.express(expression); }, [expression]);

  return <div ref={box} style={{ height: 600 }} />;
}
```

### Settings

Pass these to `Mascaron.mount(element, settings)`, or change them later with `face.set({ ... })`.

| Setting | Default | Meaning |
|---|---|---|
| `face` | the first one loaded | Name of the face. Only for `mount`. |
| `mode` | `'mono'` | `'mono'`, `'photo'` or `'depth'` |
| `expression` | `'neutral'` | Any name in `Mascaron.expressions` |
| `blink` | `true` | Blink naturally every few seconds |
| `glance` | `true` | Eyes make small natural movements |
| `idle` | `1` | Small random movements of the head and face. `0` or `false` turns them off, `2` doubles them. |
| `follow` | `null` | What the eyes follow from the start, such as `'pointer'` |
| `sway` | `true` | Turn slowly from side to side until someone drags |
| `seed` | `null` | A number that makes blinks and small movements the same every time. Only for `mount`. |
| `intro` | `true` | How the dots arrive at the start: the name of any enter or exit animation. `true` is `'gather'`, `false` is none. |
| `dotSize` | `1` | Dot size multiplier |
| `zoom` | `1` | Size of the face in its box |
| `lang` | `'auto'` | Language for `mime()` when you don't name one: `'en'`, the code of a language that you loaded, `'ipa'`, or `'auto'` to guess among the loaded ones |
| `text` | a short greeting | What `face.demo('talk')` says |
| `background` | `null` | A colour, or `null` for transparent |
| `mono` | pale mint, `#ccedeb` | Dot colour in mono mode |
| `near`, `far` | peach `#ffcc9e`, blue `#295c70` | Colours of the closest and furthest dots in depth mode |
| `mid` | `null` | A third colour halfway between them. `null` blends them directly. |

Colours can be written as `'#3a7bd5'`, as any other CSS colour such as `'gold'`, or as `[r, g, b]` from 0 to 1. `null` brings the default back. They can change at any time:

```js
face.set({ mode: 'mono', mono: '#7fd1ff' });
face.set({ mode: 'depth', near: 'gold', far: '#5b2a86' });
```

In the preview, click the round swatches next to **Mono** and **Depth** to try colours. In depth mode the first is for the closest dots, the second for the furthest. Mid to light colours show the shading best on a dark page.

If the visitor's system asks for reduced motion, the intro, sway, natural blinking, glances, small movements and head movement stay off. Entering and leaving become a short fade, and the fun animations don't play.

## Expressions

```js
face.express('laugh');       // any of the 21 names; it stays until the next one
face.blink();                // one blink, on top of the current expression
face.wink();                 // or face.wink('left')
face.look(0.6, 0.3);         // turn the eyes: right, up, from -1 to 1
face.look(null);             // let them move by themselves again
face.shape({ smileL: 0.5, browOuterR: 1 });   // mix your own
```

[All names](../players/readme.md#names-of-the-expressions). `face.demo()` shows them all one after another, and `face.demo('talk')` repeats a sample speech.

`face.shape()` takes [these names](../players/readme.md#names-of-the-shapes), with weights normally from 0 to 1.

## Small natural movements

Nobody holds completely still, so the face doesn't either. The head drifts and settles, breathing moves it a little, and every few seconds something small happens at random: a brow lifts, the lips press together, a corner of the mouth twitches, the person swallows. The eyes stay on the viewer while the head moves.

It is on from the start and works on top of every expression, talking and following. While the mouth is busy with an expression or speech, only the head, brows and eyes join in.

```js
face.set({ idle: false });   // hold still
face.set({ idle: true });    // move again
face.set({ idle: 0.5 });     // calmer, or up to 2 for livelier
```

In the preview, **Natural moves** switches it on and off. The movements themselves are the list `HABITS` in `src/mascaron/runtime/face.template.js`: how often, which shapes and for how long. For a picture that is the same every time, turn off `idle`, `blink`, `glance` and `sway`.

## Dot animations

```js
face.enter('rain');             // the dots arrive and form the face
face.exit('shatter');           // the face leaves
face.animate('heart');          // for fun: something happens, then the face is back
```

[All names](../players/readme.md#names-of-the-dot-animations). Every enter and exit animation works both ways, so `face.enter('sand')` builds the face up from a heap, and `face.exit('galaxy')` turns it into one. The names are also in `Mascaron.animations.enter`, `.exit` and `.fun`.

Each call returns a promise that resolves when the animation ends, or when a newer one replaces it. All take `{ duration: seconds }`. The face keeps blinking, talking and following meanwhile.

```js
// close a dialog once the face has gone
await face.exit('dust');
dialog.close();

// start hidden and appear later
const face = Mascaron.mount(box, { intro: false });
face.exit('dissolve', { duration: 0 });
button.onclick = () => face.enter('whirl');

face.gone;                      // true once the face has left, or is leaving
```

A new animation lets the running one finish quickly first. `face.animate()` also takes enter and exit names. If the face is gone and you ask for a fun or exit animation that way, it comes back first.

In the preview, **Animations** opens the button bar with all of them. To add your own, put its name in `MOVES` and its formula in `MOVE_CODE`, both in `src/mascaron/runtime/face.template.js`.

## Eyes that follow

In the preview, **Follow mouse** switches this on and off. **Eye path** lets you click points or draw a line on the picture, and **Copy code** gives you the code for it.

```js
face.follow('pointer');                         // the mouse or a finger, anywhere on the page
face.follow(document.querySelector('#box'));    // an element, also while it moves or the page scrolls
face.follow([0.8, 0.5]);                        // a point
face.follow([[-0.8, 0], [0, 0.8], [0.8, 0]], { duration: 4 });              // a path, round and round
face.follow([[-0.8, 0], [0.8, 0]], { move: 'jump', duration: 2 });          // from point to point
face.follow([{ x: 0, y: 0, at: 0 }, { x: 0.8, y: 0.3, at: 1.5 }]);          // with your own times, in seconds
face.follow(t => [Math.sin(t), 0.3 * Math.cos(2 * t)]);                     // your own function of the seconds
face.follow(null);                              // stop
```

A point is `[x, y]` in the face's box: `[0, 0]` is the middle, `[1, 1]` the top right corner, and `[-1, -1]` the bottom left. Values beyond 1 lie outside the box. A list can also contain elements, to look from one to the next.

| Option | Default | Meaning |
|---|---|---|
| `duration` | 0.8 s per point | Seconds for the whole path |
| `move` | `'curve'` | `'curve'`, `'line'` or `'jump'` |
| `loop` | `true` | Start again at the end. With `false`, the promise that `follow()` returns resolves when the path ends. |
| `units` | `'box'` | `'page'` reads points as pixels in the browser window |
| `head` | `0.3` | How much the head turns along, from 0 (eyes only) to 1 |

To follow a line in an SVG drawing, pass its `<path>` together with a `duration`. To start following right away, pass `follow: 'pointer'` to `mount`.

The eyes keep their target while the face talks, laughs or turns. Only `eyeroll` breaks away. `face.target` gives the place they are aiming at, and `Mascaron.path(points, options).at(seconds)` gives a path's position, to draw it for example.

## Talking

`mime()` moves the lips without a sound. If you have a voice, `speak()` keeps the lips in step with it.

```js
await face.mime('Nice to meet you', { lang: 'en', rate: 1.2 });

await Mascaron.learn('ro.lang');                    // one of 41 more languages
await face.mime('Bună ziua!', { lang: 'ro' });

await face.mime('bɔ̃ʒuʁ', { lang: 'ipa' });          // or phonetic (IPA) text
```

`mime()` and `speak()` return a promise that resolves when the line ends. `face.express('sad')` changes the expression while the face talks. `face.stop()` ends a line early.

### Languages

`mime()` reads 42 languages: the 25 most spoken in the world and 17 more. English is built in. Each of the others is one file of 2 to 93 KB in [languages](../languages), which `Mascaron.learn()` loads from an address or from its bytes.

In everyday text, the mouth takes a wrong shape in under 1% of the sounds for 27 of them, and in 1 to 8% for 13 harder ones, such as Japanese, Arabic and Thai. Two couldn't be tested that way. [languages/readme.md](../languages/readme.md) has the numbers for each language, how they are measured, and what to do for a language that isn't there.

`mime()` throws an error that says what to do if a language isn't loaded or can't read the alphabet of a text. `Mascaron.ipa('Bună ziua', 'ro')` shows how a text is read, and `Mascaron.languages` what is loaded.

### With a real voice

Give `speak()` the sounds with their start times in seconds, and the audio. It starts the sound, and the lips follow it:

```js
const audio = new Audio('hello.mp3');
await face.speak([
  { sound: 'h', at: 0.05 },
  { sound: 'ə', at: 0.12 },
  { sound: 'l', at: 0.20 },
  { sound: 'oʊ', at: 0.28 }
], { audio });
```

A sound can also be a whole word, `{ sound: 'həˈloʊ', at: 0.05 }`, and the short form `['həˈloʊ', 0.05]` means the same. You can pass on what Kokoro or eSpeak NG gives you as it comes: marks for stress and length are fine, pauses close the mouth, and signs that it doesn't know are skipped.

`{ viseme: 16, at: 0.12 }` works too, with either Azure's numbers ([0–21](../players/readme.md#the-22-mouth-shapes)) or Meta's names (`'PP'`, `'FF'`, `'aa'` …). Browsers only allow sound after a click, so start it from a button.

For a sound that isn't in an `<audio>` element, start it yourself and say how far it is: `face.speak(shapes, { clock: () => context.currentTime - start })`.

**A voice without times**, such as `say` on a Mac: let `mime()` guess the timing and stretch it to the sound. A word can be a little early or late.

```js
await face.mime('Nice to meet you', { lang: 'en', audio });
await face.mime('Nice to meet you', { lang: 'en', length: 1.4, clock: () => context.currentTime - start });
```

**Azure text-to-speech** sends viseme events while it creates the voice. Collect them, then play them with the audio:

```js
const events = [];
synthesizer.visemeReceived = (_, e) => events.push({ audioOffset: e.audioOffset, visemeId: e.visemeId });
// ...once the voice is ready, with its sound in an <audio> element:
face.speak(Mascaron.azure(events), { audio });
```

This part was tested with simulated events, not with a live Azure account.

**Live streams:** set the mouth directly as events arrive.

```js
face.viseme(16);      // hold a shape
face.viseme(null);    // let go
```

## Other controls

```js
face.set({ mode: 'depth', dotSize: 1.2 });
face.rotate(0.5, 0);    // turn and nod, in radians
face.pause();  face.resume();
face.step(1 / 60);      // move on by one frame yourself, for example to record a video while paused
face.mouthOpen;         // 0 closed, a wide "ah" about 0.45, a yawn 1: for a glow that moves with the voice
face.weight('smile');   // how strong a shape is now
face.canvas;            // the <canvas> element
face.destroy();         // remove it and free the graphics memory
```

## The numbers behind a face

`Mascaron.faces[name]` holds them, if you want to draw the dots with something else.

| Key | Content |
|---|---|
| `count` | Number of dots |
| `positions` | `x, y, z` for each dot. x points right, y up, z toward the viewer. The face is about 2,000 units tall. |
| `colors` | `r, g, b` from 0 to 255 |
| `normals` | Surface direction × 100 |
| `sizes` | Relative dot size × 100 |
| `rig.groups` | First dot and number of dots for `skin`, `eyeR`, `eyeL`, `lidR`, `lidL`, `mouth` |
| `rig.points`, `rig.triangles` | The control mesh that moves the dots |
| `rig.bind` | For each dot: its triangle, and two weights × 100 |
| `rig.shapes` | For each shape: `point, dx, dy, dz` of every control point it moves |
| `rig.eyes` | For each eye: centre and radius of the ball, which dots are lid shadow, and how many dots at the end of the group replace that shadow when the eye turns |
| `rig.contours` | Outline of the eyes and mouth, used to hide what's behind them |
| `rig.tongue` | The tongue that hangs out: its first triangle and how many it has |

`eyeR` is the eye on the left of the picture, because left and right are the person's own. The `lid` dots, most of the `mouth` dots and more than half of the eye dots are hidden at rest. If you draw the data yourself, show eye dots only inside their outline in `rig.contours`.
