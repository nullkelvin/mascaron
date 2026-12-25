// The shared check, see maker/test/expected.txt:   maker/check.sh csharp
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Mascaron;

var home = args[0];
var expected = File.ReadAllLines(Path.Combine(home, "maker/test/expected.txt"));
void Same(string name, MadeFace face)
{
    var sum = Convert.ToHexString(SHA256.HashData(face.Masc)).ToLowerInvariant();
    Is(expected.Contains($"{name} {sum}"), $"{name}: {sum} is not what is expected");
}
void Is(bool ok, string text) { if (!ok) { Console.Error.WriteLine(text); Environment.Exit(1); } }

var head = Path.Combine(home, "tests/head.jpg");
var both = new[] { Maker.MakeAsync(File.ReadAllBytes(head)), Maker.MakeAsync(head, new MakerOptions { Name = "Ana", Eyes = "green", Nose = -3, Dots = 8000, KeepHair = true, KeepExpression = true }) };
Same("plain", both[0].Result);
Same("options", both[1].Result);
Is(both[0].Result.Dots > 14000 && both[0].Result.Height > 400, "dots and height");

var pixels = File.ReadAllBytes(Path.Combine(home, "maker/test/head.rgba"));
try { Maker.MakeFromPixels(pixels, 100, 100); Is(false, "should be too small"); }
catch (MakerException e) { Is(e.CanForce && e.Message.Contains("pixels tall"), e.Message); }
var forced = Maker.MakeFromPixels(pixels, 100, 100, new MakerOptions { Force = true });
Is(forced.Notes.Count == 1, "one note");
Same("pixels", forced);
try { Maker.Make(new byte[3]); Is(false, "should be no photo"); }
catch (MakerException e) { Is(!e.CanForce, e.Message); }
Console.WriteLine("C# maker: same faces");
