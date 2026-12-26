# Mascaron for Flutter

A living face made of dots, for Flutter on every platform. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The face is one small `.masc` file. [Mascaron](https://github.com/nullkelvin/mascaron) makes it from a portrait photo. No photo at hand? Take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

## Install

```sh
flutter pub add mascaron
```

## Start

Put `ana.masc` in your assets, then:

```dart
import 'package:mascaron/mascaron.dart';

final player = Player(await loadFace('assets/ana.masc'), mode: DotMode.photo);

MascaronFace(player)          // in your widget tree
player.mime('Hello!', 'en');
```

## Tell it what to do

```dart
player.express('smile');                             // 21 expressions, or mix your own
player.mime('Nice to meet you!', 'en');              // moves the lips, silently
player.learn(await loadLanguage('assets/ro.lang'));  // 41 more languages, a small file each
player.mime('Bună ziua!', 'ro');
player.mime('bɔ̃ʒuʁ', 'ipa');                         // or phonetic text from any other tool
player.speak(sounds, clock: () => sound.position.inMicroseconds / 1e6);  // a real voice, lips in step: mouth shapes or phonetic text with times
player.mimeAlong('Hello!', 'en', length: seconds, clock: () => sound.position.inMicroseconds / 1e6);  // a voice without times
player.follow(0.6, 0.4);                             // eyes and head follow a point
player.exit('shatter');                              // 27 dot animations
```

[All commands](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#commands), and [how to use a real voice](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#with-a-real-voice).

## Languages

English is built in. Every other language is a small file of 2 to 93 KB. Put the ones you need in your assets and load them with `learn`. [All 42 languages and how good they are](https://github.com/nullkelvin/mascaron/blob/main/languages/readme.md).

## Licence

Apache 2.0. The language files have their own: CC BY-SA 4.0.
