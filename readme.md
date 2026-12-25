# Mascaron

Turn a portrait into an animated 3D face made of dots. The **maker** turns a photo into one small `.masc` file, and a **player** brings it to life. Both come for JavaScript, Swift, Kotlin, Java, C#, Dart, Rust, Python and C++.

```bash
uvx mascaron portrait.jpg --open
```

[![A woman's face made of dots](docs/face.jpg)](https://mascaron.dev)

**[Try it in your browser](https://mascaron.dev)**

The face turns in 3D, blinks, smiles, laughs, talks in 42 languages and pulls faces. Its dots can rain in, shatter, blow away like dust or turn into a beating heart. Use it as the face of an AI agent, in an app, a game or a web page.

In architecture, a mascaron is a decorative face.

## Install

> **Version 0.1.0 is on its way.** The packages below aren't on the registries yet. Until then, run the maker straight from here, and copy a player from [players](players):
>
> ```bash
> uvx --from git+https://github.com/nullkelvin/mascaron mascaron path/to/portrait.jpg --open
> ```

### 1. Make a face

You need [uv](https://docs.astral.sh/uv/) (`brew install uv`). There is nothing else to install:

```bash
uvx mascaron path/to/portrait.jpg --open
```

With pip, on Python 3.9 or later:

```bash
pip install mascaron
mascaron path/to/portrait.jpg --open
```

No photo at hand? Skip this step and take the ready-made face [faces/windswept.masc](faces/windswept.masc).

### 2. Add the player to your app

| Language | Install | Ready-made for |
|---|---|---|
| JavaScript, TypeScript | `npm install mascaron` | any page, `<mascaron-face>` |
| Swift | in Xcode, *Add Package Dependencies*: `https://github.com/nullkelvin/mascaron` | SwiftUI |
| Kotlin | `implementation("dev.mascaron:mascaron-compose:0.1.0")` | Jetpack Compose. For Android views: `mascaron-android` |
| Java | `implementation("dev.mascaron:mascaron-swing:0.1.0")` | Swing |
| C# | `dotnet add package Mascaron.Wpf` | WPF, Unity |
| Dart | `flutter pub add mascaron` | Flutter |
| Rust | `cargo add mascaron mascaron-egui` | egui, iced, Slint |
| Python | `pip install "mascaron-player[qt]"` | Qt |
| C++ | copy [one header](players/cpp/mascaron.hpp) | Qt, or any pixel buffer |

Then load the face and tell it what to do, here in JavaScript:

```js
import { load, Player } from 'mascaron';

const player = new Player(await load('portrait.masc'), { mode: 'photo' });
player.attach(document.querySelector('canvas'));
player.express('smile');
player.mime('Hello!', 'en');
```

[players/readme.md](players/readme.md) has the same for every language, all commands, and how to install without these toolkits. All players take the same commands and need no other packages (Python needs numpy). [spec/masc-format.md](spec/masc-format.md) describes the file.

### 3. Make faces in your app

Skip this if the faces are ready before your app ships. To let people use their own photo, add the maker too:

| Language | Install |
|---|---|
| JavaScript, TypeScript | `npm install mascaron-maker` |
| Swift | the same package as the player, product `MascaronMaker` |
| Kotlin | `implementation("dev.mascaron:mascaron-maker-android:0.1.0")` |
| Java | `implementation("dev.mascaron:mascaron-maker:0.1.0")` |
| C# | `dotnet add package Mascaron.Maker` |
| Dart | `flutter pub add mascaron_maker` |
| Rust | `cargo add mascaron-maker` |
| Python | `pip install mascaron` |
| C++ | [with CMake](maker/readme.md#install), or copy [maker/c](maker/c) |

In JavaScript, for example, in the browser or on a server:

```js
import { make } from 'mascaron-maker';
import { read, Player } from 'mascaron';

const face = await make(input.files[0], { eyes: 'blue' });
const player = new Player(await read(face.masc));
```

It runs on the device, so the photo never leaves it. A face takes a few seconds. Every language makes the same file from the same photo, to the last byte. [maker/readme.md](maker/readme.md) has the code for each language, all options and what they need.

## What the command gives you

The first run downloads what it needs, about 20 MB. After that it works offline and takes a few seconds per photo. Nothing is uploaded.

The result is a folder named after the photo, such as `portrait-face`:

| File | What it is |
|---|---|
| `portrait.masc` | The face and all its movement in one small file, for the [players](players) in every language |
| `face.js` | The same for a web page, code and data in one file (about 1 MB) with nothing to install |
| `face.json` | The data on its own, to draw the dots with something else |
| `index.html` | A preview with buttons for every expression, the dot animations, talking and the colour modes. Open it by double-clicking. |

The sections below on pages, expressions, animations and talking are about `face.js`. It can do a little more than the players: it draws with WebGL, follows the mouse by itself and lets you drag the head.

## Which photos work

Best: one face from the front, both eyes open, mouth closed or slightly open, even light, the face 300 pixels tall or more. JPEG, PNG, WebP and iPhone HEIC all work.

Mascaron takes care of these by itself:

- finds the face, straightens it and scales it
- turns a face that looks slightly to the side to the front
- takes out a smile or an open mouth, so the face has a calm resting state to start from
- paints skin over hair on the forehead and temples, and over what the photo cuts off

It refuses a photo with no face, closed eyes, a face turned far to the side or under 70 pixels tall, or one that cuts off more than 20% of the face. `--force` tries all but the first anyway.

It doesn't notice glasses, a hand or a mask, and would paint them onto the skin, so choose another photo. Beards haven't been tested.

## Options

| Option | Default | Meaning |
|---|---|---|
| `-o`, `--out DIR` | `<photo>-face` | Folder for the result. Existing files with the same names are replaced. |
| `--name NAME` | the photo's name | Name of the face, for pages that load several |
| `--eyes COLOUR` | as in the photo | `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5` |
| `--nose STEPS` | `0` | Nose size in small steps, from `-6` (smaller) to `6` (bigger) |
| `--dots N` | `14000` | Roughly how many visible dots, from 4,000 to 60,000. Some more hide behind the lids and lips. |
| `--mode MODE` | `mono` | Colouring the preview starts with: `mono`, `photo` or `depth` |
| `--face N` | `1` | Which face, if the photo has several. 1 is the biggest. |
| `--keep-hair` | off | Don't paint skin over hair |
| `--keep-expression` | off | Keep the photo's expression as the resting face |
| `--force` | off | Go on even if the photo doesn't look suitable |
| `--open` | off | Show the preview when done |

## Same photo, same file

There is no chance and no AI service involved. The same photo and options give the same file, byte for byte, in every language, on Intel and ARM processors alike. [Tests](maker/test/expected.txt) hold every maker to that. An iPhone's HEIC photo is unpacked by another program first, so there a few numbers can differ.

## A face to try

`faces/windswept.masc` is a ready-made face, made from an AI-made portrait that is free to use (CC0). To see it move, run this in the project folder and open <http://localhost:8000/players/js/example.html>:

```bash
python3 -m http.server
```

To try the maker without a photo of your own, use the computer-made head `tests/head.jpg`. From this project, the maker also runs without installing it:

```bash
git clone https://github.com/nullkelvin/mascaron
cd mascaron
./mascaron tests/head.jpg --open
```

## Use a face in a page

```html
<div data-mascaron style="height: 600px"></div>
<script src="face.js"></script>
```

Or create it yourself, to control it:

```html
<div id="box" style="height: 600px"></div>
<script src="face.js"></script>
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
<script src="anna-face/face.js"></script>
<script src="mihai-face/face.js"></script>
```

In code, that is `Mascaron.mount(box, { face: 'anna' })`. `Object.keys(Mascaron.faces)` lists what is loaded.

### In React

The file sets a global `Mascaron`, so import it once for its side effect.

```jsx
import { useEffect, useRef } from 'react';
import './face.js';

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

Colours can be written as `'#3a7bd5'`, as any other CSS colour such as `'gold'`, or as `[r, g, b]` from 0 to 1. `null` brings the default back. They can change at any time:

```js
face.set({ mode: 'mono', mono: '#7fd1ff' });
face.set({ mode: 'depth', near: 'gold', far: '#5b2a86' });
```

In the preview, click the round swatches next to **Mono** and **Depth** to try colours. In depth mode the first is for the closest dots, the second for the furthest. Mid to light colours show the shading best on a dark page.

If the visitor's system asks for reduced motion, the intro, sway, natural blinking, glances, small movements and head movement stay off. Entering and leaving become a short fade, and the fun animations don't play.

## Expressions

```js
face.express('laugh');       // any name from the list below; it stays until the next one
face.blink();                // one blink, on top of the current expression
face.wink();                 // or face.wink('left')
face.look(0.6, 0.3);         // turn the eyes: right, up, from -1 to 1
face.look(null);             // let them move by themselves again
face.shape({ smileL: 0.5, browOuterR: 1 });   // mix your own
```

- **Happy:** `smile` `laugh` `smirk` `shy` `kiss`
- **Upset:** `surprised` `fear` `sad` `pain` `angry` `disgust` `contempt` `pout`
- **Mind:** `thinking` `confused` `sceptical` `bored` `eyeroll`
- **Tired:** `sleepy` `yawn`
- **Other:** `neutral`

`face.demo()` shows them all one after another, and `face.demo('talk')` repeats a sample speech.

### Mixing your own

These names go into `face.shape()`, with weights normally from 0 to 1. Those in the first group move both sides, or one side if you add `L` or `R`: `smile`, `smileL`, `smileR`. Left and right are the person's own.

- **Both or one side:** `smile` `frown` `dimple` `upperUp` `lowerDown` `stretch` `blink` `squint` `eyeWide` `browInner` `browOuter` `browDown` `sneer`
- **Mouth and cheeks:** `jawOpen` `funnel` `pucker` `shrug` `bite` `puff` `mouthLeft` `mouthRight` `lipsShut` `lowerLipUp`
- **Tongue:** `tongueUp` `tongueOut` `tongueBack` `tongueHigh`

Three more move by themselves: `mouthClose` lets the lips meet while the jaw is open, and `lidsUp` and `lidsDown` follow the eyes.

## Small natural movements

Nobody holds completely still, so the face doesn't either. The head drifts and settles, breathing moves it a little, and every few seconds something small happens at random: a brow lifts, the lips press together, a corner of the mouth twitches, the person swallows. The eyes stay on the viewer while the head moves.

It is on from the start and works on top of every expression, talking and following. While the mouth is busy with an expression or speech, only the head, brows and eyes join in.

```js
face.set({ idle: false });   // hold still
face.set({ idle: true });    // move again
face.set({ idle: 0.5 });     // calmer, or up to 2 for livelier
```

In the preview, **Natural moves** switches it on and off. The movements themselves are the list `HABITS` in `runtime/face.template.js`: how often, which shapes and for how long. For a picture that is the same every time, turn off `idle`, `blink`, `glance` and `sway`.

## Dot animations

```js
face.enter('rain');             // the dots arrive and form the face
face.exit('shatter');           // the face leaves
face.animate('heart');          // for fun: something happens, then the face is back
```

- **Enter:** `gather` `rain` `bubbles` `zip` `whirl` `galaxy` `print` `warp` `cloth`
- **Exit:** `burst` `dust` `sand` `blackhole` `smoke` `shatter` `beam` `dissolve`
- **Fun:** `ripple` `jelly` `twist` `ball` `heart` `orbit` `helix` `glitch` `disco` `snowglobe`

Every enter and exit animation works both ways, so `face.enter('sand')` builds the face up from a heap, and `face.exit('galaxy')` turns it into one. The names are also in `Mascaron.animations.enter`, `.exit` and `.fun`.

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

In the preview, **Animations** opens the button bar with all of them. To add your own, put its name in `MOVES` and its formula in `MOVE_CODE`, both in `runtime/face.template.js`.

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

`mime()` reads 42 languages: the 25 most spoken in the world and 17 more. English is built in. Each of the others is one file of 2 to 93 KB in [languages](languages), which `Mascaron.learn()` loads from an address or from its bytes.

In everyday text, the mouth takes a wrong shape in under 1% of the sounds for 27 of them, and in 1 to 8% for 13 harder ones, such as Japanese, Arabic and Thai. Two couldn't be tested that way. [languages/readme.md](languages/readme.md) has the numbers for each language, how they are measured, and what to do for a language that isn't there.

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

`{ viseme: 16, at: 0.12 }` works too, with either Azure's numbers (0–21) or Meta's names (`'PP'`, `'FF'`, `'aa'` …). Browsers only allow sound after a click, so start it from a button.

For a sound that isn't in an `<audio>` element, start it yourself and say how far it is: `face.speak(shapes, { clock: () => context.currentTime - start })`.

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

### The 22 mouth shapes

| ID | Sounds | ID | Sounds |
|---|---|---|---|
| 0 | silence | 11 | aɪ |
| 1 | æ ə ʌ | 12 | h |
| 2 | ɑ | 13 | ɹ |
| 3 | ɔ | 14 | l |
| 4 | ɛ ʊ | 15 | s z |
| 5 | ɝ | 16 | ʃ tʃ dʒ ʒ |
| 6 | j i ɪ | 17 | ð |
| 7 | w u | 18 | f v |
| 8 | o | 19 | d t n θ |
| 9 | aʊ | 20 | k ɡ ŋ |
| 10 | ɔɪ | 21 | p b m |

The numbers follow Azure. When the input is text or IPA, a few sounds use a shape that looks closer: θ moves like ð, and ʊ like a light u.

## Other controls

```js
face.set({ mode: 'depth', dotSize: 1.2 });
face.rotate(0.5, 0);    // turn and nod, in radians
face.pause();  face.resume();
face.step(1 / 60);      // move on by one frame yourself, for example to record a video while paused
face.canvas;            // the <canvas> element
face.destroy();         // remove it and free the graphics memory
```

## Data format

`face.json` holds the same object as `Mascaron.faces[name]`.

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

`eyeR` is the eye on the left of the picture, because left and right are the person's own. The `lid` dots, most of the `mouth` dots and more than half of the eye dots are hidden at rest. If you draw the data yourself, show eye dots only inside their outline in `rig.contours`.

## How it works

The maker is written once, in Rust, and [translated for the other languages](maker/readme.md#how-it-is-built).

| Step | File in `maker/core/src` | What happens |
|---|---|---|
| 1 | `decode.rs`, `finder.rs`, `photo.rs` | Reads the photo, finds the face and 478 landmarks on it with three small networks from MediaPipe, and lays it upright at a standard size |
| 2 | `outline.rs`, `skin.rs` | Moves the jaw line onto the jaw in the photo. Finds hair on the face by its thin lines and its sudden change of colour, then paints skin over it. Fixed rules, no trained model |
| 3 | `expression.rs` | Fits a 3D head with 50 kinds of face shape and 27 facial movements to the landmarks. That gives the angle and the photo's expression. |
| 4 | `cheeks.rs`, `front.rs`, `surface.rs` | Works out the light in the photo to find hollow cheeks. Turns a turned head to the front and completes its hidden side from the other one. Builds a smooth depth surface and spreads the dots, finer around eyes, brows and lips |
| 5 | `rig.rs`, `eyes.rs` | Brings the face to rest, puts every dot on its line of sight so that the front view matches the photo, adds eyelids, full eyeballs, teeth and tongue, and ties every dot to control points that expressions move |
| 6 | `masc.rs` | Writes the `.masc` file: the face and all movement (`spec/behaviour.json`) |
| 7 | `src/mascaron/pack.py` | Only for the command: writes `face.js`: the face, the web version (`runtime/face.template.js`), the speech reader (`runtime/speech.js`) and English (`data/english.json`) |

| To change | Edit in `src/mascaron` |
|---|---|
| Expressions and the Auto sequence | `EXPRESSIONS` and `TOUR` in `runtime/face.template.js` |
| Mouth shapes | `VISEMES` in `runtime/speech.js` |
| How a word is pronounced | The language's `say` in `tools/languages/table.py`, see [languages](languages/readme.md#make-a-file-yourself) |
| The preview page | `runtime/preview.html` |

After a change to movement or speech, run `tools/behaviour/all.sh`, so that `.masc` files and all players get it too. [docs/architecture.md](docs/architecture.md) explains how the parts fit together, and [docs/releasing.md](docs/releasing.md) how a version gets published.

`maker/tools/library/library.npz` is a 0.5 MB extract of the ICT-FaceKit library. You only need the `extract.py` next to it to change it.

Run the tests with:

```bash
maker/check.sh       # the makers, in every language whose tools you have
players/check.sh     # the players
```

### What it was tested on

- Two portrait photos, one of them with a broad smile and a fringe
- 24 AI-made portraits of women, many with hair over the face, a turned head or strong light from one side
- Eight rendered heads with different face shapes, skin tones, angles and expressions. Six were turned into faces; the two that should be refused, with closed eyes and turned 42 degrees, were.
- Phone (HEIC), rotated, black-and-white, very large and very small photos, and one with two faces

These tests ran on Linux. On the rendered heads, the measured angle was within 2 degrees for faces turned up to 12 degrees. Smiles were found but measured somewhat weaker than they were, so a trace can remain.

## Limits

- There is no back of the head, so a face turns about 65 degrees each way.
- Depth is estimated from one photo. It isn't a scan.
- The movements come from a library, so everyone smiles in a similar way.
- Teeth and tongue are the same for everyone, placed to fit the mouth.
- Shadows and smile lines in the photo stay on the skin.

## Licence

Mascaron is free and open source under the [Apache License 2.0](LICENSE). You can use it, change it and sell products made with it, as long as you keep the notices.

The licence covers the code, not the faces that you make. Whether you may publish a face depends on the photo and the person in it.

Every face also contains work from other projects. Their notices are at the top of `face.js` and in [NOTICE](NOTICE), and a `.masc` names them in its credits. Keep them, and put the NOTICE file into products that ship a face:

- **ICT-FaceKit**, USC Institute for Creative Technologies, MIT: expressions, face shapes and teeth
- **CMU Pronouncing Dictionary**, Carnegie Mellon University, BSD-style, and **ipa-dict**, MIT: English words
- **CLDR**, Unicode License: number words

The other language files have a licence of their own, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), because they are based on Wiktionary. You can ship them with any product. Name the source, and share changes to the files themselves under the same licence.

The maker also contains the networks from MediaPipe (Apache 2.0) that find a face, and a few Rust libraries: [maker/NOTICE](maker/NOTICE). The sample face `faces/windswept.masc` comes from an AI-made portrait under CC0. The test picture `tests/head.jpg` is drawn from ICT-FaceKit's head model.
