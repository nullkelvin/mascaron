package dev.mascaron;

import static dev.mascaron.Json.*;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

/** What a .masc file holds: the dots, the mesh they sit on, and how it moves. */
public final class Face {
    public final String name;
    public final int count;
    final double[] positions, colors, normals, sizes, bind, points;
    final int[] triangles, tongue;   // tongue: the one that hangs out, its first triangle and how many it has, null in faces from before 0.2
    final double[][] pull;              // for every shape: control point, x, y, z, ...
    final Map<String, int[]> groups = new HashMap<>(), contours = new HashMap<>();
    final double[][] balls = new double[2][];   // right eye, left eye: x, y, radius
    final int[] shadow = new int[2], under = new int[2];

    final List<String> shapes = new ArrayList<>();
    final int[] mouth;
    final Map<String, Expression> expressions = new LinkedHashMap<>();
    final Map<String, Move> moves = new LinkedHashMap<>();
    final List<Habit> habits = new ArrayList<>();
    final List<Viseme> visemes = new ArrayList<>();
    final List<Object[]> tour = new ArrayList<>();
    final Map<String, double[]> ipa = new HashMap<>();
    final Map<String, Object> names, reading;
    final String text;

    static class Program { double[] constants; int[] once, out; }
    static final class Expression extends Program { boolean moving; int[] shapes; }
    static final class Move extends Program { String group; double seconds; boolean view; int slots; int[] each; }
    static final class Habit { double often, from, to; double[] left, right; boolean sided, rest; }
    static final class Viseme { double hold; double[] pose, to; }

    public static Face load(String path) throws IOException { return read(Files.readAllBytes(Paths.get(path))); }

    public static Face load(InputStream in) throws IOException { return read(all(in)); }

