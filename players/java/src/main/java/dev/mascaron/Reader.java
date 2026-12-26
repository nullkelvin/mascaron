package dev.mascaron;

import static dev.mascaron.Json.*;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.text.Normalizer;
import java.util.*;

/** Text to sounds, and sounds to mouth shapes. */
public final class Reader {
    private final Face f;
    final Map<String, Language> languages = new LinkedHashMap<>();

    /** Mouth shapes in time: shape, strength, stress, from, to. */
    static final class Line {
        final List<double[]> list = new ArrayList<>();
        double length;
        boolean stress, fresh = true;   // what the next piece has to know

        Line one(double id) { list.clear(); list.add(new double[] {id, 1, 0, 0, 1}); return this; }
        double[] last() { return list.get(list.size() - 1); }
        /** Without the pause at the end. */
        void trim() { while (!list.isEmpty() && last()[0] == 0) list.remove(list.size() - 1); }
        /** Makes the line last as long as its voice. */
        Line fit(double seconds) {
            if (!(seconds > 0)) return this;
            trim();
            double k = list.isEmpty() ? 1 : seconds / last()[4];
            for (double[] c : list) { c[3] *= k; c[4] *= k; }
            length = seconds + 0.18;
            return this;
        }
    }

    /** Kokoro has letters of its own for some sounds. */
    private static final String[][] KOKORO = {{"A", "eɪ"}, {"I", "aɪ"}, {"O", "oʊ"}, {"W", "aʊ"}, {"Y", "ɔɪ"}, {"Q", "əʊ"}, {"ᵊ", "ə"}, {"ᵻ", "ɪ"}};

    Reader(Face f) { this.f = f; for (Object d : f.reading.values()) add(new Language(map(d))); }

    private String add(Language l) { languages.put(l.code, l); return l.code; }

    /** Adds a language from the bytes of a .lang file. */
    String learn(byte[] b) throws IOException { return add(new Language(map(Json.parse(new String(Face.unpack(b, "MASL", ".lang"), StandardCharsets.UTF_8))))); }

    /** The loaded language that fits a text best. */
    private Language guess(String text) {
        Language best = languages.get("en");
        int most = -1;
        for (Language l : languages.values()) {
            String t = l.tidy(text);
            int score = 0;
            for (int i = 0; i < t.length(); i++) {
                int from = i;
                for (; i < t.length() && l.rules.containsKey(t.charAt(i)); i++) score += t.charAt(i) < 128 ? 1 : 4;
                if (l.common.contains(t.substring(from, i))) score += 4 * (i - from);
            }
            if (score > most) { best = l; most = score; }
        }
        return best;
    }

    private static boolean latin(Language en, char c) { String x = en.tidy(String.valueOf(c)); return x.length() == 1 && en.rules.containsKey(x.charAt(0)); }

    /** Text to sounds, written in the phonetic alphabet. */
    public String ipa(String text, String lang) {
        Language own = lang == null || lang.equals("auto") ? guess(text) : languages.get(lang), en = languages.get("en");
        if (own == null) throw new IllegalArgumentException("The language \"" + lang + "\" isn't loaded. Load " + lang + ".lang with learn(), or pass phonetic text with the language \"ipa\"");
        StringBuilder out = new StringBuilder();
        boolean strange = false, said = false;
        text = own.plain(text);
        for (int i = 0; i < text.length(); ) {
            int j = i;
            char c = text.charAt(i);
            String word = "";
            while (j < text.length() && own.rules.containsKey(text.charAt(j))) j++;
            if (j > i) word = own.word(text.substring(i, j));
            else if (".!?…,;:–—".indexOf(c) >= 0) out.append(".!?…".indexOf(c) >= 0 ? "." : ",");
            else if (latin(en, c)) {   // a word in Latin letters, in a language that has others
                while (j < text.length() && !own.rules.containsKey(text.charAt(j)) && latin(en, text.charAt(j))) j++;
                word = en.word(en.tidy(text.substring(i, j)));
            } else if (c >= 0x370 && c < 0x2000 || c >= 0x3040 && c < 0xd800) strange = true;
            if (!word.isEmpty()) { out.append(out.length() > 0 ? " " : "").append(word); said = true; }
            i = Math.max(j, i + 1);
        }
        if (strange && !said) throw new IllegalArgumentException(own.name + " can't be read in this alphabet. Choose another language, or pass phonetic text with the language \"ipa\"");
        return out.toString();
    }

