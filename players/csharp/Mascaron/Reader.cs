using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Mascaron
{
    /// <summary>Text to sounds, and sounds to mouth shapes.</summary>
    public sealed class Reader
    {
        private const RegexOptions Plain = RegexOptions.CultureInvariant;
        private readonly Face f;
        private readonly List<Language> languages = new List<Language>();

        internal struct Cue { public int Id, Stress; public double Strength, From, To; }
        internal sealed class Line
        {
            public readonly List<Cue> List = new List<Cue>(); public double Length;
            public bool Stress, Fresh = true;   // what the next piece has to know

            public Line One(int id) { List.Clear(); List.Add(new Cue { Id = id, Strength = 1, To = 1 }); return this; }
            public Cue Last => List[List.Count - 1];
            /// <summary>Without the pause at the end.</summary>
            public void Trim() { while (List.Count > 0 && Last.Id == 0) List.RemoveAt(List.Count - 1); }
            /// <summary>Makes the line last as long as its voice.</summary>
            public Line Fit(double seconds)
            {
                if (!(seconds > 0)) return this;
                Trim();
                double k = List.Count == 0 ? 1 : seconds / Last.To;
                for (int i = 0; i < List.Count; i++) { Cue c = List[i]; c.From *= k; c.To *= k; List[i] = c; }
                Length = seconds + 0.18;
                return this;
            }
        }

        // Kokoro has letters of its own for some sounds
        private static readonly string[,] Kokoro = { { "A", "eɪ" }, { "I", "aɪ" }, { "O", "oʊ" }, { "W", "aʊ" }, { "Y", "ɔɪ" }, { "Q", "əʊ" }, { "ᵊ", "ə" }, { "ᵻ", "ɪ" } };

        internal Reader(Face face) { f = face; foreach (object d in f.Reading.Values) Add(new Language(Json.Map(d))); }

        internal IEnumerable<string> Languages => languages.Select(l => l.Code);
        private Language Find(string code) => languages.Find(l => l.Code == code);
        private string Add(Language l) { int i = languages.FindIndex(x => x.Code == l.Code); if (i < 0) languages.Add(l); else languages[i] = l; return l.Code; }

        /// <summary>Adds a language from the bytes of a .lang file.</summary>
        internal string Learn(byte[] b) => Add(new Language(Json.Map(Json.Parse(Encoding.UTF8.GetString(Face.Unpack(b, "MASL", ".lang"))))));

        /// <summary>The loaded language that fits a text best.</summary>
        private Language Guess(string text)
        {
            Language best = Find("en"); int most = -1;
            foreach (var l in languages)
            {
                string t = l.Tidy(text); int score = 0;
                for (int i = 0; i < t.Length; i++)
                {
                    int from = i;
                    for (; i < t.Length && l.Rules.ContainsKey(t[i]); i++) score += t[i] < 128 ? 1 : 4;
                    if (l.Common.Contains(t.Substring(from, i - from))) score += 4 * (i - from);
                }
                if (score > most) { best = l; most = score; }
            }
            return best;
        }

        private static bool Latin(Language en, char c) { string x = en.Tidy(c.ToString()); return x.Length == 1 && en.Rules.ContainsKey(x[0]); }

        /// <summary>Text to sounds, written in the phonetic alphabet.</summary>
        public string Ipa(string text, string lang = "auto")
        {
            Language own = lang == null || lang == "auto" ? Guess(text) : Find(lang), en = Find("en");
            if (own == null) throw new ArgumentException("The language \"" + lang + "\" isn't loaded. Load " + lang + ".lang with Learn(), or pass phonetic text with the language \"ipa\"");
            var o = new StringBuilder(); bool strange = false, said = false;
            text = own.Plain(text);
            for (int i = 0; i < text.Length;)
            {
                int j = i; char c = text[i]; string word = "";
                while (j < text.Length && own.Rules.ContainsKey(text[j])) j++;
                if (j > i) word = own.Word(text.Substring(i, j - i));
                else if (".!?…,;:–—".IndexOf(c) >= 0) o.Append(".!?…".IndexOf(c) >= 0 ? '.' : ',');
                else if (Latin(en, c))   // a word in Latin letters, in a language that has others
                {
                    while (j < text.Length && !own.Rules.ContainsKey(text[j]) && Latin(en, text[j])) j++;
                    word = en.Word(en.Tidy(text.Substring(i, j - i)));
                }
                else if (c >= 0x370 && c < 0x2000 || c >= 0x3040 && c < 0xd800) strange = true;
                if (word.Length > 0) { o.Append(o.Length > 0 ? " " : "").Append(word); said = true; }
                i = Math.Max(j, i + 1);
            }
            if (strange && !said) throw new ArgumentException(own.Name + " can't be read in this alphabet. Choose another language, or pass phonetic text with the language \"ipa\"");
            return o.ToString();
        }

        /// <summary>Sounds to mouth shapes in time. It can go on from the piece before.</summary>
        internal Line Cues(string ipa, double rate, Line before = null)
        {
            for (int k = 0; k < Kokoro.GetLength(0); k++) ipa = ipa.Replace(Kokoro[k, 0], Kokoro[k, 1]);
            string s = Regex.Replace(ipa.Normalize(NormalizationForm.FormD).Replace("c\u0327", "ç"), "[\u0361\u035c]", "", Plain);
            var o = new Line(); double t = 0; bool stress = before != null && before.Stress, fresh = before == null || before.Fresh;
            for (int i = 0; i < s.Length;)
            {
                string key = s.Substring(i, 1);
                for (int k = 3; k > 1; k--) if (i + k <= s.Length && f.Ipa.ContainsKey(s.Substring(i, k))) { key = s.Substring(i, k); break; }
                i += key.Length;
                var c = new Cue { Strength = 1 }; double secs;
                if (f.Ipa.TryGetValue(key, out var hit))
                {
                    bool strong = stress && hit[0] >= 1 && hit[0] <= 11 && "jwɥ".IndexOf(key, StringComparison.Ordinal) < 0;
                    c.Id = (int)hit[0]; c.Strength = hit[1] * (strong ? 1.12 : 1); secs = hit[2] * (i < s.Length && s[i] == 'ː' ? 1.45 : 1) * (strong ? 1.2 : 1); c.Stress = strong ? (fresh ? 2 : 1) : 0;
                    if (strong) stress = fresh = false;
                }
                else if (key == "ˈ" || key == "'") { stress = true; continue; }
                else if (key == "." && i < s.Length && f.Ipa.ContainsKey(s.Substring(i, 1))) continue;   // it only parts syllables
                else if (".!?…‖".IndexOf(key[0]) >= 0) { secs = 0.5; fresh = true; }
                else if (",;:|–—".IndexOf(key[0]) >= 0) { c.Strength = 0.8; secs = 0.26; fresh = true; }
                else continue;
                c.From = t; c.To = t += secs / rate; o.List.Add(c);
            }
            o.Length = t + 0.18; o.Stress = stress; o.Fresh = fresh;
            return o;
        }

        /// <summary>One sound with a time: the name of a mouth shape, or phonetic text of any length. The line is empty for marks alone, such as a stress.</summary>
        private Line Piece(string text, Line before)
        {
            if (f.Names.TryGetValue(text.ToLowerInvariant(), out var known)) return new Line { Stress = before.Stress, Fresh = before.Fresh }.One(Json.Whole(known));
            Line l = Cues(text, 1, before);
            bool pause = l.List.Count > 0 || text.Trim().Length == 0;
            l.Trim();
            return l.List.Count == 0 && pause ? l.One(0) : l;
        }

        /// <summary>Sounds with their times to mouth shapes in time.</summary>
        internal Line Timed(string[] sounds, double[] times, double length)
        {
            var parts = new List<Line>(); var before = new Line();
            foreach (string s in sounds) parts.Add(before = Piece(s, before));
            return Timed(parts, times, length);
        }
        internal Line Timed(int[] visemes, double[] times, double length)
        {
            var parts = new List<Line>();
            foreach (int v in visemes) parts.Add(v >= 0 && v < f.Visemes.Count ? new Line().One(v) : throw new ArgumentException("Unknown viseme " + v));
            return Timed(parts, times, length);
        }
        private static Line Timed(List<Line> parts, double[] times, double length)
        {
            var o = new Line();
            for (int i = 0; i < parts.Count; i++)
            {
                Line p = parts[i];
                if (p.List.Count == 0) continue;
                int n = i + 1;
                while (n < parts.Count && parts[n].List.Count == 0) n++;
                bool many = p.List.Count > 1;
                double at = times[i], own = p.Last.To, end = n < parts.Count ? times[n] : Math.Max(length, at + (many ? own : 0.14));
                if (many || p.Last.Id != 0) end = Math.Min(end, at + (many ? 1.5 * own : 0.45));   // a shape never lingers: after a long gap the mouth relaxes
                foreach (Cue x in p.List) { Cue c = x; c.From = at + x.From / own * (end - at); c.To = at + x.To / own * (end - at); o.List.Add(c); }
            }
            o.Length = Math.Max(length, (o.List.Count == 0 ? 0 : o.Last.To) + 0.18);
            return o;
        }
    }
}
