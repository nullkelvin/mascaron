# Players

A player loads a `.masc` file and draws the face on whatever canvas your language has. All players take the same commands and show the same face at the same moment.

| Language | Folder | Ready-made for | Needs |
|---|---|---|---|
| JavaScript, TypeScript | [js](js) | Any page, `<mascaron-face>` | nothing |
| Swift | [swift](swift) | SwiftUI on iPhone, iPad, Mac, Vision Pro | nothing |
| Kotlin | [android](android) | Android views, Jetpack Compose | Android 8 |
| Java | [java](java) | Swing | nothing |
| C# | [csharp](csharp) | WPF, Unity | nothing |
| Dart | [dart](dart) | Flutter | nothing |
| Rust | [rust](rust) | egui, iced, Slint | nothing |
| Python | [python](python) | Qt | numpy |
| C++ | [cpp](cpp) | Qt | nothing, one header |

For any other toolkit, call `step` and `paint` yourself: `paint` fills a plain block of pixels.

## Install

| Language | |
|---|---|
| JavaScript | `npm install mascaron` |
| Swift | in Xcode, *Add Package Dependencies*: `https://github.com/nullkelvin/mascaron`. In a `Package.swift`: `.package(url: "https://github.com/nullkelvin/mascaron", from: "0.3.0")` |
| Kotlin | `implementation("dev.mascaron:mascaron-compose:0.3.0")`, or `mascaron-android` for views |
| Java | `implementation("dev.mascaron:mascaron-swing:0.3.0")`, or `mascaron` without Swing |
| C# | `dotnet add package Mascaron.Wpf`, or `Mascaron` without WPF. For Unity, copy the `.cs` files of [csharp/Mascaron](csharp/Mascaron) and [csharp/Unity](csharp/Unity) |
| Dart | `flutter pub add mascaron` |
| Rust | `cargo add mascaron mascaron-egui`, or `mascaron-iced` for iced |
| Python | `pip install "mascaron-player[qt]"`, or `mascaron-player` without Qt |
| C++ | copy [mascaron.hpp](https://raw.githubusercontent.com/nullkelvin/mascaron/0.3.0/players/cpp/mascaron.hpp), and [mascaron_qt.hpp](https://raw.githubusercontent.com/nullkelvin/mascaron/0.3.0/players/cpp/mascaron_qt.hpp) for Qt. Or with CMake, see below |

With CMake:

```cmake
include(FetchContent)
FetchContent_Declare(mascaron GIT_REPOSITORY https://github.com/nullkelvin/mascaron GIT_TAG 0.3.0 GIT_SHALLOW ON SOURCE_SUBDIR players/cpp)
FetchContent_MakeAvailable(mascaron)
target_link_libraries(app PRIVATE mascaron::mascaron)
```

No face yet? Take [faces/windswept.masc](../faces/windswept.masc). To make faces from photos in your app, there is a [maker](../maker/readme.md) for each of these languages.

## Start

**JavaScript**

```js
import { load, Player } from 'mascaron';

const player = new Player(await load('ana.masc'), { mode: 'photo' });
player.attach(document.querySelector('canvas'));
player.mime('Hello!', 'en');
```

**Swift**

```swift
let player = Player(try Face(contentsOf: url), mode: .photo)

MascaronView(player)          // in your SwiftUI view
try player.mime("Hello!", "en")
```

**Kotlin**

```kotlin
val player = remember { Player(Face.load(context.assets.open("ana.masc"))) }

MascaronFace(player, Modifier.size(320.dp))
player.mime("Hello!", "en")
```

**Java**

```java
Player player = new Player(Face.load("ana.masc"));

frame.add(new MascaronPanel(player));
player.mime("Hello!", "en");
```

**C#**

```csharp
var face = new MascaronFace { Source = "ana.masc" };   // WPF

face.Player.Mode = "photo";
face.Player.Mime("Hello!", "en");
```

**Dart**

```dart
final player = Player(await loadFace('assets/ana.masc'), mode: DotMode.photo);

MascaronFace(player)          // in your widget tree
player.mime('Hello!', 'en');
```

**Rust**

```rust
let mut face = View::new(Player::new(Face::load("ana.masc")?));   // mascaron_egui::View

ui.add_sized([320.0, 320.0], &mut face);                          // for every frame
face.player.mode = Mode::Photo;
face.player.mime("Hello!", "en")?;
```

With iced, keep a `mascaron_iced::View` in the state of your app, show it with `self.face.show(320, 320)` and talk to `self.face.player()`. For Slint, see the example in [rust/slint](rust/slint/src/main.rs). Both views have an example too: `cargo run --release --example face -- ../../../faces/windswept.masc`. A Tauri app shows a web page, so take the JavaScript player there.

**Python**

```python
player = Player(load("ana.masc"), mode="photo")

MascaronWidget(player).show()    # Qt; or player.step(1 / 60) and player.paint(600, 600)
player.mime("Hello!", "en")
```

**C++**

```cpp
auto *face = new MascaronWidget(mascaron::Face::load("ana.masc"));   // Qt

face->player.mode = mascaron::Mode::photo;
face->player.mime("Hello!", "en");
```

## Commands

The names are the same everywhere. C# starts them with a capital letter. Rust has no optional arguments, so there you write `player.enter("gather", None)?` for the usual length, and a few commands have a second name, such as `speak_alone` for a speech without a sound to follow.

| Command | What it does |
|---|---|
| `express(name)` | An expression: `smile`, `laugh`, `thinking`, ... It stays until the next one, also while the face talks |
| `shape(mix)` | Your own mix of shapes |
| `mime(text, language)` | Moves the lips to a text, without a sound. `'en'`, or a language from `learn` |
| `mime(text, 'ipa')` | The same for text in the phonetic alphabet |
| `learn(file)` | Adds a language to `mime`, see [Languages](#languages) |
| `speak(sounds and times)` | Moves the lips in step with a real voice: mouth shapes or phonetic text with their times, as speech synthesizers give them |
| `viseme(number)` | Holds one mouth shape, for live speech |
| `look(x, y)`, `follow(x, y)` | Eyes only; eyes and head |
| `blink()`, `wink(side)`, `turn(yaw, pitch)` | |
| `enter(name)`, `exit(name)`, `animate(name)` | The 27 dot animations |
| `demo()`, `demo('talk')` | Everything in turn; a sample speech on repeat |
| `stop()` | Ends the speech, a held mouth shape or a demo |
| `speaking`, `mouthOpen` | Whether a line is running; how far the mouth is open: 0 closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the voice |
| `weight(shape)` | How strong a shape is now, by [its name](#names-of-the-shapes) |
| `step(seconds)`, `paint(width, height)` | One moment further; the picture as pixels |

Settings such as `mode` are plain properties. In depth mode the colours run from `near` to `far`, through `mid` if you set it.

In JavaScript, `player.attach(canvas, { webgl: true })` or `<mascaron-face webgl>` lets the graphics card draw the dots. Take it for a large face. The face rests by itself while it is out of sight, and `player.pause()` and `player.resume()` do the same when you want it.

### Names of the expressions

- **Happy:** `smile` `laugh` `smirk` `cheeky` (😜) `shy` `kiss`
- **Upset:** `surprised` `fear` `sad` `pain` `angry` `disgust` `contempt` `pout`
- **Mind:** `thinking` `confused` `sceptical` `bored` `eyeroll`
- **Tired:** `sleepy` `yawn`
- **Other:** `neutral`

### Names of the shapes

These names go into `shape()`, with weights normally from 0 to 1. Those in the first group move both sides, or one side if you add `L` or `R`: `smile`, `smileL`, `smileR`. Left and right are the person's own.

- **Both or one side:** `smile` `frown` `dimple` `upperUp` `lowerDown` `stretch` `blink` `squint` `eyeWide` `browInner` `browOuter` `browDown` `sneer`
- **Mouth and cheeks:** `jawOpen` `funnel` `pucker` `shrug` `bite` `puff` `mouthLeft` `mouthRight` `lipsShut` `lowerLipUp`
- **Tongue:** `tongueUp` `tongueOut` `tongueBack` `tongueHigh` for speech, and `tongueShow`, which hangs it over the lower lip. That one needs an open mouth, with `jawOpen` at about 0.5

Three more move by themselves: `mouthClose` lets the lips meet while the jaw is open, and `lidsUp` and `lidsDown` follow the eyes.

### Names of the dot animations

- **Enter:** `gather` `rain` `bubbles` `zip` `whirl` `galaxy` `print` `warp` `cloth`
- **Exit:** `burst` `dust` `sand` `blackhole` `smoke` `shatter` `beam` `dissolve`
- **Fun:** `ripple` `jelly` `twist` `ball` `heart` `orbit` `helix` `glitch` `disco` `snowglobe`

Every enter and exit animation works both ways: `enter('sand')` builds the face up from a heap, and `exit('galaxy')` turns it into one.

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

## Languages

English is built in. The other 41 are small files in the [languages](../languages) folder, 2 to 93 KB each. Ship the ones you need with your app and load them once:

| Language | |
|---|---|
| JavaScript | `await player.learn('ro.lang');` or `<mascaron-face languages="ro.lang fr.lang">` |
| Swift | `try player.learn(contentsOf: url)` |
| Kotlin | `player.learn(context.assets.open("ro.lang"))` |
| Java | `player.learn(new FileInputStream("ro.lang"));` |
| C# | `player.Learn("ro.lang");`, or its bytes |
| Dart | `player.learn(await loadLanguage('assets/ro.lang'));` |
| Rust | `player.learn("ro.lang")?;`, or `learn_bytes` with `include_bytes!` |
| Python | `player.learn("ro.lang")` |
| C++ | `player.learn("ro.lang");`, or its bytes |

Then name the language with the text:

```js
player.mime('Bună ziua!', 'ro');
```

You get an error that says what to do if the language isn't loaded, or if it can't read the alphabet of the text. If you leave the language out, the player guesses it among those that are loaded. That works for most sentences, but close relatives such as Urdu and Punjabi get mixed up. Name the language when you know it.

[languages/readme.md](../languages/readme.md) lists all languages with their test results, and shows how to use any other language through a program such as eSpeak NG.

## With a real voice

`mime` is silent and guesses the timing from the text. With a voice, it depends on what your synthesizer tells you:

| It gives you | Use |
|---|---|
| Mouth shapes with times. Azure calls them visemes, and the numbers 0 to 21 are the same | `speak` |
| Sounds or words in the phonetic alphabet with times, such as Kokoro and eSpeak NG | `speak`, with the text as it comes. Marks for stress and length are fine, pauses close the mouth, and signs that it doesn't know are skipped |
| Only the sound, such as `say` on a Mac | `mime`, with the length of the sound |

In JavaScript, both also start the sound:

```js
await player.speak([[21, 0], [2, 0.09], [19, 0.22]], { audio });   // an <audio> element
await player.speak([['həˈloʊ', 0], ['wˈɜːld', 0.41]], { audio });
await player.mime('Hello world', 'en', { audio });
```

Everywhere else you play the sound as you always do, and pass a function that says how far it is, in seconds:

| Language | |
|---|---|
| Swift, AVAudioPlayer | `player.speak(shapes) { sound.currentTime }` |
| Kotlin, MediaPlayer | `player.speak(shapes, times) { sound.currentPosition / 1000.0 }` |
| Java, Clip | `player.speak(shapes, times, () -> sound.getMicrosecondPosition() / 1e6);` |
| C#, WPF MediaPlayer | `player.Speak(shapes, times, clock: () => sound.Position.TotalSeconds);` |
| C#, Unity AudioSource | `Player.Speak(shapes, times, clock: () => sound.time);` |
| Dart, just_audio | `player.speak(shapes, clock: () => sound.position.inMicroseconds / 1e6);` |
| Rust, rodio | `player.speak(&shapes, None, move \|\| sound.get_pos().as_secs_f64())?;` |
| Python, QMediaPlayer | `player.speak(shapes, clock=lambda: sound.position() / 1000)` |
| C++, QMediaPlayer | `face->player.speak(shapes, 0, [=] { return sound->position() / 1000.0; });` |
| JavaScript, any other sound | `player.speak(shapes, { clock: () => context.currentTime - start });` |

For phonetic text, `shapes` holds text instead of numbers: `"həˈloʊ"`.

The mouth waits until the sound begins, rests while it is paused, and stops when it ends.

If you have only the sound, give `mime` its length in seconds and the same function. The timing inside the line is a guess, so a word can be a little early or late:

| Language | |
|---|---|
| Swift | `try player.mime(text, "en", length: sound.duration) { sound.currentTime }` |
| Kotlin | `player.mime(text, "en", sound.duration / 1000.0) { sound.currentPosition / 1000.0 }` |
| Java | `player.mime(text, "en", sound.getMicrosecondLength() / 1e6, () -> sound.getMicrosecondPosition() / 1e6);` |
| C# | `player.Mime(text, "en", length: seconds, clock: () => sound.Position.TotalSeconds);` |
| Dart | `player.mimeAlong(text, 'en', length: seconds, clock: () => sound.position.inMicroseconds / 1e6);` |
| Rust | `player.mime_along(text, "en", seconds, move \|\| sound.get_pos().as_secs_f64())?;` |
| Python | `player.mime(text, "en", length=seconds, clock=lambda: sound.position() / 1000)` |
| C++ | `face->player.mime(text, "en", 1, seconds, [=] { return sound->position() / 1000.0; });` |
| JavaScript, any other sound | `player.mime(text, 'en', { length: seconds, clock: () => context.currentTime - start });` |

## Check

```sh
players/check.sh
```

It runs every player whose tools you have against the same script and the same pictures. All of them pass.

The ready-made views have been tested to different degrees:

| | |
|---|---|
| Seen running | Browser, Flutter, Swing, Qt for Python and C++, egui, iced, Slint |
| Drawn by a test tool that imitates Android | Android view, Jetpack Compose |
| Compiles, not yet run | WPF |
| Not yet tried in the real thing | SwiftUI, Unity |

If you use one of the last three rows, please tell us how it went.

The file format is described in [spec/masc-format.md](../spec/masc-format.md).
