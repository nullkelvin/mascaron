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
    static final class Line { final List<double[]> list = new ArrayList<>(); double length; }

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

    Line cues(String ipa, double rate) {
        String s = Normalizer.normalize(ipa, Normalizer.Form.NFD).replace("c\u0327", "ç").replaceAll("[\u0361\u035c]", "");
        Line out = new Line();
        double t = 0;
        boolean stress = false, fresh = true;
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
            else if (".!?…‖".contains(key)) { secs = 0.5; fresh = true; }
            else if (",;:|–—".contains(key)) { strength = 0.8; secs = 0.26; fresh = true; }
            else continue;
            out.list.add(new double[] {id, strength, st, t, t + secs / rate});
            t += secs / rate;
        }
        out.length = t + 0.18;
        return out;
    }
}
