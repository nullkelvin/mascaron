package dev.mascaron;

import java.util.*;

/** Reads the JSON inside a .masc file: Map, List, String, Double, Boolean or null. */
final class Json {
    private final String s;
    private int i = 0;

    private Json(String s) { this.s = s; }

    static Object parse(String s) { return new Json(s).value(); }

    private void space() { while (i < s.length() && s.charAt(i) <= ' ') i++; }

    private Object value() {
        space();
        char c = s.charAt(i);
        if (c == '{') {
            Map<String, Object> m = new LinkedHashMap<>();
            i++; space();
            while (s.charAt(i) != '}') {
                String k = (String) value();
                space(); i++;   // the colon
                m.put(k, value());
                space();
                if (s.charAt(i) == ',') { i++; space(); }
            }
            i++;
            return m;
        }
        if (c == '[') {
            List<Object> l = new ArrayList<>();
            i++; space();
            while (s.charAt(i) != ']') {
                l.add(value());
                space();
                if (s.charAt(i) == ',') { i++; space(); }
            }
            i++;
            return l;
        }
        if (c == '"') {
            StringBuilder b = new StringBuilder();
            i++;
            while ((c = s.charAt(i++)) != '"') {
                if (c != '\\') { b.append(c); continue; }
                c = s.charAt(i++);
                if (c == 'u') { b.append((char) Integer.parseInt(s.substring(i, i + 4), 16)); i += 4; }
                else b.append(c == 'n' ? '\n' : c == 't' ? '\t' : c == 'r' ? '\r' : c == 'b' ? '\b' : c == 'f' ? '\f' : c);
            }
            return b.toString();
        }
        if (s.startsWith("true", i)) { i += 4; return true; }
        if (s.startsWith("false", i)) { i += 5; return false; }
        if (s.startsWith("null", i)) { i += 4; return null; }
        int from = i;
        while (i < s.length() && "+-.eE0123456789".indexOf(s.charAt(i)) >= 0) i++;
        return Double.parseDouble(s.substring(from, i));
    }

    // Shorter ways to the parts
    @SuppressWarnings("unchecked") static Map<String, Object> map(Object o) { return (Map<String, Object>) o; }
    @SuppressWarnings("unchecked") static List<Object> list(Object o) { return (List<Object>) o; }
    static double num(Object o) { return (Double) o; }
    static int whole(Object o) { return (int) Math.round((Double) o); }
    static double[] nums(Object o) { List<Object> l = list(o); double[] a = new double[l.size()]; for (int k = 0; k < a.length; k++) a[k] = num(l.get(k)); return a; }
    static int[] wholes(Object o) { List<Object> l = list(o); int[] a = new int[l.size()]; for (int k = 0; k < a.length; k++) a[k] = whole(l.get(k)); return a; }
}
