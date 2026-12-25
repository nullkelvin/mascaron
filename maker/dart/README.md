# Mascaron maker for Dart and Flutter

Turn a portrait photo into an animated 3D face made of dots, on phones, desktops and the web. The face looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The photo stays on the device: no server, no account, nothing to download later. The same photo and options always give the same file, to the last byte, also in [the makers for other languages](https://github.com/nullkelvin/mascaron/blob/main/maker/readme.md).

## Install

```sh
flutter pub add mascaron_maker      # or dart pub add mascaron_maker
```

The maker is a small C library. Flutter and Dart build it for you, with the tools they use anyway: Xcode, the Android NDK, Visual Studio, or clang on Linux. On the web it runs as WebAssembly, which is loaded when the first face is made.

## Start

```dart
import 'package:mascaron_maker/mascaron_maker.dart';

final photo = await ImagePicker().pickImage(source: ImageSource.gallery);
final face = await makeFace(await photo!.readAsBytes(), eyes: 'blue');
```

To show it, take the [mascaron](https://pub.dev/packages/mascaron) package, the player:

```dart
final player = Player(Face.read(face.masc), mode: DotMode.photo);

MascaronFace(player)          // in your widget tree
```

It takes a few seconds, in an isolate of its own, so the app stays smooth.

It reads JPEG, PNG and WebP. For anything else that Flutter can show, such as HEIC on an iPhone, hand over the pixels:

```dart
final image = await decodeImageFromList(bytes);   // from package:flutter/painting.dart
final pixels = await image.toByteData(format: ImageByteFormat.rawStraightRgba);
final face = await makeFaceFromPixels(pixels!.buffer.asUint8List(), image.width, image.height);
```

## What comes back

`face.masc` has the bytes of the file. `face.changes` says what was done to the photo, `face.notes` what could be better, `face.dots` and `face.height` how many dots there are and how tall the face is in the photo.

If a photo doesn't work, there is a `MakerException` with a message for whoever chose it, such as "No face found. Use a photo that shows one face from the front." Its `canForce` says whether the option `force` would make a face anyway. [Which photos work](https://github.com/nullkelvin/mascaron#which-photos-work)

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
