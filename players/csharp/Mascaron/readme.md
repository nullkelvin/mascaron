# Mascaron for C#

A living face made of dots, for WPF, Avalonia, MAUI, Unity or any pixel buffer. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The face is one small `.masc` file. [Mascaron](https://github.com/nullkelvin/mascaron) makes it from a portrait photo. No photo at hand? Take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

## Install

```sh
dotnet add package Mascaron        # the player
dotnet add package Mascaron.Wpf    # with a WPF element
```

## Start

```csharp
var player = new Mascaron.Player(Mascaron.Face.Load("ana.masc")) { Mode = "photo" };

player.Mime("Hello!", "en");
player.Step(1 / 60.0);                                      // one frame further
var pixels = new int[600 * 600];
player.Paint(600, 600, pixels);                             // 0xAARRGGBB each, ready for a bitmap
```

In WPF:

```csharp
var face = new Mascaron.Wpf.MascaronFace { Source = "ana.masc" };

face.Player.Mime("Hello!", "en");
```

For Unity, add [MascaronFace.cs](https://github.com/nullkelvin/mascaron/blob/main/players/csharp/Unity/MascaronFace.cs) to your project.

## Tell it what to do

```csharp
player.Express("smile");                 // 21 expressions, or mix your own
player.Mime("Nice to meet you!", "en");  // moves the lips, silently
player.Learn("ro.lang");                 // 41 more languages, a small file each
player.Mime("Bună ziua!", "ro");
player.Mime("bɔ̃ʒuʁ", "ipa");             // or phonetic text from any other tool
player.Speak(sounds, times, clock: () => sound.Position.TotalSeconds);  // a real voice, lips in step: mouth shapes or phonetic text with times
player.Mime("Hello!", "en", length: seconds, clock: () => sound.Position.TotalSeconds);  // a voice without times
player.Follow(0.6, 0.4);                 // eyes and head follow a point
player.Exit("shatter");                  // 27 dot animations
```

[All commands](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#commands), and [how to use a real voice](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#with-a-real-voice).

## Languages

English is built in. Every other language is a small file of 2 to 93 KB. Ship the ones you need with your app and load them with `Learn`. [All 42 languages and how good they are](https://github.com/nullkelvin/mascaron/blob/main/languages/readme.md).

## Licence

Apache 2.0. The language files have their own: CC BY-SA 4.0.
