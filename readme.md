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

## What the command does

It turns `portrait.jpg` into `portrait.masc`, in the folder you are in. That one file, about 240 KB, holds the face and all its movement, and it is all that a [player](players) needs.

With `--open`, your browser also shows the face, with buttons for every expression, the dot animations, talking and the colours. `mascaron portrait.masc` shows a face that you made earlier.

The first run downloads what it needs, about 20 MB. After that it works offline and takes a few seconds per photo. Nothing is uploaded.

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
| `--open` | off | Show the face in your browser when done |
| `-o`, `--out FILE` | `<photo>.masc` | Where to save the face. An existing file is replaced |
| `--name NAME` | the file's name | Name of the face |
| `--eyes COLOUR` | as in the photo | `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5` |
| `--nose STEPS` | `0` | Nose size in small steps, from `-6` (smaller) to `6` (bigger) |
| `--dots N` | `14000` | Roughly how many visible dots, from 4,000 to 60,000. Some more hide behind the lids and lips. |
| `--face N` | `1` | Which face, if the photo has several. 1 is the biggest. |
| `--keep-hair` | off | Don't paint skin over hair |
| `--keep-expression` | off | Keep the photo's expression as the resting face |
| `--force` | off | Go on even if the photo doesn't look suitable |
| `--mode MODE` | `mono` | Colouring that `--open` starts with: `mono`, `photo` or `depth` |
| `--js` | off | Also save the face with its own player as [one JavaScript file](docs/face-js.md), for a web page without npm |

## Same photo, same file

There is no chance and no AI service involved. The same photo and options give the same file, byte for byte, in every language, on Intel and ARM processors alike. [Tests](maker/test/expected.txt) hold every maker to that. An iPhone's HEIC photo is unpacked by another program first, so there a few numbers can differ.

## A face to try

`faces/windswept.masc` is a ready-made face, made from an AI-made portrait that is free to use (CC0). To try the maker without a photo of your own, there is a computer-made head, `tests/head.jpg`. From this project, the command also runs without installing it:

```bash
git clone https://github.com/nullkelvin/mascaron
cd mascaron
./mascaron faces/windswept.masc        # look at a face
./mascaron tests/head.jpg --open       # make one
```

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
| 7 | `src/mascaron/pack.py` | Only for `--open` and `--js`: joins the face, the web player (`runtime/face.template.js`), its speech reader (`runtime/speech.js`) and English (`data/english.json`) |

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

Every face also contains work from other projects. Their notices are in [NOTICE](NOTICE), and a `.masc` names them in its credits. Keep them, and put the NOTICE file into products that ship a face:

- **ICT-FaceKit**, USC Institute for Creative Technologies, MIT: expressions, face shapes and teeth
- **CMU Pronouncing Dictionary**, Carnegie Mellon University, BSD-style, and **ipa-dict**, MIT: English words
- **CLDR**, Unicode License: number words

The other language files have a licence of their own, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), because they are based on Wiktionary. You can ship them with any product. Name the source, and share changes to the files themselves under the same licence.

The maker also contains the networks from MediaPipe (Apache 2.0) that find a face, and a few Rust libraries: [maker/NOTICE](maker/NOTICE). The sample face `faces/windswept.masc` comes from an AI-made portrait under CC0. The test picture `tests/head.jpg` is drawn from ICT-FaceKit's head model.
