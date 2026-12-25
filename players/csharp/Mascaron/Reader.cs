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
        internal sealed class Line { public readonly List<Cue> List = new List<Cue>(); public double Length; }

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

        internal Line Cues(string ipa, double rate)
        {
            string s = Regex.Replace(ipa.Normalize(NormalizationForm.FormD).Replace("c\u0327", "ç"), "[\u0361\u035c]", "", Plain);
            var o = new Line(); double t = 0; bool stress = false, fresh = true;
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
                else if (".!?…‖".IndexOf(key[0]) >= 0) { secs = 0.5; fresh = true; }
                else if (",;:|–—".IndexOf(key[0]) >= 0) { c.Strength = 0.8; secs = 0.26; fresh = true; }
                else continue;
                c.From = t; c.To = t += secs / rate; o.List.Add(c);
            }
            o.Length = t + 0.18;
            return o;
        }
    }
}