    static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] b = new byte[65536];
        for (int n; (n = in.read(b)) > 0; ) out.write(b, 0, n);
        return out.toByteArray();
    }

    /** Reads the bytes of a .masc file. */
    public static Face read(byte[] b) throws IOException { return new Face(unpack(b, "MASC", ".masc")); }

    static byte[] unpack(byte[] b, String sign, String kind) throws IOException {
        if (b.length < 12 || !new String(b, 0, 4, StandardCharsets.US_ASCII).equals(sign)) throw new IOException("This is not a " + kind + " file");
        if (b[4] != 1) throw new IOException("This " + kind + " file has version " + b[4] + ". This player reads version 1");
        int size = u32(b, 8);
        if (size < 0 || size > 64_000_000) throw new IOException("This " + kind + " file is too large");
        byte[] content = new byte[size];
        Inflater z = new Inflater(true);
        z.setInput(b, 12, b.length - 12);
        try {
            int n = 0;
            while (n < size) { int k = z.inflate(content, n, size - n); if (k == 0) break; n += k; }
            if (n < size) throw new IOException("This " + kind + " file is damaged");
        } catch (DataFormatException e) { throw new IOException("This " + kind + " file is damaged", e); } finally { z.end(); }
        return content;
    }

    private static int u32(byte[] b, int i) { return b[i] & 255 | (b[i + 1] & 255) << 8 | (b[i + 2] & 255) << 16 | (b[i + 3] & 255) << 24; }

    private static double[] numbers(byte[] b, Map<String, int[]> part, String name, double scale) {
        int at = part.get(name)[0], n = u32(b, at), stride = b[at + 4];
        double[] out = new double[n * stride];
        at += 5;
        for (int c = 0; c < stride; c++) {
            boolean steps = b[at++] == 1;
            for (int i = 0, v = 0; i < n; i++) {
                int x = b[at + i] & 255 | (b[at + n + i] & 255) << 8;
                v = steps ? v + x & 65535 : x;
                out[i * stride + c] = (short) v / scale;
            }
            at += 2 * n;
        }
        return out;
    }

    private Face(byte[] b) {
        Map<String, int[]> part = new HashMap<>();
        for (int i = 0; i < b.length; ) { int n = u32(b, i + 4); part.put(new String(b, i, 4, StandardCharsets.US_ASCII), new int[] {i + 8, n}); i += 8 + n; }
        int[] p = part.get("META"), q = part.get("MOVE");
        Map<String, Object> meta = map(Json.parse(new String(b, p[0], p[1], StandardCharsets.UTF_8))), m = map(Json.parse(new String(b, q[0], q[1], StandardCharsets.UTF_8)));
        name = (String) meta.get("name");
        count = whole(meta.get("count"));
        for (Map.Entry<String, Object> e : map(meta.get("groups")).entrySet()) groups.put(e.getKey(), wholes(e.getValue()));
        for (Map.Entry<String, Object> e : map(meta.get("contours")).entrySet()) contours.put(e.getKey(), wholes(e.getValue()));
        tongue = meta.get("tongue") == null ? null : wholes(meta.get("tongue"));
        for (int k = 0; k < 2; k++) {
            Map<String, Object> eye = map(map(meta.get("eyes")).get(k == 0 ? "R" : "L"));
            balls[k] = nums(eye.get("ball")); shadow[k] = whole(eye.get("shadow")); under[k] = whole(eye.get("under"));
        }
        positions = numbers(b, part, "DOTP", 1000); colors = numbers(b, part, "DOTC", 255); normals = numbers(b, part, "DOTN", 100); sizes = numbers(b, part, "DOTS", 100);
        bind = numbers(b, part, "BIND", 1); points = numbers(b, part, "MESH", 1000);
        double[] t = numbers(b, part, "TRIS", 1), counts = numbers(b, part, "SHPN", 1), all = numbers(b, part, "SHPS", 1);
        triangles = new int[t.length];
        for (int i = 0; i < t.length; i++) triangles[i] = (int) t[i];
        pull = new double[counts.length][];
        for (int i = 0, at = 0; i < counts.length; i++) { int n = (int) counts[i] * 4; pull[i] = Arrays.copyOfRange(all, at, at + n); at += n; }

        for (Object s : list(m.get("shapes"))) shapes.add((String) s);
        mouth = wholes(m.get("mouth"));
        for (Map.Entry<String, Object> x : map(m.get("expressions")).entrySet()) {
            Map<String, Object> v = map(x.getValue());
            Expression e = program(new Expression(), v);
            e.moving = (Boolean) v.get("moving"); e.shapes = wholes(v.get("shapes"));
            expressions.put(x.getKey(), e);
        }
        for (Map.Entry<String, Object> x : map(m.get("moves")).entrySet()) {
            Map<String, Object> v = map(x.getValue());
            Move e = program(new Move(), v);
            e.group = (String) v.get("group"); e.seconds = num(v.get("seconds")); e.view = (Boolean) v.get("view"); e.slots = whole(v.get("slots")); e.each = wholes(v.get("each"));
            moves.put(x.getKey(), e);
        }
        for (Object x : list(m.get("habits"))) {
            Map<String, Object> v = map(x);
            Habit h = new Habit();
            h.often = num(v.get("often")); h.from = num(v.get("from")); h.to = num(v.get("to")); h.left = nums(v.get("left")); h.right = nums(v.get("right")); h.sided = (Boolean) v.get("sided"); h.rest = (Boolean) v.get("rest");
            habits.add(h);
        }
        for (Object x : list(m.get("visemes"))) { Map<String, Object> v = map(x); Viseme s = new Viseme(); s.hold = num(v.get("hold")); s.pose = nums(v.get("pose")); s.to = nums(v.get("to")); visemes.add(s); }
        for (Object x : list(m.get("tour"))) tour.add(list(x).toArray());
        for (Map.Entry<String, Object> x : map(m.get("ipa")).entrySet()) ipa.put(x.getKey(), nums(x.getValue()));
        names = map(m.get("names")); reading = map(m.get("reading")); text = (String) m.get("text");
    }

    private static <T extends Program> T program(T p, Map<String, Object> v) { p.constants = nums(v.get("constants")); p.once = wholes(v.get("once")); p.out = wholes(v.get("out")); return p; }
}
