using System;
using System.Collections.Generic;
using System.Linq;
using static System.Math;

namespace Mascaron
{
    /// <summary>Moves a face over time. Call Step() for every frame, then Paint().</summary>
    /// <remarks>Copyright 2026 The Mascaron authors, Apache License 2.0, http://www.apache.org/licenses/LICENSE-2.0</remarks>
    public sealed class Player {
        static double CAMERA = 5.2, LOOK_X = 0.46, LOOK_Y = 0.4;
        static int PER_DOT = 8;

        /// <summary>"mono", "photo" or "depth".</summary>
        public string Mode = "mono";
        /// <summary>Colours from 0 to 1. A Background of null is see-through.</summary>
        public double[] Mono = {0.80, 0.93, 0.92}, Near = {1, 0.80, 0.62}, Far = {0.16, 0.36, 0.44}, Background = null;
        /// <summary>A colour halfway between Near and Far for depth mode, or null for none.</summary>
        public double[] Mid = null;
        public double Zoom = 1, DotSize = 1, Idle = 1;
        public bool Sway = true, Blinks = true, Glances = true;

        /// <summary>The names that Express() takes, and those for Enter(), Exit() and Animate().</summary>
        public List<string> Expressions, Animations;
        public readonly Face Face;
        public Reader Reader;

        private int S, N, blinkL, blinkR, lidsUp, lidsDown, mouthClose, jawOpen, lipsShut, lowerLipUp, tongueShow, eyeWideL, eyeWideR, smileL, smileR;
        private int[] sneer, browInner, browOuter;
        private long seed;
        internal readonly double[] pos, visible, light, turnedBy = new double[9];
        private double[] eased, weights, head = new double[3], eyes = new double[3], swayed = new double[2], cur, light0, middle, flatX, flatY, own;
        private byte[] part;
        private double apart, lift;
        private double yaw, pitch, clock, since, tourLeft, lineAt, heard, quiet, nextBlink = 1.8, nextGlance = 1.2, aspect = 1;
        private double[] back, custom, held, lookAt, spot, glance = {0, 0};
        private bool touched, loop, hearing, gone, covered;
        private string expression = "neutral";
        private int tour = -1;
        private Reader.Line line;
        private Func<double> sound;
        private List<Lid> lids = new List<Lid>();
        private Act act, waiting;
        // small signs of life
        private double lifeT, lifeNext, lifeShift;
        private double[] phase = new double[12], at = new double[3], speed = new double[3];
        private double[] seat = {0, 0, 0};
        private List<Small> running = new List<Small>();
        // reused for every picture
        private double[][] slots = new double[0][];
        private double[] dots = new double[0];
        private long[] order = new long[0];

        private sealed class Lid { public double at, hold; public string side; }
        private sealed class Act { public Face.Move move; public string way; public double t, clock, speed = 1, length; }
        private sealed class Small { public double at, rise, Hold, fall, size, nod; public double[] Pose; }

