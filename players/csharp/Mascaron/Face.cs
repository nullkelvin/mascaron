using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;

namespace Mascaron
{
    /// <summary>What a .masc file holds: the dots, the mesh they sit on, and how it moves.</summary>
    public sealed class Face
    {
        public string Name { get; }
        public int Count { get; }
        internal readonly double[] Positions, Colors, Normals, Sizes, Bind, Points;
        internal readonly int[] Triangles, Mouth, Tongue;   // Tongue: its first triangle and how many it has, null in faces from before 0.2
        internal readonly double[][] Pull;   // for every shape: control point, x, y, z, ...
        internal readonly Dictionary<string, int[]> Groups, Contours;
        internal readonly double[][] Balls = new double[2][];   // right eye, left eye: x, y, radius
        internal readonly int[] Shadow = new int[2], Under = new int[2];
        internal readonly List<string> Shapes;
        internal readonly Dictionary<string, Expression> Expressions = new Dictionary<string, Expression>();
        internal readonly Dictionary<string, Move> Moves = new Dictionary<string, Move>();
        internal readonly List<Habit> Habits = new List<Habit>();
        internal readonly List<Viseme> Visemes = new List<Viseme>();
        internal readonly List<(string Name, double Seconds)> Tour = new List<(string, double)>();
        internal readonly Dictionary<string, double[]> Ipa;
        internal readonly Dictionary<string, object> Names, Reading;
        internal readonly string Text;

        internal class Program { public double[] Constants; public int[] Once, Out; }
        internal sealed class Expression : Program { public bool Moving; public int[] Shapes; }
        internal sealed class Move : Program { public string Group; public double Seconds; public bool View; public int Slots; public int[] Each; }
        internal sealed class Habit { public double Often, From, To; public double[] Left, Right; public bool Sided, Rest; }
        internal sealed class Viseme { public double Hold; public double[] Pose, To; }

        /// <summary>Loads a .masc file.</summary>
        public static Face Load(string path) => Read(File.ReadAllBytes(path));

        /// <summary>Reads the bytes of a .masc file.</summary>
        public static Face Read(byte[] b) => new Face(Unpack(b, "MASC", ".masc"));

        internal static byte[] Unpack(byte[] b, string sign, string kind)
        {
            if (b.Length < 12 || Encoding.ASCII.GetString(b, 0, 4) != sign) throw new InvalidDataException($"This is not a {kind} file");
            if (b[4] != 1) throw new InvalidDataException($"This {kind} file has version {b[4]}. This player reads version 1");
            int size = U32(b, 8), n = 0;
            if (size < 0 || size > 64_000_000) throw new InvalidDataException($"This {kind} file is too large");
            var content = new byte[size];
            using (var z = new DeflateStream(new MemoryStream(b, 12, b.Length - 12), CompressionMode.Decompress))
                for (int k; n < size && (k = z.Read(content, n, size - n)) > 0;) n += k;
            if (n < size) throw new InvalidDataException($"This {kind} file is damaged");
            return content;
        }

        private static int U32(byte[] b, int i) => b[i] | b[i + 1] << 8 | b[i + 2] << 16 | b[i + 3] << 24;

        private static double[] Numbers(byte[] b, int at, double scale)
        {
            int n = U32(b, at), stride = b[at + 4];
            var o = new double[n * stride];
            at += 5;
            for (int c = 0; c < stride; c++)
            {
                bool steps = b[at++] == 1;
                for (int i = 0, v = 0; i < n; i++)
                {
                    int x = b[at + i] | b[at + n + i] << 8;
                    v = steps ? v + x & 65535 : x;
                    o[i * stride + c] = (v > 32767 ? v - 65536 : v) / scale;
                }
                at += 2 * n;
            }
            return o;
        }

