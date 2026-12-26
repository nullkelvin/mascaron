package dev.mascaron;

import static dev.mascaron.Json.*;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/** Compares this player with the shared reference in spec/tests. Usage: java dev.mascaron.Check <mascaron folder> [picture.png] */
public class Check {
    static double worst = 0;
    static void near(double a, Object b) { double d = Math.abs(a - num(b)); if (!(d <= worst)) worst = d; }
    static Map<String, Object> json(String root, String name) throws Exception { return map(Json.parse(new String(Files.readAllBytes(Paths.get(root, name)), StandardCharsets.UTF_8))); }

    static void tell(Player p, List<Object> a) {
        switch ((String) a.get(1)) {
            case "express": p.express((String) a.get(2)); break;
            case "demo": p.demo((String) a.get(2)); break;
            case "stop": p.stop(); break;
            case "look": if (a.get(2) == null) p.lookAround(); else p.look(num(a.get(2)), num(a.get(3))); break;
            case "follow": if (a.get(2) == null) p.lookAround(); else p.follow(num(a.get(2)), num(a.get(3))); break;
            case "blink": p.blink(); break;
            case "wink": p.wink((String) a.get(2)); break;
            case "viseme": if (a.get(2) == null) p.releaseMouth(); else p.viseme(whole(a.get(2)), num(a.get(3))); break;
            case "speak": case "voice": { List<Object> l = list(a.get(2)); int[] v = new int[l.size()]; double[] t = new double[v.length]; for (int i = 0; i < v.length; i++) { v[i] = whole(list(l.get(i)).get(0)); t[i] = num(list(l.get(i)).get(1)); } List<Object> sound = a.size() > 4 ? list(a.get(4)) : null; int[] asked = {0}; p.speak(v, t, num(a.get(3)), sound == null ? null : () -> num(sound.get(Math.min(asked[0]++, sound.size() - 1)))); break; }
            case "sounds": case "mimeTo": {
                List<Object> told = a.get(a.size() - 1) == null ? null : list(a.get(a.size() - 1)); int[] asked = {0}; double length = num(a.get(a.size() - 2));
                Player.Clock clock = told == null ? null : () -> num(told.get(Math.min(asked[0]++, told.size() - 1)));
                if (a.get(1).equals("mimeTo")) { p.mime((String) a.get(2), (String) a.get(3), length, clock); break; }
                List<Object> l = list(a.get(2)); String[] v = new String[l.size()]; double[] t = new double[v.length];
                for (int i = 0; i < v.length; i++) { v[i] = (String) list(l.get(i)).get(0); t[i] = num(list(l.get(i)).get(1)); }
                p.speak(v, t, length, clock); break;
            }
            case "mime": p.mime((String) a.get(2), (String) a.get(3)); break;
            case "turn": p.turn(num(a.get(2)), num(a.get(3)), true); break;
            case "shape": { Map<String, Double> m = new HashMap<>(); for (Map.Entry<String, Object> e : map(a.get(2)).entrySet()) m.put(e.getKey(), num(e.getValue())); p.shape(m); break; }
            default: throw new IllegalStateException(a.toString());
        }
    }

    public static void main(String[] args) throws Exception {
        Face face = Face.load(args[0] + "/faces/windswept.masc");
        Map<String, Object> want = json(args[0], "spec/tests/moments.json"), script = map(want.get("script"));
        Player p = new Player(face, whole(script.get("seed")));
        List<Object> moments = list(want.get("moments")), which = list(script.get("dots"));
        for (Object l : list(want.get("learn"))) try (java.io.InputStream in = new java.io.FileInputStream(args[0] + "/languages/" + l + ".lang")) { p.learn(in); }
        int k = 0;
        for (int n = 0; n < whole(script.get("frames")); n++) {
            for (Object x : list(script.get("do"))) if (whole(list(x).get(0)) == n) tell(p, list(x));
            p.step(num(script.get("step")));
            if (k == moments.size() || whole(map(moments.get(k)).get("frame")) != n) continue;
            Map<String, Object> m = map(moments.get(k++));
            if (!m.get("speaking").equals(p.isSpeaking())) worst = 1;
            near(p.getMouthOpen(), list(m.get("mouth")).get(0)); near(p.weight("smile"), list(m.get("mouth")).get(1)); near(p.weight("lipsShut"), list(m.get("mouth")).get(2));
            for (int i = 0; i < 9; i++) near(p.turnedBy[i], list(m.get("turn")).get(i));
            for (int i = 0; i < which.size(); i++) { int d = whole(which.get(i)); List<Object> w = list(list(m.get("dots")).get(i)); for (int j = 0; j < 3; j++) near(p.pos[d * 3 + j], w.get(j)); near(p.visible[d], w.get(3)); near(p.light[d], w.get(4)); }
        }
        double moved = worst; worst = 0;
        int wrong = 0;
        for (Object x : list(want.get("read"))) if (!p.reader.ipa((String) list(x).get(1), (String) list(x).get(0)).equals(list(x).get(2))) { wrong++; System.out.println(x + "\n " + p.reader.ipa((String) list(x).get(1), (String) list(x).get(0))); }
        Map<String, Object> pictures = json(args[0], "spec/tests/pictures.json");
        int[] pixels = new int[240 * 200];
        for (Object x : list(pictures.get("cases"))) {
            Map<String, Object> c = map(x);
            Player q = new Player(face, whole(pictures.get("seed")));
            q.mode = (String) c.get("mode"); q.background = new double[] {0.2, 0.4, 0.6}; q.mid = c.get("mid") == null ? null : list(c.get("mid")).stream().mapToDouble(Json::num).toArray();
            q.express("smile");
            for (int i = 0; i < 30; i++) q.step(1 / 60.0);
            String move = (String) c.get("move"), way = move.isEmpty() ? "" : face.moves.get(move).group;
            if (way.equals("enter")) q.enter(move); else if (way.equals("exit")) q.exit(move); else if (way.equals("fun")) q.animate(move);
            for (int i = 0; i < whole(c.get("frames")); i++) q.step(1 / 60.0);
            int n = q.dots(240, 200);
            near(n, c.get("count"));
            for (int j = 0; j < 7; j++) { double s = 0; for (int i = 0; i < n; i++) s += q.dot(i, j); near(s / Math.max(1, n), list(c.get("mean")).get(j)); }
            q.paint(240, 200, pixels);
            for (int j = 0; j < 3; j++) { double s = 0; for (int v : pixels) s += v >> (16 - 8 * j) & 255; near(num(list(c.get("light")).get(j)) + (s / pixels.length - num(list(c.get("light")).get(j))) / 100, list(c.get("light")).get(j)); }
        }
        int[] big = new int[800 * 800];
        for (int i = 0; i < 60; i++) { p.step(1 / 60.0); p.paint(800, 800, big); }
        long t = System.nanoTime();
        for (int i = 0; i < 60; i++) { p.step(1 / 60.0); p.paint(800, 800, big); }
        System.out.printf(Locale.ROOT, "java: moments %d, largest difference %.1e, lines read differently %d, pictures %d, off by %.1e, one frame at 800x800 %.1f ms%n", k, moved, wrong, list(pictures.get("cases")).size(), worst, (System.nanoTime() - t) / 60e6);
        if (moved > 2e-4 || wrong > 0 || worst > 0.01) System.exit(1);
    }
}