            /// <summary>The same seed, from 1 to 2147483646, gives the same blinks and small movements.</summary>
        public Player(Face face, long seed = 0) {
            Face = face; Reader = new Reader(face); S = Face.Shapes.Count; N = Face.Count;
            Expressions = new List<string>(Face.Expressions.Keys);
            Animations = new List<string>(Face.Moves.Keys);
            this.seed = seed > 0 ? seed : 1 + new Random().Next(2147483645);
            blinkL = Index("blinkL"); blinkR = Index("blinkR"); lidsUp = Index("lidsUp"); lidsDown = Index("lidsDown"); mouthClose = Index("mouthClose"); jawOpen = Index("jawOpen"); lipsShut = Index("lipsShut"); lowerLipUp = Index("lowerLipUp"); tongueShow = Index("tongueShow");
            eyeWideL = Index("eyeWideL"); eyeWideR = Index("eyeWideR"); smileL = Index("smileL"); smileR = Index("smileR");
            sneer = new int[] {Index("sneerL"), Index("sneerR")}; browInner = new int[] {Index("browInnerL"), Index("browInnerR")}; browOuter = new int[] {Index("browOuterL"), Index("browOuterR")};
            pos = Face.Positions.ToArray(); visible = new double[N]; light = new double[N]; Fill(visible, 0, visible.Length, 1); Fill(light, 0, light.Length, 1);
            eased = new double[S]; weights = new double[S]; cur = Face.Points.ToArray(); light0 = Lit();
            for (int i = 0; i < 12; i++) phase[i] = Between(0, 6.28);
            lifeNext = Between(0.8, 1.8); lifeShift = Between(1.5, 3);
            part = new byte[N];   // 1: lid shadow, 2: the clean eyeball under it
            for (int k = 0; k < 2; k++) {
                int[] g = Face.Groups[k == 0 ? "eyeR" : "eyeL"];
                Fill(part, g[0], g[0] + Face.Shadow[k], (byte) 1); Fill(part, g[0] + g[1] - Face.Under[k], g[0] + g[1], (byte) 2);
            }
            double[] r = Face.Balls[0], l = Face.Balls[1];
            middle = new double[] {(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35}; apart = (l[0] - r[0]) / 2000;
            flatX = new double[N]; flatY = new double[N]; Flatten();
            own = new double[N];
            for (int i = 0; i < N; i++) own[i] = Face.Colors[i * 3] * 0.3 + Face.Colors[i * 3 + 1] * 0.59 + Face.Colors[i * 3 + 2] * 0.11;
            double[] bright = new double[(Face.Groups["skin"][1] + 6) / 7];
            for (int i = 0; i < bright.Length; i++) bright[i] = own[i * 7];
            Array.Sort(bright);
            lift = Clamp(0.66 / Max(0.05, bright[(int) (bright.Length * 0.8)]), 0.85, 2.6);
            Rotation(0, 0, 0, turnedBy);
        }

        private int Index(string name) { return Face.Shapes.IndexOf(name); }
        internal static double Clamp(double v, double a, double b) { return Max(a, Min(b, v)); }
        internal static double Ramp(double t, double a, double b) { double k = Clamp((t - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); }
        private double Random() { seed = seed * 48271 % 2147483647; return seed / 2147483647.0; }
        private double Between(double a, double b) { return a + Random() * (b - a); }

        // ---- What you can tell it

        /// <summary>An expression: see Expressions. It stays until the next one, also while the face talks.</summary>
        public void Express(string name) {
            if (!Expressions.Contains(name)) throw new ArgumentException("Unknown expression \"" + name + "\". Try: " + string.Join(", ", Expressions));
            if (tour >= 0 || loop) Stop();
            Begin(name);
        }

        /// <summary>Shows what the face can do: "auto" goes through everything, "talk" repeats a sample speech.</summary>
        public void Demo(string name = "auto") {
            if (name != "auto" && name != "talk") throw new ArgumentException("Unknown demo \"" + name + "\". Try: auto, talk");
            Stop();
            if (name == "talk") Speech(); else { tour = 0; Perform(); }
        }

        private void Begin(string name) { expression = name; custom = null; since = 0; }
        private void Speech() { Begin("neutral"); line = Reader.Cues(Reader.Ipa(Face.Text, "en"), 1); lineAt = 0; loop = true; }
        private void Perform() { var t = Face.Tour[tour]; tourLeft = t.Seconds; Hush(); if (t.Name == "talk") Speech(); else Begin(t.Name); }

        /// <summary>Your own mix of shapes, such as smile 0.6 and browOuterL 1.</summary>
        public void Shape(IDictionary<string, double> mix) {
            Express("neutral"); custom = new double[S];
            foreach (var e in mix) {
                int i = Index(e.Key), l = Index(e.Key + "L"), r = Index(e.Key + "R");
                if (i < 0 && l < 0 && r < 0) throw new ArgumentException("Unknown shape \"" + e.Key + "\"");
                if (i >= 0) custom[i] += e.Value;
                else { if (l >= 0) custom[l] += e.Value; if (r >= 0) custom[r] += e.Value; }
            }
        }

        public void Blink() { Close("both", 0.05); }
        /// <summary>"left" or "right", as the person sees it.</summary>
        public void Wink(string side) { Close(side, 0.28); }
        private void Close(string side, double hold) { Lid l = new Lid(); l.side = side; l.hold = hold; lids.Add(l); }

        /// <summary>Turns the eyes: right and up, -1 to 1.</summary>
        public void Look(double x, double y) { spot = null; lookAt = new double[] {Clamp(x, -1.2, 1.2), Clamp(y, -1.2, 1.2)}; since = 0; }
        /// <summary>Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves.</summary>
        public void Follow(double x, double y) { lookAt = null; spot = new double[] {x, y}; }
        /// <summary>The eyes wander by themselves again, after Look() or Follow().</summary>
        public void LookAround() { if (lookAt != null) since = 0; lookAt = null; spot = null; }

        /// <summary>Holds one of the 22 mouth shapes, for live speech.</summary>
        public void Viseme(int id, double strength) {
            if (tour >= 0 || loop) Express("neutral");
            Hush(); since = 0; held = new double[S];
            var v = Face.Visemes[id];
            Add(held, v.Pose, strength * (v.To.Length > 0 ? 0.5 : 1)); Add(held, v.To, strength * 0.5);
        }
        /// <summary>Lets go of the mouth shape.</summary>
        public void ReleaseMouth() { held = null; }

        /// <summary>The number of a mouth shape from a name such as "PP" or a phonetic letter.</summary>
        public int VisemeOf(string name) {
            if (Face.Names.TryGetValue(name.ToLowerInvariant(), out var n)) return Json.Whole(n);
            if (Face.Ipa.TryGetValue(name, out var s)) return (int)s[0];
            throw new ArgumentException("Unknown viseme \"" + name + "\"");
        }

        /// <summary>Moves the lips with a voice: mouth shapes with their times in seconds, as speech synthesizers give them, in order.
        /// With a clock, a function that says how far your sound is in seconds, the lips follow it, wait for it, and pause and end with it.</summary>
        public void Speak(int[] visemes, double[] times, double length = 0, Func<double> clock = null) {
            Talk(Reader.Timed(visemes, times, length)); sound = clock;
        }
        /// <summary>The same with phonetic text: one letter, a whole word, or marks and pauses between them. Names such as "PP" work too.</summary>
        public void Speak(string[] sounds, double[] times, double length = 0, Func<double> clock = null) { Talk(Reader.Timed(sounds, times, length)); sound = clock; }

        /// <summary>Adds a language to Mime(), from the bytes of a .lang file. Returns its code.</summary>
        public string Learn(byte[] file) => Reader.Learn(file);
        public string Learn(string path) => Reader.Learn(System.IO.File.ReadAllBytes(path));
        /// <summary>The languages that Mime() can read now. English is always there.</summary>
        public IEnumerable<string> Languages => Reader.Languages;

        /// <summary>Moves the lips to a text. It makes no sound. The language is "en" or one from Learn(), or "ipa" for any language in the phonetic alphabet.
        /// If your voice doesn't tell the times that Speak() needs, the lips can still go along with it: pass its length in seconds, and a clock as for Speak().</summary>
        public void Mime(string text, string lang = "auto", double rate = 1, double length = 0, Func<double> clock = null) { Talk(Reader.Cues(lang == "ipa" ? text : Reader.Ipa(text, lang), rate).Fit(length)); sound = clock; }

        private void Talk(Reader.Line l) {
            if (tour >= 0 || loop) Express("neutral");
            Hush(); held = null; line = l; lineAt = heard = quiet = 0;
        }
        private void Hush() { line = null; sound = null; loop = false; }

        /// <summary>Ends the speech, a held mouth shape or a demo.</summary>
        public void Stop() { Hush(); held = null; tour = -1; }
        public bool Speaking => line != null;
        /// <summary>How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face.</summary>
        public double MouthOpen => Clamp(weights[jawOpen] - weights[mouthClose], 0, 1);
        /// <summary>How strong a shape is now, by the names that Shape() takes. Without L or R it is the average of both sides.</summary>
        public double Weight(string name) {
            int i = Index(name), l = Index(name + "L"), r = Index(name + "R");
            if (i < 0 && (l < 0 || r < 0)) throw new ArgumentException("Unknown shape \"" + name + "\"");
            return i >= 0 ? weights[i] : (weights[l] + weights[r]) / 2;
        }

        /// <summary>Turns the head: left and right, up and down, in radians.</summary>
        public void Turn(double yaw, double pitch, bool smoothly) {
            double[] to = {Clamp(yaw, -1.15, 1.15), Clamp(pitch, -0.7, 0.7)};
            touched = true; back = smoothly ? to : null; since = 0;
            if (!smoothly) { this.yaw = to[0]; this.pitch = to[1]; }
        }

        /// <summary>The dots arrive, leave or play in place: see Animations.</summary>
        public void Enter(string name) { Start(name, "enter", -1); }
        public void Exit(string name) { if (!Leaving()) Start(name, "exit", -1); }
        public void Animate(string name) {
            Face.Move m = Get(name);
            string way = m == null ? "fun" : m.Group;
            if (way != "enter" && Leaving()) Start("dissolve", "enter", 0.5);
            Start(name, way, -1);
        }

        private bool Leaving() { Act a = waiting != null ? waiting : act; return a != null ? a.way == "exit" : gone; }

        private void Start(string name, string way, double seconds) {
            Act a = new Act();
            a.move = Get(name);
            if (a.move == null) throw new ArgumentException("Unknown animation \"" + name + "\". Try: " + string.Join(", ", Animations));
            a.way = way; a.length = seconds >= 0 ? seconds : a.move.Seconds;
            if (act != null) { waiting = a; act.speed = Max(act.speed, (act.length - act.t) / 0.3); } else Run(a);
        }
        private void Run(Act a) { act = a; gone = a.way == "exit"; }

        // ---- One moment further

        /// <summary>Moves everything on by some seconds.</summary>
        public void Step(double dt) {
            if (act != null) {
                act.t += dt * act.speed; act.clock += dt;
                if (act.t >= act.length) { Act next = waiting; act = waiting = null; if (next != null) Run(next); }
            }
            if (Sway && !touched) {
                clock += dt;
                yaw += (Sin(clock * 0.55) * 0.5 - yaw) * Min(1, dt * 3); pitch += (Sin(clock * 0.37) * 0.1 - pitch) * Min(1, dt * 3);
            } else if (back != null) {
                double k = 1 - Exp(-dt * 5);
                yaw += (back[0] - yaw) * k; pitch += (back[1] - pitch) * k;
                if (Abs(back[0] - yaw) + Abs(back[1] - pitch) < 1e-3) back = null;
            }
            Behave(dt);
            Deform(1 - Exp(-dt * 45));
        }

        private static void Add(double[] to, double[] pairs, double k) { for (int i = 0; i < pairs.Length; i += 2) to[(int)pairs[i]] += pairs[i + 1] * k; }

        private double Half(int j) => Mid == null ? (Near[j] + Far[j]) / 2 : Mid[j];

        private int MouthAt(double t, double[] result) {   // neighbouring shapes blend, firm ones win
            double total = 0;
            int stress = 0;
            foreach (var c in line.List) {
                if (c.To < t - 0.16) continue;
                if (c.From > t + 0.16) break;
                var v = Face.Visemes[c.Id];
                double d = t < c.From ? c.From - t : t > c.To ? t - c.To : 0, w = v.Hold * Exp(-(d / 0.05) * (d / 0.05)), g = v.To.Length > 0 ? Clamp(((t - c.From) / Max(1e-9, c.To - c.From) - 0.3) / 0.5, 0, 1) : 0;
                Add(result, v.Pose, (1 - g) * c.Strength * w); Add(result, v.To, g * c.Strength * w);
                total += w;
                if (d == 0 && c.Stress > 0) stress = c.Stress;
            }
            if (total < 0.02) { Fill(result, 0, result.Length, 0); result[lipsShut] = 0.4; return 0; }
            for (int i = 0; i < S; i++) result[i] /= Max(total, 0.6);
            return stress;
        }

        private double Drift(int i) { return 0.55 * Sin(lifeT * 0.43 + phase[i]) + 0.3 * Sin(lifeT * 0.97 + phase[i + 4]) + 0.15 * Sin(lifeT * 2.2 + phase[i + 8]); }

        // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
        private bool Living(double dt, double strength, bool quiet, double[] target, double[] head) {
            lifeT += dt;
            bool blink = false;
            double nod = 0;
            if ((lifeShift -= dt) <= 0) {
                double[] to = {Between(-0.085, 0.085), Between(-0.045, 0.05), Between(-0.06, 0.06)};
                blink = Abs(to[0] - seat[0]) > 0.07 && Random() < 0.6;
                seat = to; lifeShift = Between(2.2, 6.5);
            }
            for (int i = 0; i < 3; i++) { speed[i] += ((seat[i] - at[i]) * 14 - speed[i] * 6.4) * dt; at[i] += speed[i] * dt; }
            double breath = Sin(lifeT * 1.55 + 0.35 * Sin(lifeT * 0.31));
            if ((lifeNext -= dt) <= 0) {
                double sum = 0;
                Face.Habit h = null;
                foreach (var x in Face.Habits) if (!(quiet && x.Rest)) { sum += x.Often; if (h == null) h = x; }
                double r = Random() * sum;
                foreach (var x in Face.Habits) if (!(quiet && x.Rest) && (r -= x.Often) <= 0) { h = x; break; }
                Small s = new Small();
                s.Hold = Between(h.From, h.To); s.rise = Between(0.14, 0.32); s.fall = Between(0.3, 0.7); s.size = Between(0.65, 1.2);
                s.Pose = h.Sided && Random() >= 0.5 ? h.Right : h.Left; s.nod = Between(-0.012, 0.018);
                running.Add(s);
                lifeNext = Between(0.7, 3.4);
                if (Random() < 0.2) lifeNext += 2;
            }
            for (int k = 0; k < 2; k++) { target[sneer[k]] += 0.05 * Max(0, breath) * strength; target[browInner[k]] += (0.05 + 0.05 * Drift(3)) * strength; target[browOuter[k]] += (0.05 + 0.05 * Drift(2)) * strength; }
            List<Small> still = new List<Small>();
            foreach (var h in running) {
                h.at += dt;
                double end = h.rise + h.Hold + h.fall, k = Ramp(h.at, 0, h.rise) * (1 - Ramp(h.at, h.rise + h.Hold, end)) * h.size;
                Add(target, h.Pose, k * strength); nod += h.nod * k;
                if (h.at < end) still.Add(h);
            }
            running = still;
            head[0] = (at[0] + 0.02 * Drift(0)) * strength; head[1] = (at[1] + 0.012 * Drift(1) + 0.007 * breath + nod) * strength; head[2] = (at[2] + 0.014 * Drift(2)) * strength;
            return blink;
        }

        // How far the line is: by its own time, or as far as its sound.
        private void Hear(double dt) {
            hearing = true;
            if (sound == null) lineAt += dt;
            else {
                double now = sound();
                if (!(now > 0)) now = 0;
                if (now != heard) {
                    if (now == 0) { Hush(); return; }   // back at the start: the sound has ended
                    heard = lineAt = now; quiet = 0;
                } else if (now > 0 && (quiet += dt) < 0.25) lineAt += dt;   // many players only tell their place now and then
                hearing = now > 0 && quiet < 0.25;   // waiting, paused or over: the mouth rests
                if (now > 0 && !hearing && (line.List.Count == 0 || now > line.List[line.List.Count - 1].From - 0.3)) { Hush(); return; }
            }
            if (lineAt >= line.Length) { if (loop) lineAt = 0; else Hush(); }
        }

        private void Behave(double dt) {
            since += dt;
            if (tour >= 0 && (tourLeft -= dt) <= 0) { tour = (tour + 1) % Face.Tour.Count; Perform(); }
            Face.Expression e = Face.Expressions[expression];
            bool moving = e.Moving && custom == null;
            double[] target = new double[S], turn = new double[3], look = null;
            if (custom != null) custom.CopyTo(target, 0);
            else {
                double[] v = Programs.Once(e, since);
                int n = e.Shapes.Length;
                int[] o = e.Out;
                for (int i = 0; i < n; i++) target[e.Shapes[i]] = v[o[i]];
                for (int i = 0; i < 3; i++) turn[i] = o[n + i] < 0 ? 0 : v[o[n + i]];
                if (o[n + 3] >= 0) look = new double[] {v[o[n + 3]], v[o[n + 4]]};
            }
            if (line != null) Hear(dt);
            bool talks = line != null && hearing, busy = talks || held != null || custom != null || expression != "neutral";
            double quick = moving ? 20 : 9;
            double[] said = held;
            int stress = 0;
            if (talks) { said = new double[S]; stress = MouthAt(lineAt + 0.02, said); }
            if (said != null) { for (int i = 0; i < S; i++) target[i] = target[i] * 0.6 + said[i]; quick = 55; }
            if (talks) {
                double s = lineAt, beat = stress == 2 ? 1 : 0;
                for (int k = 0; k < 2; k++) { target[browOuter[k]] += 0.05 + 0.25 * beat; target[browInner[k]] += 0.05 + 0.18 * beat; }
                turn[0] += 0.05 * Sin(s * 1.1) + 0.02 * Sin(s * 2.7); turn[1] += 0.035 * Sin(s * 2.1) + (stress > 0 ? 0.012 : 0); turn[2] += 0.03 * Sin(s * 0.8);
            }
            double[] drift = new double[3];
            if (Idle > 0) {
                double strength = Min(2, Idle) * (talks ? 0.7 : moving ? 0.4 : expression == "neutral" || custom != null ? 1 : 0.75);
                double[] extra = new double[S];
                bool blink = Living(dt, strength, busy, extra, drift);
                double tone = talks ? 1 : 1 + 0.07 * strength * Drift(1);
                for (int i = 0; i < S; i++) target[i] = target[i] * tone + extra[i];
                for (int i = 0; i < 3; i++) turn[i] += drift[i];
                if (blink && Blinks) { Blink(); nextBlink = Max(nextBlink, 1.2); }
            }
            if (Blinks && (nextBlink -= dt) <= 0) { Blink(); if (Random() < 0.15) nextBlink = 0.35; else nextBlink = 2 + Random() * 3.5; }
            double shutL = 0, shutR = 0, squeeze = 0;
            bool left = false;
            List<Lid> open = new List<Lid>();
            foreach (var l in lids) {
                l.at += dt;
                double c = 0.075, end = c + l.hold, v = l.at < c ? l.at / c : l.at < end ? 1 : 1 - (l.at - end) / 0.15;
                if (v <= 0 && l.at > end) continue;
                open.Add(l);
                double k = v * v * (3 - 2 * v);
                if (l.side != "left") shutR = Max(shutR, k); else left = true;
                if (l.side != "right") shutL = Max(shutL, k);
                if (l.side != "both") squeeze = Max(squeeze, k);
            }
            lids = open;
            if (Glances && (nextGlance -= dt) <= 0) {
                bool away = Random() < (talks ? 0.45 : 0.25);
                double side = Random() < 0.5 ? -1 : 1, x = Random(), y = Random();
                glance = away ? new double[] {side * (0.25 + x * 0.3), (y - 0.4) * 0.4} : new double[] {(x - 0.5) * 0.1, (y - 0.5) * 0.08};
                nextGlance = away ? 0.4 + Random() * 0.8 : 0.7 + Random() * 2.4;
            }
            if (talks) look = null;
            double wx = Glances ? glance[0] : 0, wy = Glances ? glance[1] : 0;
            bool rolling = expression == "eyeroll" && look != null && Hypot(look[0], look[1]) > 0.02;
            double[] goal = spot != null && !rolling ? EyesTo() : null;   // eyes (2), how much they meet, body (2)
            double gx = goal != null ? goal[0] + wx * 0.06 : lookAt != null ? lookAt[0] : look != null ? look[0] + wx * 0.15 : wx, gy = goal != null ? goal[1] + wy * 0.06 : lookAt != null ? lookAt[1] : look != null ? look[1] + wy * 0.15 : wy;
            for (int i = 0; i < 2; i++) swayed[i] += (drift[i] - swayed[i]) * (1 - Exp(-dt * 5));
            if (goal == null && lookAt == null) { gx -= swayed[0] / LOOK_X; gy += swayed[1] / LOOK_Y; }
            if (goal != null) { turn[0] += Clamp(goal[3] * 0.3, -0.4, 0.4); turn[1] -= Clamp(goal[4] * 0.3, -0.3, 0.3); }
            eyes[2] += ((goal != null ? goal[2] : 0) - eyes[2]) * (1 - Exp(-dt * 12));
            double jump = 1 - Exp(-dt * (expression == "eyeroll" || expression == "bored" ? 16 : 32));
            eyes[0] += (gx - eyes[0]) * jump; eyes[1] += (gy - eyes[1]) * jump;
            if (squeeze > 0) target[left ? smileL : smileR] += 0.4 * squeeze;
            target[lidsUp] = Max(0, eyes[1]) * 0.9; target[lidsDown] = Max(0, -eyes[1]) * (goal != null ? 0.42 : 0.9);
            double ease = 1 - Exp(-dt * quick), soft = 1 - Exp(-dt * 9);
            double[] w = weights;
            for (int i = 0; i < S; i++) {
                bool lid = i == blinkL || i == blinkR;
                eased[i] += (target[i] - eased[i]) * (i == lidsUp || i == lidsDown ? jump : Face.Mouth[i] == 1 || lid && moving ? ease : soft);
                w[i] = lid ? Max(eased[i], i == blinkL ? shutL : shutR) : eased[i];
            }
            w[mouthClose] = w[jawOpen] * Clamp(Max(w[lipsShut], w[lowerLipUp]), 0, 1);   // lips that have to meet do so whatever the jaw is doing
            w[eyeWideL] *= 1 - shutL; w[eyeWideR] *= 1 - shutR; w[lidsUp] *= 1 - Max(shutL, shutR); w[lidsDown] *= 1 - Max(Max(w[blinkL], w[blinkR]), 0);
            for (int i = 0; i < 3; i++) head[i] += (turn[i] - head[i]) * (1 - Exp(-dt * (moving && since > 0.5 ? 14 : 5)));
        }

        private static double Soft(double v, double m) { double k = Abs(v / m); return Sign(v) * (k < 0.7 ? k : 0.7 + 0.4 * Tanh((k - 0.7) / 0.4)); }

        private double[] EyesTo() {
            double fit = Min(1, aspect / 0.98), z = 1.5, s = (CAMERA - z) / (CAMERA * Zoom * 0.76 * fit);
            double[] goal = {spot[0] * aspect * s, spot[1] * s, z}, p = middle, R = new double[9], a = new double[4];
            for (int k = 0; k < 2; k++) {
                if (k == 0) Rotation(yaw + head[0], pitch + head[1], head[2], R); else Rotation(yaw, pitch, 0, R);
                double[] d = new double[3], v = new double[3];
                for (int i = 0; i < 3; i++) d[i] = goal[i] - (R[i] * p[0] + R[3 + i] * p[1] + R[6 + i] * p[2]);
                for (int i = 0; i < 3; i++) v[i] = R[i * 3] * d[0] + R[i * 3 + 1] * d[1] + R[i * 3 + 2] * d[2];
                a[k * 2] = Atan2(v[0], Max(0.05, v[2])); a[k * 2 + 1] = Atan2(v[1], Hypot(v[0], Max(0.05, v[2])));
            }
            double Far = Sqrt((goal[0] - p[0]) * (goal[0] - p[0]) + (goal[1] - p[1]) * (goal[1] - p[1]) + (z - p[2]) * (z - p[2]));
            return new double[] {Soft(a[0], LOOK_X), Soft(a[1], LOOK_Y), 0.3 * Atan2(apart, Far) / LOOK_X, a[2], a[3]};
        }

        // Column by column: tilt, then turn, then nod.
        private static void Rotation(double yaw, double pitch, double roll, double[] R) {
            double cy = Cos(yaw), sy = Sin(yaw), cp = Cos(pitch), sp = Sin(pitch), cr = Cos(roll), sr = Sin(roll);
            R[0] = cy * cr; R[1] = sp * sy * cr + cp * sr; R[2] = -cp * sy * cr + sp * sr;
            R[3] = -cy * sr; R[4] = -sp * sy * sr + cp * cr; R[5] = cp * sy * sr + sp * cr;
            R[6] = sy; R[7] = -sp * cy; R[8] = cp * cy;
        }

        // ---- The mesh moves, the dots follow

        private double[] Lit() {   // light on each control point
            double[] c = cur, n = new double[c.Length], result = new double[c.Length / 3];
            int[] T = Face.Triangles;
            for (int t = 0; t < T.Length; t += 3) {
                int a = T[t] * 3, b = T[t + 1] * 3, d = T[t + 2] * 3;
                double ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2];
                double x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
                if (z < 0) { x = -x; y = -y; z = -z; }
                n[a] += x; n[a + 1] += y; n[a + 2] += z; n[b] += x; n[b + 1] += y; n[b + 2] += z; n[d] += x; n[d + 1] += y; n[d + 2] += z;
            }
            for (int i = 0; i < result.Length; i++) {
                double x = n[i * 3], y = n[i * 3 + 1], z = n[i * 3 + 2], l = Sqrt(x * x + y * y + z * z);
                result[i] = (x * -0.42 + y * 0.5 + z * 0.76) / (l == 0 ? 1 : l);
            }
            return result;
        }

        private void Deform(double k) {
            double[] rest = Face.Points, c = cur, w = weights, B = Face.Bind, P = Face.Positions, R = turnedBy;
            int[] T = Face.Triangles;
            rest.CopyTo(c, 0);
            for (int s = 0; s < S; s++) if (Abs(w[s]) >= 0.002) {
                double[] m = Face.Pull[s];
                double v = w[s] / 1000;
                for (int i = 0; i < m.Length; i += 4) { int p = (int)m[i] * 3; c[p] += m[i + 1] * v; c[p + 1] += m[i + 2] * v; c[p + 2] += m[i + 3] * v; }
            }
            double[] now = Lit();
            for (int i = 0; i < N; i++) {
                int t = (int)B[i * 3] * 3, a = T[t], b = T[t + 1], d = T[t + 2];
                double v = B[i * 3 + 1] / 100, q = B[i * 3 + 2] / 100, u = 1 - v - q;
                for (int j = 0; j < 3; j++) pos[i * 3 + j] = P[i * 3 + j] + u * (c[a * 3 + j] - rest[a * 3 + j]) + v * (c[b * 3 + j] - rest[b * 3 + j]) + q * (c[d * 3 + j] - rest[d * 3 + j]);
                light[i] = Clamp(1 + 1.1 * (u * (now[a] - light0[a]) + v * (now[b] - light0[b]) + q * (now[d] - light0[d])), 0.5, 1.35);
            }
            TurnEye(0, eyes[0] + eyes[2]); TurnEye(1, eyes[0] - eyes[2]);
            for (int s = 0; s < 2; s++) {
                int[] g = Face.Groups[s == 0 ? "lidR" : "lidL"];
                Fill(visible, g[0], g[0] + g[1], Clamp((w[s == 0 ? blinkR : blinkL] + 0.7 * w[lidsDown] - 0.15) / 0.5, 0, 1));
            }
            // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
            Rotation(yaw + head[0], pitch + head[1], head[2], R);
            double turned = Clamp((Hypot(eyes[0], eyes[1]) - 0.1) / 0.15, 0, 1);
            // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
            int[] tongue = Face.Tongue, skin = Face.Groups["skin"], lips = Face.Contours["mouth"];
            double shows = tongue != null && tongueShow >= 0 && w[tongueShow] > 0.01 ? w[tongueShow] : 0;
            int low = lips[0];
            foreach (int p in lips) if (c[p * 3 + 1] < c[low * 3 + 1]) low = p;
            double front = c[low * 3 + 2];
            foreach (var name in new[] { "eyeR", "eyeL", "mouth" }) {
                int[] ring = Face.Contours[name], g = Face.Groups[name];
                int m = ring.Length;
                double[] X = new double[m], Y = new double[m], xy = new double[2];
                for (int i = 0; i < m; i++) { Seen(c, ring[i] * 3, xy); X[i] = xy[0]; Y[i] = xy[1]; }
                for (int i = g[0]; i < g[0] + g[1]; i++) {
                    Seen(pos, i * 3, xy);
                    bool inside = false;
                    for (int a = 0, b = m - 1; a < m; b = a++) if ((Y[a] > xy[1]) != (Y[b] > xy[1]) && xy[0] < (X[b] - X[a]) * (xy[1] - Y[a]) / (Y[b] - Y[a]) + X[a]) inside = !inside;
                    double show = inside ? part[i] == 1 ? 1 - turned : part[i] == 2 ? turned : 1 : 0;
                    if (tongue != null && B[i * 3] >= tongue[0]) show = inside || pos[i * 3 + 2] > front ? Min(1, shows) : 0;
                    visible[i] += (show - visible[i]) * k;
                }
            }
            if (shows > 0) Cover(k, front, skin); else if (covered) Fill(visible, skin[0], skin[0] + skin[1], 1);
            covered = shows > 0;
        }

        private void Cover(double k, double front, int[] skin) {   // hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
            int first = Face.Tongue[0], n = Face.Tongue[1];
            var parts = new double[n][];   // for each corner x, y, depth, and how far it is in front of the face; then the size
            var xy = new double[2];
            for (int t = 0; t < n; t++) {
                double[] q = parts[t] = new double[13];
                for (int j = 0; j < 3; j++) { int p = Face.Triangles[(first + t) * 3 + j] * 3; Seen(cur, p, xy); q[j * 4] = xy[0]; q[j * 4 + 1] = xy[1]; q[j * 4 + 2] = Depth(cur, p); q[j * 4 + 3] = cur[p + 2]; }
                q[12] = (q[4] - q[0]) * (q[9] - q[1]) - (q[8] - q[0]) * (q[5] - q[1]);
            }
            for (int i = skin[0]; i < skin[0] + skin[1]; i++) {
                Seen(pos, i * 3, xy);
                double z = Depth(pos, i * 3), shown = 1;
                foreach (double[] q in parts) {
                    if (Abs(q[12]) <= 1e-9) continue;
                    double x = xy[0] - q[0], y = xy[1] - q[1], v = (x * (q[9] - q[1]) - (q[8] - q[0]) * y) / q[12], u = ((q[4] - q[0]) * y - x * (q[5] - q[1])) / q[12];
                    if (v >= -0.25 && u >= -0.25 && v + u <= 1.25 && z < q[2] + v * (q[6] - q[2]) + u * (q[10] - q[2]) && q[3] + v * (q[7] - q[3]) + u * (q[11] - q[3]) > front) { shown = 0; break; }
                }
                visible[i] += (shown - visible[i]) * k;
            }
        }

        private double Depth(double[] a, int i) { return turnedBy[2] * a[i] + turnedBy[5] * a[i + 1] + turnedBy[8] * a[i + 2]; }

        private void Seen(double[] a, int i, double[] result) {
            double[] R = turnedBy;
            double s = CAMERA / (CAMERA - (R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2]));
            result[0] = (R[0] * a[i] + R[3] * a[i + 1] + R[6] * a[i + 2]) * s; result[1] = (R[1] * a[i] + R[4] * a[i + 1] + R[7] * a[i + 2]) * s;
        }

