package dev.mascaron;

import static dev.mascaron.Json.*;

import java.util.*;
import java.util.regex.*;

/** How a language is read aloud: the content of a .lang file, see spec/lang-format.md. */
public final class Language {
    private static final Pattern GROUPS = Pattern.compile("([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))"), PERCENT = Pattern.compile("([0-9.,]*[0-9]) ?%"), PART = Pattern.compile("([0-9])[.,]([0-9]+)"), NUMBER = Pattern.compile("[0-9]+");
    private static final String VOWELS = "aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ";
    public final String code, name;
    final Set<String> common;
    final Map<Character, String[][]> rules = new HashMap<>();   // for every letter: left, right, sounds
    private final Map<String, Object> swap, numbers;
    private final Map<Character, Character> kinds = new HashMap<>();
    private final Map<String, String> words = new HashMap<>();
    private final boolean solid;
    private final String gap;
    private final int accent, longest;

    Language(Map<String, Object> d) {
        code = (String) d.get("code"); name = (String) d.get("name"); swap = map(d.get("swap")); numbers = map(d.get("numbers"));
        solid = (Boolean) d.get("solid"); gap = solid || (Boolean) d.get("glued") ? "" : " "; accent = whole(d.get("accent"));
        common = new HashSet<>(Arrays.asList(((String) d.get("common")).split(" ")));
        for (Map.Entry<String, Object> e : map(d.get("kinds")).entrySet()) for (char c : ((String) e.getValue()).toCharArray()) kinds.put(c, e.getKey().charAt(0));
        for (Map.Entry<String, Object> e : map(d.get("rules")).entrySet()) {
            String[] all = ((String) e.getValue()).split("\\|");
            String[][] r = new String[all.length][];
            for (int i = 0; i < all.length; i++) { int a = all[i].indexOf('_'), b = all[i].indexOf('='); r[i] = new String[] {all[i].substring(0, a), all[i].substring(a + 1, b), all[i].substring(b + 1)}; }
            rules.put(e.getKey().charAt(0), r);
        }
        int most = 0;
        for (String x : ((String) d.get("words")).split(" ")) { int i = x.indexOf(':'); if (i > 0) { words.put(x.substring(0, i), x.substring(i + 1)); most = Math.max(most, i); } }
        longest = most;
    }

    /** Capitals, marks and signs become the letters that the rules know. */
    String tidy(String text) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < text.length(); ) {
            int n = Math.min(3, text.length() - i);
            while (n > 0 && !swap.containsKey(text.substring(i, i + n))) n--;
            if (n > 0) out.append(swap.get(text.substring(i, i + n))); else out.append(text.charAt(i));
            i += Math.max(n, 1);
        }
        return out.toString();
    }

    private String small(int n) { return (String) list(numbers.get("small")).get(n); }

    private String digits(String s) { StringJoiner out = new StringJoiner(" "); for (char c : s.toCharArray()) out.add(small(c - '0')); return out.toString(); }

    private String number(String s) {
        if (s.length() > 12 || s.length() > 1 && s.charAt(0) == '0') return digits(s);
        long n = Long.parseLong(s);
        if (numbers.get("years") != null && n >= 1100 && n < 2100 && n % 1000 >= 100) {
            List<Object> years = list(numbers.get("years"));
            int e = (int) (n % 100);
            return small((int) (n / 100)) + " " + (e == 0 ? years.get(1) : (e < 10 ? years.get(0) + " " : "") + small(e));
        }
        return say(n);
    }

    private String say(long n) {
        if (n < 100) return small((int) n);
        if (n < 1000) {
            String[] h = ((String) list(numbers.get("hundreds")).get((int) (n / 100) - 1)).split("/");
            return n % 100 == 0 ? h[0] : h[h.length - 1] + numbers.get("joiner") + small((int) (n % 100));
        }
        for (Object x : list(numbers.get("units"))) {
            List<Object> u = list(x);
            long value = (long) num(u.get(0));
            if (n < value) continue;
            long c = n / value, rest = n % value;
            String head = (String) (c == 1 ? u.get(1) : c == 2 ? u.get(2) : u.get(u.size() > 4 && (c % 100 > 19 || c % 100 == 0) ? 4 : 3));
            return (c > 2 ? head.replace("*", say(c)) : head) + (rest > 0 ? gap + say(rest) : "");
        }
        return "";
    }

    private interface Change { String of(Matcher m); }
    private static String each(Pattern p, String text, Change to) {
        Matcher m = p.matcher(text);
        StringBuffer b = new StringBuffer();
        while (m.find()) m.appendReplacement(b, Matcher.quoteReplacement(to.of(m)));
        return m.appendTail(b).toString();
    }

    /** Text with its numbers and signs written out. */
    String plain(String text) {
        String percent = (String) numbers.get("percent");
        text = GROUPS.matcher(tidy(text)).replaceAll("$1");
        text = each(PERCENT, text, m -> " " + percent.replace("*", m.group(1)) + " ").replace("%", " " + percent.replace("*", "") + " ").replace("&", " " + numbers.get("and") + " ");
        text = each(PART, text, m -> m.group(1) + " " + numbers.get("point") + " " + String.join(" ", m.group(2).split("")));
        return each(NUMBER, text, m -> " " + number(m.group()) + " ");
    }

    /** Whether a rule's surroundings match. A digit in them stands for a kind of letter. */
    private boolean fits(String pattern, String s, int at) {
        for (int i = 0; i < pattern.length(); i++) {
            char p = pattern.charAt(i), c = s.charAt(at + i);
            if (p != c && !(p <= '9' && Character.valueOf(p).equals(kinds.get(c)))) return false;
        }
        return true;
    }

    /** The sounds of letters by the rules alone. */
    private String read(String w) {
        StringBuilder b = new StringBuilder();
        String s = "###" + w + "###";
        for (int i = 3; i < w.length() + 3; i++) for (String[] r : rules.getOrDefault(s.charAt(i), new String[0][])) if (fits(r[1], s, i + 1) && fits(r[0], s, i - r[0].length())) { b.append(r[2]); break; }
        return b.toString();
    }

    /** The sounds of a word, or of a whole phrase in a language without spaces. */
    String word(String w) {
        String out = words.get(w);
        if (out == null && !solid) out = read(w);
        else if (out == null) {   // known words first, the longest that starts at each place. The rules read what is left in between
            StringBuilder b = new StringBuilder();
            int start = 0;
            for (int i = 0; i < w.length(); ) {
                int n = Math.min(longest, w.length() - i);
                while (n > 1 && !words.containsKey(w.substring(i, i + n))) n--;
                if (n > 1) { b.append(read(w.substring(start, i))).append(words.get(w.substring(i, i + n))); start = i + n; }
                i += Math.max(n, 1);
            }
            out = b.append(read(w.substring(start))).toString();
        }
        if (out.indexOf('ˈ') >= 0) return out;
        List<Integer> starts = new ArrayList<>();
        for (int i = 0; i < out.length(); i++) if (VOWELS.indexOf(out.charAt(i)) >= 0 && (i == 0 || VOWELS.indexOf(out.charAt(i - 1)) < 0)) starts.add(i);
        if (starts.isEmpty()) return out;
        int at = starts.get(accent > 0 ? 0 : Math.max(0, starts.size() + accent));
        return out.substring(0, at) + "ˈ" + out.substring(at);
    }
}
