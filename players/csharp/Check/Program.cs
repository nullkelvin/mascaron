// Compares this player with the shared reference in spec/tests. Usage: dotnet run --project Check <mascaron folder>
using System.Diagnostics;
using System.Globalization;
using Mascaron;

string root = args[0];
double worst = 0;
void Near(double a, object b) { double d = Math.Abs(a - (double)b); if (!(d <= worst)) worst = d; }
Dictionary<string, object> Load(string name) => Json.Map(Json.Parse(File.ReadAllText(Path.Combine(root, name))));
var face = Face.Load(Path.Combine(root, "faces/windswept.masc"));
var want = Load("spec/tests/moments.json"); var script = Json.Map(want["script"]);
var p = new Player(face, Json.Whole(script["seed"])); var moments = Json.List(want["moments"]); int[] which = Json.Wholes(script["dots"]); int k = 0;
foreach (var l in Json.List(want["learn"])) p.Learn(Path.Combine(root, $"languages/{l}.lang"));

Func<double> Sound(double[] at) { int i = 0; return () => at[Math.Min(i++, at.Length - 1)]; }
void Tell(List<object> a)
{
    double N(int i) => (double)a[i]; string S(int i) => (string)a[i];
    switch (S(1))
    {
        case "express": p.Express(S(2)); break;
        case "demo": p.Demo(S(2)); break;
        case "stop": p.Stop(); break;
        case "look": if (a[2] == null) p.LookAround(); else p.Look(N(2), N(3)); break;
        case "follow": if (a[2] == null) p.LookAround(); else p.Follow(N(2), N(3)); break;
        case "blink": p.Blink(); break;
        case "wink": p.Wink(S(2)); break;
        case "viseme": if (a[2] == null) p.ReleaseMouth(); else p.Viseme(Json.Whole(a[2]), N(3)); break;
        case "speak": case "voice": var l = Json.List(a[2]).Select(Json.Nums).ToArray(); p.Speak(l.Select(x => (int)x[0]).ToArray(), l.Select(x => x[1]).ToArray(), N(3), a.Count > 4 ? Sound(Json.Nums(a[4])) : null); break;
        case "sounds": case "mimeTo":
            var told = a[a.Count - 1] == null ? null : Sound(Json.Nums(a[a.Count - 1]));
            if (S(1) == "mimeTo") { p.Mime(S(2), S(3), 1, N(4), told); break; }
            var sounds = Json.List(a[2]).Select(Json.List).ToArray(); p.Speak(sounds.Select(x => (string)x[0]).ToArray(), sounds.Select(x => (double)x[1]).ToArray(), N(3), told); break;
        case "mime": p.Mime(S(2), S(3)); break;
        case "turn": p.Turn(N(2), N(3), true); break;
        case "shape": p.Shape(Json.Map(a[2]).ToDictionary(e => e.Key, e => (double)e.Value)); break;
        default: throw new InvalidOperationException(S(1));
    }
}
for (int n = 0; n < Json.Whole(script["frames"]); n++)
{
    foreach (var x in Json.List(script["do"])) if (Json.Whole(Json.List(x)[0]) == n) Tell(Json.List(x));
    p.Step((double)script["step"]);
    if (k == moments.Count || Json.Whole(Json.Map(moments[k])["frame"]) != n) continue;
    var m = Json.Map(moments[k++]);
    if ((bool)m["speaking"] != p.Speaking) worst = 1;
    var mouth = Json.List(m["mouth"]); Near(p.MouthOpen, mouth[0]); Near(p.Weight("smile"), mouth[1]); Near(p.Weight("lipsShut"), mouth[2]);
    for (int i = 0; i < 9; i++) Near(p.turnedBy[i], Json.List(m["turn"])[i]);
    for (int i = 0; i < which.Length; i++) { int d = which[i]; var w = Json.List(Json.List(m["dots"])[i]); for (int j = 0; j < 3; j++) Near(p.pos[d * 3 + j], w[j]); Near(p.visible[d], w[3]); Near(p.light[d], w[4]); }
}
double moved = worst; worst = 0;
int wrong = Json.List(want["read"]).Count(x => { var r = Json.List(x); var got = p.Reader.Ipa((string)r[1], (string)r[0]); if (got == (string)r[2]) return false; Console.WriteLine($"{r[1]}\n {got}\n {r[2]}"); return true; });
var pictures = Load("spec/tests/pictures.json"); var cases = Json.List(pictures["cases"]); var pixels = new int[240 * 200];
foreach (var c in cases.Select(Json.Map))
{
    var q = new Player(face, Json.Whole(pictures["seed"])) { Mode = (string)c["mode"], Background = new[] { 0.2, 0.4, 0.6 }, Mid = c.TryGetValue("mid", out var mid) ? Json.Nums(mid) : null };
    q.Express("smile"); for (int i = 0; i < 30; i++) q.Step(1 / 60.0);
    var move = (string)c["move"]; var way = move == "" ? "" : face.Moves[move].Group;
    if (way == "enter") q.Enter(move); else if (way == "exit") q.Exit(move); else if (way == "fun") q.Animate(move);
    for (int i = 0; i < Json.Whole(c["frames"]); i++) q.Step(1 / 60.0);
    int n = q.Dots(240, 200); Near(n, c["count"]);
    for (int j = 0; j < 7; j++) Near(Enumerable.Range(0, n).Sum(i => q.Dot(i, j)) / Math.Max(1, n), Json.List(c["mean"])[j]);
    q.Paint(240, 200, pixels);
    for (int j = 0; j < 3; j++) { var light = (double)Json.List(c["light"])[j]; Near((pixels.Average(v => v >> (16 - 8 * j) & 255) - light) / 100, 0.0); }
}
var big = new int[800 * 800]; for (int i = 0; i < 90; i++) { p.Step(1 / 60.0); p.Paint(800, 800, big); }
var t = Stopwatch.StartNew(); for (int i = 0; i < 60; i++) { p.Step(1 / 60.0); p.Paint(800, 800, big); }
Console.WriteLine(string.Create(CultureInfo.InvariantCulture, $"c#: moments {k}, largest difference {moved:0.0e+0}, lines read differently {wrong}, pictures {cases.Count}, off by {worst:0.0e+0}, one frame at 800x800 {t.Elapsed.TotalMilliseconds / 60:0.0} ms"));
return moved > 2e-4 || wrong > 0 || worst > 0.01 ? 1 : 0;