        private void TurnEye(int side, double x0) {   // every eyeball dot sits on a ball that turns behind the lids
            int[] g = Face.Groups[side == 0 ? "eyeR" : "eyeL"];
            double[] ball = Face.Balls[side], P = Face.Positions;
            double bx = ball[0] / 1000, by = ball[1] / 1000, r = ball[2] / 1000, a = x0 * LOOK_X, b = eyes[1] * LOOK_Y, ca = Cos(a), sa = Sin(a), cb = Cos(b), sb = Sin(b);
            for (int i = g[0] * 3; i < (g[0] + g[1]) * 3; i += 3) {
                double x = (P[i] - bx) / r, y = (P[i + 1] - by) / r, z = Sqrt(Max(0, 1 - x * x - y * y)), y1 = y * cb + z * sb, z1 = z * cb - y * sb;
                pos[i] = P[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = P[i + 1] + r * (y1 - y); pos[i + 2] = P[i + 2] + r * (z1 * ca - x * sa - z);
            }
        }

        // For some Animations: the face pulled result to a flat square.
        private void Flatten() {
            double[] P = Face.Positions, lo = new double[48], hi = new double[48];
            double low = 1e9, high = -1e9;
            for (int i = 0; i < N; i++) { low = Min(low, P[i * 3 + 1]); high = Max(high, P[i * 3 + 1]); }
            for (int i = 0; i < N; i++) { int r = Min(47, (int) ((P[i * 3 + 1] - low) / (high - low) * 48)); lo[r] = Min(lo[r], P[i * 3]); hi[r] = Max(hi[r], P[i * 3]); }
            for (int i = 0; i < N; i++) {
                double y = (P[i * 3 + 1] - low) / (high - low), f = Clamp(y * 48 - 0.5, 0, 48 - 1.001);
                int r = (int)f;
                double a = lo[r] + (lo[r + 1] - lo[r]) * (f - r), b = hi[r] + (hi[r + 1] - hi[r]) * (f - r);
                flatX[i] = Clamp((P[i * 3] - a) / Max(0.05, b - a) * 2 - 1, -1, 1); flatY[i] = y * 2 - 1;
            }
        }

        // ---- The picture

        /// <summary>Works result the dots for a picture of this size and returns how many there are. Read them with Dot().</summary>
        public int Dots(int width, int height) {
            aspect = (double) width / height;
            if (gone && act == null) return 0;
            double[] R = turnedBy, C = Face.Colors, F = Face.Normals;
            double fit = Min(1, aspect / 0.98), tall = 1 / (0.76 * Zoom * fit), px = 0.92 * fit * Zoom * height * DotSize, scale = 0.76 * fit * Zoom;
            int dye = Mode == "photo" ? 0 : Mode == "depth" ? 2 : 1, n = 0;
            Face.Move m = act == null ? null : act.move;
            double[][] s = slots;
            if (m != null) {
                double k = act.length > 0 ? Min(1, act.t / act.length) : 1;
                double[] v = Programs.Once(m, act.way == "enter" ? 1 - k : k, act.clock, tall * aspect, tall);
                if (s.Length < m.Slots) { s = slots = Grow(s, m.Slots); for (int i = 0; i < s.Length; i++) if (s[i] == null) s[i] = new double[N]; }
                for (int i = 0; i < N; i++) {
                    double x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2];
                    s[6][i] = x; s[7][i] = y;
                    if (m.View) { double t = x, u = y, q = a, r = b; x = R[0] * t + R[3] * u + R[6] * z; y = R[1] * t + R[4] * u + R[7] * z; z = R[2] * t + R[5] * u + R[8] * z; a = R[0] * q + R[3] * r + R[6] * c; b = R[1] * q + R[4] * r + R[7] * c; c = R[2] * q + R[5] * r + R[8] * c; }
                    s[0][i] = x; s[1][i] = y; s[2][i] = z; s[3][i] = a; s[4][i] = b; s[5][i] = c;
                    s[8][i] = i * 0.61803398875 % 1; s[9][i] = i * 0.7548776662 % 1; s[10][i] = i * 0.5698402910 % 1; s[11][i] = flatX[i]; s[12][i] = flatY[i];
                }
                Programs.Each(m, v, s, N);
            }
            if (dots.Length < N * PER_DOT) { dots = new double[N * PER_DOT]; order = new long[N]; }
            double[] g = new double[15], rgb = new double[3];
            for (int i = 0; i < N; i++) {
                double alive = visible[i];
                if (alive < 0.05) continue;
                double x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2], deep = z, fade = 1, glow = 0, grow = 1, loose = 0, dyed = 0, even = 0;
                if (m != null) {
                    for (int j = 0; j < 15; j++) g[j] = m.Out[j] >= 0 ? s[m.Out[j]][i] : j < 6 ? s[j][i] : j == 6 || j == 8 || j > 11 ? 1 : 0;
                    x = g[0]; y = g[1]; z = g[2]; a = g[3]; b = g[4]; c = g[5]; fade = g[6]; glow = g[7]; grow = g[8]; loose = g[9]; dyed = g[10]; even = g[11];
                }
                if (m == null || !m.View) { double t = x, u = y, q = a, r = b; x = R[0] * t + R[3] * u + R[6] * z; y = R[1] * t + R[4] * u + R[7] * z; z = R[2] * t + R[5] * u + R[8] * z; a = R[0] * q + R[3] * r + R[6] * c; b = R[1] * q + R[4] * r + R[7] * c; c = R[2] * q + R[5] * r + R[8] * c; }
                double w = CAMERA - z;
                if (w < 0.1) continue;
                double close = CAMERA / w, lum = Min(1, own[i] * lift) * (1 - even) + 0.72 * even, facing = (c * w - a * x - b * y) / Sqrt(x * x + y * y + w * w) * (1 - loose) + loose;
                double alpha = Clamp(fade, 0, 1) * Ramp(facing, -0.12, 0.12) * Ramp(alive, 0, 0.6);
                if (alpha < 0.12) continue;
                double bright = (0.72 + 0.28 * Ramp(facing, 0, 0.8)) * light[i] * (1 + glow), D = dye == 2 ? Ramp(deep, -0.75, 0.8) : 0;
                for (int j = 0; j < 3; j++) {
                    double q = dye == 0 ? Pow(C[i * 3 + j], 0.96) * 1.12 + 0.035 : dye == 1 ? Mono[j] * (0.16 + 1.05 * lum) : (D < 0.5 ? Far[j] + (Half(j) - Far[j]) * D * 2 : Half(j) + (Near[j] - Half(j)) * (D * 2 - 1)) * (0.5 + 0.75 * lum);
                    if (dyed != 0) q += (g[12 + j] * (0.3 + 0.85 * lum) - q) * dyed;
                    rgb[j] = Clamp(q * bright, 0, 1);
                }
                int o = n * PER_DOT;
                dots[o] = (x * close * scale / aspect + 1) * width / 2; dots[o + 1] = (1 - y * close * scale) * height / 2;
                dots[o + 2] = Max(1, px * close * grow * Face.Sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive));
                dots[o + 3] = rgb[0]; dots[o + 4] = rgb[1]; dots[o + 5] = rgb[2]; dots[o + 6] = alpha; dots[o + 7] = z;
                order[n] = (long) ((z + 100) * 1e6) << 24 | (uint)n; n++;   // those at the back come first
            }
            Array.Sort(order, 0, n);
            return n;
        }

        /// <summary>One dot of the last Dots() call: 0 x, 1 y, 2 size in pixels, 3 red, 4 green, 5 blue, 6 opacity from 0 to 1. The dots at the back come first.</summary>
        public double Dot(int number, int what) { return dots[(int) (order[number] & 0xffffff) * PER_DOT + what]; }

        /// <summary>Draws the face into a picture of width x height pixels, each 0xAARRGGBB with the colours already multiplied by the opacity.</summary>
        public void Paint(int width, int height, int[] pixels) {
            int n = Dots(width, height);
            double[] g = Background;
            Fill(pixels, 0, width * height, g == null ? 0 : -16777216 | (int)Round(g[0] * 255) << 16 | (int)Round(g[1] * 255) << 8 | (int)Round(g[2] * 255));
            for (int k = 0; k < n; k++) {
                int o = (int) (order[k] & 0xffffff) * PER_DOT;
                double x = dots[o], y = dots[o + 1], half = dots[o + 2] / 2, r = dots[o + 3] * 255, gr = dots[o + 4] * 255, b = dots[o + 5] * 255, alpha = dots[o + 6];
                int x0 = Max(0, (int)Floor(x - half)), x1 = Min(width - 1, (int)Ceiling(x + half)), y0 = Max(0, (int)Floor(y - half)), y1 = Min(height - 1, (int)Ceiling(y + half));
                for (int v = y0; v <= y1; v++) for (int u = x0; u <= x1; u++) {
                    double dx = (u + 0.5 - x) / half, dy = (v + 0.5 - y) / half, d = dx * dx + dy * dy;
                    if (d >= 1) continue;
                    double a = d < 0.6084 ? alpha : alpha * (1 - Ramp(Sqrt(d), 0.78, 1)), rest = 1 - a;
                    int i = v * width + u, p = pixels[i];
                    pixels[i] = (int) (255 * a + (p >> 24 & 255) * rest + 0.5) << 24 | (int) (r * a + (p >> 16 & 255) * rest + 0.5) << 16 | (int) (gr * a + (p >> 8 & 255) * rest + 0.5) << 8 | (int) (b * a + (p & 255) * rest + 0.5);
                }
            }
        }

        private static double Hypot(double a, double b) => Sqrt(a * a + b * b);
        private static void Fill<T>(T[] a, int from, int to, T value) => Array.Fill(a, value, from, to - from);
        private double[][] Grow(double[][] s, int n) { Array.Resize(ref s, n); return s; }
        private Face.Move Get(string name) => Face.Moves.TryGetValue(name, out var m) ? m : null;
    }
}
