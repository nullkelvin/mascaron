# Mascaron

Turn a portrait into an animated 3D face made of dots. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

```sh
uvx --python 3.12 mascaron portrait.jpg --open
```

That needs only [uv](https://docs.astral.sh/uv/). With pip, use Python 3.12 or 3.11:

```sh
pip install mascaron
mascaron portrait.jpg --open
```

Everything runs on your computer, and nothing is uploaded. The result is a folder with:

| File | What it is |
|---|---|
| `portrait.masc` | The face and all its movement in one small file |
| `face.js` | The same for a web page, with nothing to install |
| `index.html` | A preview with buttons for everything the face can do |

## Show it in your app

Players for `.masc` files, all with the same commands:

| Language | Install |
|---|---|
| JavaScript | `npm install mascaron` |
| Swift | `https://github.com/nullkelvin/mascaron` in Xcode |
| Kotlin, Java | `dev.mascaron:mascaron-compose`, `mascaron-android`, `mascaron-swing` or `mascaron` |
| C# | `dotnet add package Mascaron` |
| Dart | `flutter pub add mascaron` |
| Rust | `cargo add mascaron` |
| Python | `pip install mascaron-player` |
| C++ | one header |

[Which photos work, all options, and how it works](https://github.com/nullkelvin/mascaron#readme). [Try a face in your browser](https://mascaron.dev).

## Licence

Apache 2.0. A `.masc` file shows a recognisable person, so treat it with the same care as their photo.
