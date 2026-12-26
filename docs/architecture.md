# Architecture

A **maker** turns a photo into one small `.masc` file. A **player** loads that file, moves the face and draws it. Both come for nine languages. The `mascaron` command is the Python maker.

```
photo ──> maker in your language ──> ana.masc ──> player in your language ──> canvas, view, picture
```

Two rules keep this simple:

1. A player never needs the maker or the photo.
2. A movement is written once and travels inside the file. A new expression reaches every language without anyone writing it again.

## What is where

| Folder | What |
|---|---|
| `maker` | The [maker](../maker/readme.md): `core` in Rust, and a package for each language |
| `src/mascaron` | The Python package and the command |
| `src/mascaron/runtime` | The web player that `mascaron --open` and `--js` use. The movements are written here |
| `languages` | One small file per [language](../languages/readme.md) that `mime()` can read, and their test results |
| `spec` | The formats of [faces](../spec/masc-format.md) and [languages](../spec/lang-format.md), the movements as data, and the reference tests |
| `players` | One [player](../players/readme.md) per language |
| `faces` | A ready-made face to try |
| `site` | The website, [mascaron.dev](https://mascaron.dev). [How it gets online](releasing.md#the-website) |
| `tools` | Rebuild the movement data, the reference tests and the languages, and [release](releasing.md) a version |
| `Package.swift` | The Swift package. Swift wants it at the top of a repository |

## The file

- **Our own container** instead of JSON, which is much larger, or glTF and VRM, which describe meshes with textures. This face is dots that ride on a mesh, hide behind eyelids and lips, and have eyeballs that turn.
- **DEFLATE**, because nearly every language unpacks it without an extra library.
- **Movement as number programs.** Expressions, dot animations and reading rules are short lists of plain operations. A player only needs a small loop to run them.
- **The photo stays out**, and so do its file name and camera data. A `.masc` still shows a recognisable person, so treat it with the same care as their photo.

## Languages

A face carries the mouth shape of every sound, but only one language: English. How another language turns letters into sounds comes in a `.lang` file of its own, so that players stay small and a new language needs no new player.

- **Rules and a list, not a dictionary.** A dictionary of one language takes megabytes. The maker finds short rules in it and lists only the words that they get wrong.
- **Judged by the mouth.** Two sounds that look the same count as the same, which keeps the files small.
- **Data only.** Capitals, accents, digits and number words are in the file too, so a player needs no language library of its own.
- **A way around it.** `mime(text, 'ipa')` takes phonetic text from any other program, and `speak()` the mouth shapes or the phonetic text of a real voice.

## The players

Each player has three layers:

| Layer | Does |
|---|---|
| Reader | `.masc` to a face in memory. Checks lengths and refuses files that are too big |
| Engine | Face and time to the position and light of every dot |
| Painter | Dots to plain pixels, back to front |

The players paint pixels themselves instead of using the graphics card. The picture is then the same everywhere, and any toolkit that can show a bitmap can show a face. A frame of 800 x 800 takes 4 to 11 ms on one processor core. Python takes 30 to 60 ms for 600 x 600.

The [JavaScript file](face-js.md) that `mascaron --js` writes is the exception. It draws with WebGL, and adds what only makes sense on a page: dragging the head, following the mouse or an element, and several faces side by side.

**Why separate players and not one shared core?** One core for everybody, in C++ or Rust, would need a build for every system and processor. Because the movement lives in the file, a player is only about 600 to 2,500 lines, which is easier to install, read and fix.

**What keeps them equal:** blinks and small movements come from one random generator with a seed, so every language makes the same choices. `spec/tests/moments.json` holds a 52-second script with 124 moments, `pictures.json` 57 pictures. `players/check.sh` runs every player against both.

## The maker

The maker is the opposite of the players: it is big, runs once per photo, and needs no window. So there is one, in Rust, for everybody.

- **The same file everywhere.** The maker does its own sines, roots and random numbers, reads photos with the same code, and never lets a processor merge two steps into one. So every language can be tested against the same bytes, and a face doesn't depend on where it was made.
- **No native libraries to ship, where that hurts.** `maker/tools/translate.py` turns the compiled WebAssembly into plain C, C# and Java. An app builds them like its own code. JavaScript and Python run the WebAssembly file itself.
- **Its own small network runner** instead of MediaPipe or a machine learning library. It reads the three face networks of MediaPipe, 2.8 MB, and knows only the 15 kinds of steps in them.
- **Nothing else changes in the photo's path.** The languages only pass bytes in and out, and options as lines of `name=value`.

## Adding a movement

1. Write it in `src/mascaron/runtime`: expressions, small movements and dot animations in `face.template.js`, mouth shapes in `speech.js`. How a language is read is made by `tools/languages`.
2. Run `tools/behaviour/all.sh`. It needs Node, Python and Rust, and once `npm install` in `tools/behaviour`. It turns the movements into data, and rebuilds the maker, the sample face and the reference tests.
3. Run `maker/check.sh` and put the new sums into `maker/test/expected.txt`. Run `players/check.sh`. No player needs a change.

Faces that you made earlier keep their old movements. `mascaron.masc.renew(data)` puts the new ones into an existing `.masc` file. Faces from before 0.2 have no tongue to stick out, so make those again from their photo.
