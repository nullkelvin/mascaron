using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Mascaron
{
    /// <summary>How a language is read aloud: the content of a .lang file, see spec/lang-format.md.</summary>
    public sealed class Language
    {
        private const string Vowels = "aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ";
        private const RegexOptions Same = RegexOptions.CultureInvariant;
        public string Code { get; }
        public string Name { get; }
        internal readonly HashSet<string> Common;
        internal readonly Dictionary<char, string[][]> Rules = new Dictionary<char, string[][]>();   // for every letter: left, right, sounds
        private readonly Dictionary<string, object> swap, numbers;
        private readonly Dictionary<char, char> kinds = new Dictionary<char, char>();
        private readonly Dictionary<string, string> words = new Dictionary<string, string>(StringComparer.Ordinal);
        private readonly bool solid;
        private readonly string gap;
        private readonly int accent, longest;

        internal Language(Dictionary<string, object> d)
        {
            Code = (string)d["code"]; Name = (string)d["name"]; swap = Json.Map(d["swap"]); numbers = Json.Map(d["numbers"]);
            solid = (bool)d["solid"]; gap = solid || (bool)d["glued"] ? "" : " "; accent = (int)(double)d["accent"];
            Common = new HashSet<string>(((string)d["common"]).Split(' '), StringComparer.Ordinal);
            foreach (var e in Json.Map(d["kinds"])) foreach (char c in (string)e.Value) kinds[c] = e.Key[0];
            foreach (var e in Json.Map(d["rules"])) Rules[e.Key[0]] = ((string)e.Value).Split('|').Select(r => r.Split('_', '=')).ToArray();
            foreach (string x in ((string)d["words"]).Split(' ')) { int i = x.IndexOf(':'); if (i > 0) { words[x.Substring(0, i)] = x.Substring(i + 1); longest = Math.Max(longest, i); } }
        }

        /// <summary>Capitals, marks and signs become the letters that the rules know.</summary>
        internal string Tidy(string text)
        {
            var o = new StringBuilder();
            for (int i = 0; i < text.Length;)
            {
                int n = Math.Min(3, text.Length - i);
                object to = null;
                while (n > 0 && !swap.TryGetValue(text.Substring(i, n), out to)) n--;
                if (n > 0) o.Append((string)to); else o.Append(text[i]);
                i += Math.Max(n, 1);
            }
            return o.ToString();
        }

        private string Small(long n) => (string)Json.List(numbers["small"])[(int)n];

        private string Number(string s)
        {
            if (s.Length > 12 || s.Length > 1 && s[0] == '0') return string.Join(" ", s.Select(c => Small(c - '0')));
            long n = long.Parse(s, CultureInfo.InvariantCulture), e = n % 100;
            if (numbers["years"] != null && n >= 1100 && n < 2100 && n % 1000 >= 100)
            {
                var years = Json.List(numbers["years"]);
                return Small(n / 100) + " " + (e == 0 ? years[1] : (e < 10 ? years[0] + " " : "") + Small(e));
            }
            return Say(n);
        }

        private string Say(long n)
        {
            if (n < 100) return Small(n);
            if (n < 1000)
            {
                var h = ((string)Json.List(numbers["hundreds"])[(int)(n / 100) - 1]).Split('/');
                return n % 100 == 0 ? h[0] : h[h.Length - 1] + numbers["joiner"] + Small(n % 100);
            }
            foreach (object x in Json.List(numbers["units"]))
            {
                var u = Json.List(x);
                long value = (long)(double)u[0];
                if (n < value) continue;
                long c = n / value, rest = n % value;
                string head = (string)(c == 1 ? u[1] : c == 2 ? u[2] : u[u.Count > 4 && (c % 100 > 19 || c % 100 == 0) ? 4 : 3]);
                return (c > 2 ? head.Replace("*", Say(c)) : head) + (rest > 0 ? gap + Say(rest) : "");
            }
            return "";
        }

        /// <summary>Text with its numbers and signs written out.</summary>
        internal string Plain(string text)
        {
            string percent = (string)numbers["percent"];
            text = Regex.Replace(Tidy(text), "([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))", "$1", Same);
            text = Regex.Replace(text, "([0-9.,]*[0-9]) ?%", m => " " + percent.Replace("*", m.Groups[1].Value) + " ", Same).Replace("%", " " + percent.Replace("*", "") + " ").Replace("&", " " + numbers["and"] + " ");
            text = Regex.Replace(text, "([0-9])[.,]([0-9]+)", m => m.Groups[1].Value + " " + numbers["point"] + " " + string.Join(" ", m.Groups[2].Value.ToCharArray()), Same);
            return Regex.Replace(text, "[0-9]+", m => " " + Number(m.Value) + " ", Same);
        }

        /// <summary>Whether a rule's surroundings match. A digit in them stands for a kind of letter.</summary>
        private bool Fits(string pattern, string s, int at)
        {
            for (int i = 0; i < pattern.Length; i++) if (pattern[i] != s[at + i] && !(pattern[i] <= '9' && kinds.TryGetValue(s[at + i], out char kind) && kind == pattern[i])) return false;
            return true;
        }

        /// <summary>The sounds of letters by the rules alone.</summary>
        private string Read(string w)
        {
            var b = new StringBuilder();
            string s = "###" + w + "###";
            for (int i = 3; i < w.Length + 3; i++) if (Rules.TryGetValue(s[i], out var all)) foreach (var r in all) if (Fits(r[1], s, i + 1) && Fits(r[0], s, i - r[0].Length)) { b.Append(r[2]); break; }
            return b.ToString();
        }

        /// <summary>The sounds of a word, or of a whole phrase in a language without spaces.</summary>
        internal string Word(string w)
        {
            if (!words.TryGetValue(w, out string o))
            {
                if (!solid) o = Read(w);
                else   // known words first, the longest that starts at each place. The rules read what is left in between
                {
                    var b = new StringBuilder(); int start = 0;
                    for (int i = 0; i < w.Length;)
                    {
                        int n = Math.Min(longest, w.Length - i);
                        while (n > 1 && !words.ContainsKey(w.Substring(i, n))) n--;
                        if (n > 1) { b.Append(Read(w.Substring(start, i - start))).Append(words[w.Substring(i, n)]); start = i + n; }
                        i += Math.Max(n, 1);
                    }
                    o = b.Append(Read(w.Substring(start))).ToString();
                }
            }
            if (o.IndexOf('ˈ') >= 0) return o;
            var starts = Enumerable.Range(0, o.Length).Where(i => Vowels.IndexOf(o[i]) >= 0 && (i == 0 || Vowels.IndexOf(o[i - 1]) < 0)).ToList();
            return starts.Count == 0 ? o : o.Insert(starts[accent > 0 ? 0 : Math.Max(0, starts.Count + accent)], "ˈ");
        }
    }
}