        private Face(byte[] b)
        {
            var part = new Dictionary<string, (int At, int Size)>();
            for (int i = 0; i < b.Length;) { int n = U32(b, i + 4); part[Encoding.ASCII.GetString(b, i, 4)] = (i + 8, n); i += 8 + n; }
            Dictionary<string, object> Text8(string name) => Json.Map(Json.Parse(Encoding.UTF8.GetString(b, part[name].At, part[name].Size)));
            double[] Get(string name, double scale = 1) => Numbers(b, part[name].At, scale);
            var meta = Text8("META"); var m = Text8("MOVE");
            Name = (string)meta["name"]; Count = Json.Whole(meta["count"]);
            Groups = Json.Map(meta["groups"]).ToDictionary(e => e.Key, e => Json.Wholes(e.Value));
            Contours = Json.Map(meta["contours"]).ToDictionary(e => e.Key, e => Json.Wholes(e.Value));
            Tongue = meta.TryGetValue("tongue", out var tongue) ? Json.Wholes(tongue) : null;
            for (int k = 0; k < 2; k++) { var eye = Json.Map(Json.Map(meta["eyes"])[k == 0 ? "R" : "L"]); Balls[k] = Json.Nums(eye["ball"]); Shadow[k] = Json.Whole(eye["shadow"]); Under[k] = Json.Whole(eye["under"]); }
            Positions = Get("DOTP", 1000); Colors = Get("DOTC", 255); Normals = Get("DOTN", 100); Sizes = Get("DOTS", 100); Bind = Get("BIND"); Points = Get("MESH", 1000);
            Triangles = Array.ConvertAll(Get("TRIS"), v => (int)v);
            double[] counts = Get("SHPN"), all = Get("SHPS");
            Pull = new double[counts.Length][];
            for (int i = 0, at = 0; i < counts.Length; i++) { int n = (int)counts[i] * 4; Pull[i] = new double[n]; Array.Copy(all, at, Pull[i], 0, n); at += n; }

            Shapes = Json.List(m["shapes"]).Cast<string>().ToList(); Mouth = Json.Wholes(m["mouth"]);
            foreach (var x in Json.Map(m["expressions"])) { var v = Json.Map(x.Value); Expressions[x.Key] = Fill(new Expression { Moving = (bool)v["moving"], Shapes = Json.Wholes(v["shapes"]) }, v); }
            foreach (var x in Json.Map(m["moves"])) { var v = Json.Map(x.Value); Moves[x.Key] = Fill(new Move { Group = (string)v["group"], Seconds = (double)v["seconds"], View = (bool)v["view"], Slots = Json.Whole(v["slots"]), Each = Json.Wholes(v["each"]) }, v); }
            foreach (var x in Json.List(m["habits"])) { var v = Json.Map(x); Habits.Add(new Habit { Often = (double)v["often"], From = (double)v["from"], To = (double)v["to"], Left = Json.Nums(v["left"]), Right = Json.Nums(v["right"]), Sided = (bool)v["sided"], Rest = (bool)v["rest"] }); }
            foreach (var x in Json.List(m["visemes"])) { var v = Json.Map(x); Visemes.Add(new Viseme { Hold = (double)v["hold"], Pose = Json.Nums(v["pose"]), To = Json.Nums(v["to"]) }); }
            foreach (var x in Json.List(m["tour"])) { var v = Json.List(x); Tour.Add(((string)v[0], (double)v[1])); }
            Ipa = Json.Map(m["ipa"]).ToDictionary(e => e.Key, e => Json.Nums(e.Value), StringComparer.Ordinal);
            Names = Json.Map(m["names"]); Reading = Json.Map(m["reading"]); Text = (string)m["text"];
        }

        private static T Fill<T>(T p, Dictionary<string, object> v) where T : Program { p.Constants = Json.Nums(v["constants"]); p.Once = Json.Wholes(v["once"]); p.Out = Json.Wholes(v["out"]); return p; }
    }

    /// <summary>Reads the JSON inside a .masc file, without a library so that it also works in Unity.</summary>
    internal sealed class Json
    {
        private readonly string s;
        private int i;
        private Json(string text) { s = text; }
        public static object Parse(string text) => new Json(text).Value();
        private void Space() { while (i < s.Length && s[i] <= ' ') i++; }

