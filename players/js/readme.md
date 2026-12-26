# Mascaron for JavaScript

A living face made of dots, on any web page. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The face is one small `.masc` file. [Mascaron](https://github.com/nullkelvin/mascaron) makes it from a portrait photo. No photo at hand? Take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

## Install

```sh
npm install mascaron
```

Or without a build step, straight from a page: `https://cdn.jsdelivr.net/npm/mascaron/mascaron.js`

## Start

```js
import { load, Player } from 'mascaron';

const player = new Player(await load('ana.masc'), { mode: 'photo' });
player.attach(document.querySelector('canvas'));
player.mime('Hello!', 'en');
```

Or as an element, with the player in its `player` property:

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/mascaron/mascaron.js"></script>
<mascaron-face src="ana.masc" mode="photo" expression="smile" style="height: 400px"></mascaron-face>
```

For a large face, let the graphics card draw it: `player.attach(canvas, { webgl: true })` or `<mascaron-face webgl>`. `player.pause()` and `player.resume()` hold it still.

It has no dependencies, and types for TypeScript are included. It also runs in Node, where `paint(width, height)` gives you the pixels.

## Tell it what to do

```js
player.express('smile');                 // 21 expressions, or mix your own
player.mime('Nice to meet you!', 'en');  // moves the lips, silently
await player.learn('ro.lang');           // 41 more languages, a small file each
player.mime('Bună ziua!', 'ro');
player.mime('bɔ̃ʒuʁ', 'ipa');             // or phonetic text from any other tool
player.speak(sounds, { audio });         // a real voice, lips in step: mouth shapes or phonetic text with times
player.mime('Hello!', 'en', { audio });  // a voice without times
player.follow(0.6, 0.4);                 // eyes and head follow a point
player.exit('shatter');                  // 27 dot animations
```

[All commands](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#commands), and [how to use a real voice](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#with-a-real-voice).

## Languages

English is built in. Every other language is a small file of 2 to 93 KB. Put the ones you need next to your page and load them with `learn`. [All 42 languages and how good they are](https://github.com/nullkelvin/mascaron/blob/main/languages/readme.md).

## Licence

Apache 2.0. The language files have their own: CC BY-SA 4.0.
