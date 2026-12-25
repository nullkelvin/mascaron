# Mascaron for WPF

A WPF element that shows a living face made of dots. The face is one small `.masc` file that [Mascaron](https://github.com/nullkelvin/mascaron) makes from a portrait photo. To try it, take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

```sh
dotnet add package Mascaron.Wpf
```

```csharp
var face = new Mascaron.Wpf.MascaronFace { Source = "ana.masc" };

face.Player.Mode = "photo";
face.Player.Express("smile");
face.Player.Mime("Hello!", "en");
```

[Mascaron](https://www.nuget.org/packages/Mascaron) has the rest: 20 expressions, 27 dot animations, lips in 42 languages, and how to follow a real voice.

Licence: Apache 2.0.
