# Maker

The maker turns a portrait photo into a `.masc` file, the animated face that every [player](../players) shows. There is one for each language that has a player, so your app can make a face out of a user's own photo.

The photo stays on the device. There is no server, no account and no download later on: everything the maker needs is in the package. The same photo and options give the same file in every language, to the last byte.

## Install

| Language | |
|---|---|
| JavaScript | `npm install mascaron-maker` |
| Swift | the same package as the player, `https://github.com/nullkelvin/mascaron`, product `MascaronMaker` |
| Kotlin, Android | `implementation("dev.mascaron:mascaron-maker-android:0.1.0")` |
| Java | `implementation("dev.mascaron:mascaron-maker:0.1.0")` |
| C# | `dotnet add package Mascaron.Maker` |
| Dart | `dart pub add mascaron_maker`, or `flutter pub add mascaron_maker` |
| Rust | `cargo add mascaron-maker` |
| Python | `pip install mascaron`, which is also the [command](../readme.md#1-make-a-face) |
| C, C++ | with CMake, see below, or add the files in [c](c) to your project |

The packages come with version 0.1.0. They aren't on the registries yet.

With CMake:

```cmake
include(FetchContent)
FetchContent_Declare(mascaron_maker GIT_REPOSITORY https://github.com/nullkelvin/mascaron GIT_TAG 0.1.0 GIT_SHALLOW ON SOURCE_SUBDIR maker/c)
FetchContent_MakeAvailable(mascaron_maker)
target_link_libraries(app PRIVATE mascaron::maker)
```

## Start

Each sample makes a face with blue eyes and hands it to the player.

**JavaScript**, in a browser or in Node

```js
import { make } from 'mascaron-maker';
import { read, Player } from 'mascaron';

const face = await make(input.files[0], { eyes: 'blue' });   // a File, a URL, bytes, pixels or an <img>
const player = new Player(await read(face.masc));
```

**Swift**

```swift
import MascaronMaker

let face = try await Maker.make(photo, options: .init(eyes: "blue"))   // Data, from a PhotosPicker for example
let player = Player(try Face(face.masc))
```

**Kotlin**

```kotlin
import dev.mascaron.maker.*

val face = withContext(Dispatchers.Default) { uri.toFace(context, MakerOptions().eyes("blue")) }   // or bitmap.toFace()
val player = Player(Face.read(face.masc))
```

**Java**

```java
import dev.mascaron.maker.*;

MadeFace face = Maker.make(Files.readAllBytes(Paths.get("portrait.jpg")), new MakerOptions().eyes("blue"));
Player player = new Player(Face.read(face.masc));
```

**C#**

```csharp
var face = await Maker.MakeAsync("portrait.jpg", new MakerOptions { Eyes = "blue" });
var player = new Player(Face.Read(face.Masc));
```

**Dart**

```dart
import 'package:mascaron_maker/mascaron_maker.dart';

final face = await makeFace(await photo.readAsBytes(), eyes: 'blue');
final player = Player(Face.read(face.masc));
```

**Rust**

```rust
use mascaron_maker::{make, Options};

let face = make(&std::fs::read("portrait.jpg")?, &Options { eyes: Some("blue".into()), ..Default::default() })?;
let player = Player::new(Face::read(&face.masc)?);
```

**Python**

```python
import mascaron

face = mascaron.make("portrait.jpg", eyes="blue")
player = Player(read(face.masc))
```

**C++**

```cpp
#include "mascaron_maker.hpp"

const auto face = mascaron::make(mascaron::photo("portrait.jpg"), options);   // mascaron::MakerOptions options; options.eyes = "blue";
mascaron::Player player(mascaron::Face::read(face.masc));
```

To keep a face, save `masc` as a file. Nothing else is needed to show it again.

## Options

They have the same names everywhere, in the way that each language writes them: `keepHair`, `KeepHair` or `keep_hair`.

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

## What comes back

| | |
|---|---|
| `masc` | The face: the bytes of a `.masc` file, about 240 KB |
| `dots` | How many dots there are |
| `height` | Height of the face in the photo, in pixels. 300 or more looks best |
| `changes` | What the maker did to the photo, such as "took out the smile" |
| `notes` | What could be better, in words for whoever chose the photo |

If a photo doesn't work, you get an error with a message that you can show as it is: "No face found. Use a photo that shows one face from the front." Its `canForce` says whether the option `force` would make a face anyway. [Which photos work](../readme.md#which-photos-work)

## Good to know

**Time.** A face takes a few seconds and about 140 MB of memory. JavaScript, Swift's `make`, C#'s `MakeAsync` and Dart work in the background by themselves. In the other languages, use a thread, so that your window doesn't freeze. On two cores of a rented server, a photo took:

| Rust | C, C++, Swift, Dart, Android | Python | JavaScript | C# | Java |
|---|---|---|---|---|---|
| 3 s | 4 s | 4 s | 5 s | 5 to 7 s | 11 to 20 s |

C# and Java get faster after the first face. A C or Swift debug build takes about five times as long.

**Kinds of photos.** JPEG, PNG and WebP work everywhere. HEIC, the format of iPhones, works in Python, Swift, Android and Safari, which can open it. Elsewhere, turn it into a JPEG first, or hand over the pixels.

**Pixels.** Every maker also takes an unpacked picture, from a camera or an image library: `makeFromPixels`, or in JavaScript, Swift and Kotlin an image itself.

**Size.** The package adds 3 to 5 MB to an app. Most of that are the three networks that find the face.

**Unity.** Put `Mascaron.Maker.dll` from the [NuGet package](https://www.nuget.org/packages/Mascaron.Maker) into `Assets/Plugins`. This is not tested yet.

## How it is built

There is one maker, written in Rust in [core](core), without unsafe code and with its own arithmetic where processors and libraries would differ. [build.sh](build.sh) turns it into WebAssembly, and [tools/translate.py](tools/translate.py) turns that into plain source code:

| | How the maker gets there |
|---|---|
| Rust | as it is |
| JavaScript, Python | as WebAssembly |
| C, C++, Swift, Dart, Android | as C. Dart on the web uses the JavaScript maker |
| C#, Java | as C# and Java, so there is no native library to ship |

So a change is made once, in Rust, and [check.sh](check.sh) then runs every maker against the same expected files.

```sh
maker/build.sh          # after a change in core: needs Rust, Node and Python 3
maker/check.sh          # every maker whose tools you have
maker/check.sh js java  # only these
```

The steps from photo to face are in the [readme](../readme.md#how-it-works).

## Licence

Apache 2.0. [NOTICE](NOTICE) lists what the maker contains from others: MediaPipe's face networks, shapes from ICT-FaceKit and a few Rust libraries. A `.masc` file shows a recognisable person, so treat it with the same care as their photo.
