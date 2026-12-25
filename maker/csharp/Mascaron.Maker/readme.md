# Mascaron maker for C#

Turn a portrait photo into an animated 3D face made of dots, in any .NET app. The face looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The photo stays on the device: no server, no account, nothing to download later. The same photo and options always give the same file, to the last byte, also in [the makers for other languages](https://github.com/nullkelvin/mascaron/blob/main/maker/readme.md).

## Install

```sh
dotnet add package Mascaron.Maker
```

It is plain C#, with no native library to ship.

## Start

```csharp
using Mascaron;

var face = await Maker.MakeAsync("portrait.jpg", new MakerOptions { Eyes = "blue" });
File.WriteAllBytes("ana.masc", face.Masc);
```

To show it, take the [Mascaron](https://www.nuget.org/packages/Mascaron) package, the player: `new Player(Face.Read(face.Masc))`.

It reads JPEG, PNG and WebP. For anything else, such as a picture from a camera, there is `Maker.MakeFromPixels`. A face takes a few seconds and about 140 MB of memory.

## What comes back

`face.Masc` has the bytes of the file. `face.Changes` says what was done to the photo, `face.Notes` what could be better, `face.Dots` and `face.Height` how many dots there are and how tall the face is in the photo.

If a photo doesn't work, there is a `MakerException` with a message for whoever chose it, such as "No face found. Use a photo that shows one face from the front." Its `CanForce` says whether the option `Force` would make a face anyway. [Which photos work](https://github.com/nullkelvin/mascaron#which-photos-work)

## Options

| Option | Usual | Meaning |
|---|---|---|
| `Name` | `face` | Name of the face |
| `Face` | 1 | Which face, if the photo has several. 1 is the biggest |
| `Eyes` | as in the photo | `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5` |
| `Nose` | 0 | Size of the nose in small steps, from -6 to 6 |
| `Dots` | 14000 | Roughly how many visible dots, from 4,000 to 60,000 |
| `KeepHair` | no | Don't paint skin over hair |
| `KeepExpression` | no | Keep the photo's expression as the resting face |
| `Force` | no | Go on even if the photo doesn't look suitable |

## Licence

Apache 2.0. NOTICE lists what the maker contains from others: MediaPipe's face networks, shapes from ICT-FaceKit and a few Rust libraries. A `.masc` file shows a recognisable person, so treat it with the same care as their photo.