    Line cues(String ipa, double rate) { return cues(ipa, rate, new Line()); }

    /** The same, going on from the piece before. */
    private Line cues(String ipa, double rate, Line before) {
        for (String[] k : KOKORO) ipa = ipa.replace(k[0], k[1]);
        String s = Normalizer.normalize(ipa, Normalizer.Form.NFD).replace("c\u0327", "ç").replaceAll("[\u0361\u035c]", "");
        Line out = new Line();
        double t = 0;
        boolean stress = before.stress, fresh = before.fresh;
        for (int i = 0; i < s.length(); ) {
            String key = s.substring(i, i + 1);
            for (int k = 3; k > 1; k--) if (i + k <= s.length() && f.ipa.containsKey(s.substring(i, i + k))) { key = s.substring(i, i + k); break; }
            double[] hit = f.ipa.get(key);
            i += key.length();
            double id = 0, strength = 1, secs, st = 0;
            if (hit != null) {
                boolean strong = stress && hit[0] >= 1 && hit[0] <= 11 && !"jwɥ".contains(key);
                id = hit[0]; strength = hit[1] * (strong ? 1.12 : 1); secs = hit[2] * (s.startsWith("ː", i) ? 1.45 : 1) * (strong ? 1.2 : 1); st = strong ? (fresh ? 2 : 1) : 0;
                if (strong) stress = fresh = false;
            } else if ("ˈ'".contains(key)) { stress = true; continue; }
            else if (key.equals(".") && i < s.length() && f.ipa.containsKey(s.substring(i, i + 1))) continue;   // it only parts syllables
            else if (".!?…‖".contains(key)) { secs = 0.5; fresh = true; }
            else if (",;:|–—".contains(key)) { strength = 0.8; secs = 0.26; fresh = true; }
            else continue;
            out.list.add(new double[] {id, strength, st, t, t + secs / rate});
            t += secs / rate;
        }
        out.length = t + 0.18; out.stress = stress; out.fresh = fresh;
        return out;
    }

    /** One sound with a time: the name of a mouth shape, or phonetic text of any length. The line is empty for marks alone, such as a stress. */
    private Line piece(String text, Line before) {
        Object known = f.names.get(text.toLowerCase(Locale.ROOT));
        Line l = known == null ? cues(text, 1, before) : new Line().one(whole(known));
        if (known != null) { l.stress = before.stress; l.fresh = before.fresh; return l; }
        boolean pause = !l.list.isEmpty() || text.trim().isEmpty();
        l.trim();
        return l.list.isEmpty() && pause ? l.one(0) : l;
    }

    /** Sounds with their times to mouth shapes in time. */
    Line timed(String[] sounds, double[] times, double length) {
        List<Line> parts = new ArrayList<>();
        Line before = new Line();
        for (String s : sounds) parts.add(before = piece(s, before));
        return timed(parts, times, length);
    }
    Line timed(int[] visemes, double[] times, double length) {
        List<Line> parts = new ArrayList<>();
        for (int v : visemes) {
            if (v < 0 || v >= f.visemes.size()) throw new IllegalArgumentException("Unknown viseme " + v);
            parts.add(new Line().one(v));
        }
        return timed(parts, times, length);
    }
    private static Line timed(List<Line> parts, double[] times, double length) {
        Line out = new Line();
        for (int i = 0; i < parts.size(); i++) {
            Line p = parts.get(i);
            if (p.list.isEmpty()) continue;
            int n = i + 1;
            while (n < parts.size() && parts.get(n).list.isEmpty()) n++;
            boolean many = p.list.size() > 1;
            double at = times[i], own = p.last()[4], end = n < parts.size() ? times[n] : Math.max(length, at + (many ? own : 0.14));
            if (many || p.last()[0] != 0) end = Math.min(end, at + (many ? 1.5 * own : 0.45));   // a shape never lingers: after a long gap the mouth relaxes
            for (double[] c : p.list) out.list.add(new double[] {c[0], c[1], c[2], at + c[3] / own * (end - at), at + c[4] / own * (end - at)});
        }
        out.length = Math.max(length, (out.list.isEmpty() ? 0 : out.last()[4]) + 0.18);
        return out;
    }
}
