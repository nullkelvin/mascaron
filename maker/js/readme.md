# Mascaron maker for JavaScript

Turn a portrait photo into an animated 3D face made of dots, in the browser or in Node. The face looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The photo stays on the device: no server, no account, nothing to download later. The same photo and options always give the same file, to the last byte, also in [the makers for other languages](https://github.com/nullkelvin/mascaron/blob/main/maker/readme.md).

## Install

```sh
npm install mascaron-maker
```

## Start

```js
import { make } from 'mascaron-maker';
import { read, Player } from 'mascaron';                    // the player that shows the face

const face = await make(input.files[0], { eyes: 'blue' });  // from <input type="file" id="input">
const player = new Player(await read(face.masc), { mode: 'photo' });
player.attach(document.querySelector('canvas'));
player.mime('Hello!', 'en');
```

A photo is a `File`, a URL, the bytes of a JPEG, PNG or WebP file, `ImageData`, or an image, canvas or video on the page. Safari also takes HEIC, the format of iPhones.

It takes a few seconds and runs in a worker of its own, so the page stays smooth. Only the first face loads the maker, a WebAssembly file of 4 MB. If your bundler puts it somewhere else, or you serve it yourself, say where, once: `use('/files/mascaron_maker.wasm')`.

From the command line:

```sh
npx mascaron-maker portrait.jpg --eyes blue     # writes portrait.masc
```

## What comes back

`face.masc` has the bytes of the file: save them, send them, or hand them to the player. `face.changes` says what was done to the photo, `face.notes` what could be better, `face.dots` and `face.height` how many dots there are and how tall the face is in the photo.

If a photo doesn't work, `make` throws a `MakerError` with a message for whoever chose it:

```js
try {
  await make(photo);
} catch (e) {
  show(e.message);                        // "No face found. Use a photo that shows one face from the front."
  if (e.canForce) offer({ force: true }); // it could still make a face
}
```

[Which photos work](https://github.com/nullkelvin/mascaron#which-photos-work)

## Options

| Option | Usual | Meaning |
|---|---|---|
| `name` | `face` | Name of the face |
| `face` | 1 | Which face, if the photo has several. 1 is the biggest |
| `eyes` | as in the photo | `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5` |
| `nose` | 0 | Size of the nose in small steps, from -6 to 6 |
| `dots` | 14000 | Roughly how many visible dots, from 4,000 to 60,000 |
| `keepHair` | no | Don't paint skin over hair |
| `keepExpression` | no | Keep the photo's expression as the resting face |
| `force` | no | Go on even if the photo doesn't look suitable |

## Licence

Apache 2.0. NOTICE lists what the maker contains from others: MediaPipe's face networks, shapes from ICT-FaceKit and a few Rust libraries. A `.masc` file shows a recognisable person, so treat it with the same care as their photo.