        private object Value()
        {
            Space();
            char c = s[i];
            if (c == '{')
            {
                var m = new Dictionary<string, object>(StringComparer.Ordinal);
                i++; Space();
                while (s[i] != '}') { var k = (string)Value(); Space(); i++; m[k] = Value(); Space(); if (s[i] == ',') { i++; Space(); } }
                i++;
                return m;
            }
            if (c == '[')
            {
                var l = new List<object>();
                i++; Space();
                while (s[i] != ']') { l.Add(Value()); Space(); if (s[i] == ',') { i++; Space(); } }
                i++;
                return l;
            }
            if (c == '"')
            {
                var b = new StringBuilder();
                i++;
                while ((c = s[i++]) != '"')
                {
                    if (c != '\\') { b.Append(c); continue; }
                    c = s[i++];
                    if (c == 'u') { b.Append((char)int.Parse(s.Substring(i, 4), NumberStyles.HexNumber, CultureInfo.InvariantCulture)); i += 4; }
                    else b.Append(c == 'n' ? '\n' : c == 't' ? '\t' : c == 'r' ? '\r' : c == 'b' ? '\b' : c == 'f' ? '\f' : c);
                }
                return b.ToString();
            }
            if (c == 't') { i += 4; return true; }
            if (c == 'f') { i += 5; return false; }
            if (c == 'n') { i += 4; return null; }
            int from = i;
            while (i < s.Length && "+-.eE0123456789".IndexOf(s[i]) >= 0) i++;
            return double.Parse(s.Substring(from, i - from), CultureInfo.InvariantCulture);
        }

        public static Dictionary<string, object> Map(object o) => (Dictionary<string, object>)o;
        public static List<object> List(object o) => (List<object>)o;
        public static int Whole(object o) => (int)Math.Round((double)o);
        public static double[] Nums(object o) => List(o).Select(x => (double)x).ToArray();
        public static int[] Wholes(object o) => List(o).Select(Whole).ToArray();
    }

    /// <summary>Runs the small programs for movement in a .masc file. See spec/masc-format.md</summary>
    internal static class Programs
    {
        /// <summary>Plain numbers: the inputs, then the constants, then one result after another.</summary>
        public static double[] Once(Face.Program p, params double[] inputs)
        {
            int n = inputs.Length + p.Constants.Length;
            var v = new double[n + p.Once.Length / 3];
            inputs.CopyTo(v, 0); p.Constants.CopyTo(v, inputs.Length);
            for (int i = 0; i < p.Once.Length; i += 3) v[n++] = Calc(p.Once[i], v[p.Once[i + 1]], v[p.Once[i + 2]]);
            return v;
        }

        /// <summary>The same for every dot, whole lists at a time.</summary>
        public static void Each(Face.Move m, double[] v, double[][] slots, int n)
        {
            int[] o = m.Each;
            for (int i = 0; i < o.Length; i += 4)
            {
                double[] d = slots[o[i + 1]];
                if (o[i] == 14) { Array.Fill(d, v[o[i + 2]], 0, n); continue; }
                double[] a = slots[o[i + 2]], b = slots[o[i + 3]];
                switch (o[i])
                {
                    case 0: for (int k = 0; k < n; k++) d[k] = a[k] + b[k]; break;
                    case 1: for (int k = 0; k < n; k++) d[k] = a[k] - b[k]; break;
                    case 2: for (int k = 0; k < n; k++) d[k] = a[k] * b[k]; break;
                    default: for (int k = 0, what = o[i]; k < n; k++) d[k] = Calc(what, a[k], b[k]); break;
                }
            }
        }

        private static double Calc(int what, double a, double b) => what switch
        {
            0 => a + b, 1 => a - b, 2 => a * b, 3 => a / b, 4 => Math.Min(a, b), 5 => Math.Max(a, b), 6 => Math.Abs(a), 7 => Math.Floor(a),
            8 => Math.Sqrt(a), 9 => Math.Sin(a), 10 => Math.Cos(a), 11 => Math.Exp(a), 12 => Math.Pow(Math.Max(a, 0), b), _ => a < b ? 1 : 0,
        };
    }
}
