# Mascaron

Turn a portrait into an animated 3D face made of dots. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

```sh
uvx mascaron portrait.jpg --open
```

That needs only [uv](https://docs.astral.sh/uv/). With pip, on Python 3.9 or later:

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

## From Python

```python
import mascaron

face = mascaron.make("portrait.jpg", eyes="blue")
face.save("ana.masc")
```

`make` also takes the bytes of a photo. `face.changes` says what was done to the photo and `face.notes` what could be better. If a photo doesn't work, there is a `mascaron.PhotoError` with a message for whoever chose it. `help(mascaron.make)` lists the options. There are [makers for eight more languages](https://github.com/nullkelvin/mascaron/blob/main/maker/readme.md), and they give the same file.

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
