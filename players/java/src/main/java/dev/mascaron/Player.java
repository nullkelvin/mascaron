package dev.mascaron;

import static java.lang.Math.*;

import java.util.*;

/**
 * Moves a face over time. Call step() for every frame, then paint().
 * Copyright 2026 The Mascaron authors, Apache License 2.0, http://www.apache.org/licenses/LICENSE-2.0
 */
public final class Player {
    static final double CAMERA = 5.2, LOOK_X = 0.46, LOOK_Y = 0.4;
    static final int PER_DOT = 8;

    /** "mono", "photo" or "depth". */
    public String mode = "mono";
    /** Colours from 0 to 1. A background of null is see-through. */
    public double[] mono = {0.80, 0.93, 0.92}, near = {1, 0.80, 0.62}, far = {0.16, 0.36, 0.44}, background = null;
    /** A colour halfway between near and far for depth mode, or null for none. */
    public double[] mid = null;
    public double zoom = 1, dotSize = 1, idle = 1;
    public boolean sway = true, blinks = true, glances = true;

    /** The names that express() takes, and those for enter(), exit() and animate(). */
    public final List<String> expressions, animations;
    public final Face face;
    public final Reader reader;

    private final int S, N, blinkL, blinkR, lidsUp, lidsDown, mouthClose, jawOpen, lipsShut, lowerLipUp, tongueShow, eyeWideL, eyeWideR, smileL, smileR;
    private final int[] sneer, browInner, browOuter;
    private long seed;
    final double[] pos, visible, light, turnedBy = new double[9];
    private final double[] base, weights, head = new double[3], eyes = new double[3], swayed = new double[2], cur, light0, middle, flatX, flatY, own;
    private final byte[] part;
    private final double apart, lift;
    private double yaw, pitch, clock, since, tourLeft, lineAt, heard, quiet, nextBlink = 1.8, nextGlance = 1.2, aspect = 1;
    private double[] back, custom, held, lookAt, spot, glance = {0, 0};
    private boolean touched, loop, hearing, gone, covered;
    private String expression = "neutral";
    private int tour = -1;
    private Reader.Line line;
    private Clock sound;
    private List<Lid> lids = new ArrayList<>();
    private Act act, waiting;
    // small signs of life
    private double lifeT, lifeNext, lifeShift;
    private final double[] phase = new double[12], at = new double[3], speed = new double[3];
    private double[] seat = {0, 0, 0};
    private List<Small> running = new ArrayList<>();
    // reused for every picture
    private double[][] slots = new double[0][];
    private double[] dots = new double[0];
    private long[] order = new long[0];

    /** Says how far a sound is, in seconds, for example () -> clip.getMicrosecondPosition() / 1e6 */
    public interface Clock { double seconds(); }
    private static final class Lid { double at, hold; String side; }
    private static final class Act { Face.Move move; String way; double t, clock, speed = 1, length; }
    private static final class Small { double at, rise, hold, fall, size, nod; double[] pose; }

    public Player(Face face) { this(face, 0); }

    /** The same seed, from 1 to 2147483646, gives the same blinks and small movements. */
    public Player(Face face, long seed) {
        this.face = face; reader = new Reader(face); S = face.shapes.size(); N = face.count;
        expressions = new ArrayList<>(face.expressions.keySet());
        animations = new ArrayList<>(face.moves.keySet());
        this.seed = seed > 0 ? seed : 1 + (long) (Math.random() * 2147483645);
        blinkL = shape("blinkL"); blinkR = shape("blinkR"); lidsUp = shape("lidsUp"); lidsDown = shape("lidsDown"); mouthClose = shape("mouthClose"); jawOpen = shape("jawOpen"); lipsShut = shape("lipsShut"); lowerLipUp = shape("lowerLipUp"); tongueShow = shape("tongueShow");
        eyeWideL = shape("eyeWideL"); eyeWideR = shape("eyeWideR"); smileL = shape("smileL"); smileR = shape("smileR");
        sneer = new int[] {shape("sneerL"), shape("sneerR")}; browInner = new int[] {shape("browInnerL"), shape("browInnerR")}; browOuter = new int[] {shape("browOuterL"), shape("browOuterR")};
        pos = face.positions.clone(); visible = new double[N]; light = new double[N]; Arrays.fill(visible, 1); Arrays.fill(light, 1);
        base = new double[S]; weights = new double[S]; cur = face.points.clone(); light0 = lit();
        for (int i = 0; i < 12; i++) phase[i] = between(0, 6.28);
        lifeNext = between(0.8, 1.8); lifeShift = between(1.5, 3);
        part = new byte[N];   // 1: lid shadow, 2: the clean eyeball under it
        for (int k = 0; k < 2; k++) {
            int[] g = face.groups.get(k == 0 ? "eyeR" : "eyeL");
            Arrays.fill(part, g[0], g[0] + face.shadow[k], (byte) 1); Arrays.fill(part, g[0] + g[1] - face.under[k], g[0] + g[1], (byte) 2);
        }
        double[] r = face.balls[0], l = face.balls[1];
        middle = new double[] {(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35}; apart = (l[0] - r[0]) / 2000;
        flatX = new double[N]; flatY = new double[N]; flatten();
        own = new double[N];
        for (int i = 0; i < N; i++) own[i] = face.colors[i * 3] * 0.3 + face.colors[i * 3 + 1] * 0.59 + face.colors[i * 3 + 2] * 0.11;
        double[] bright = new double[(face.groups.get("skin")[1] + 6) / 7];
        for (int i = 0; i < bright.length; i++) bright[i] = own[i * 7];
        Arrays.sort(bright);
        lift = clamp(0.66 / max(0.05, bright[(int) (bright.length * 0.8)]), 0.85, 2.6);
        rotation(0, 0, 0, turnedBy);
    }

    private int shape(String name) { return face.shapes.indexOf(name); }
    static double clamp(double v, double a, double b) { return max(a, min(b, v)); }
    static double ramp(double t, double a, double b) { double k = clamp((t - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); }
    private double random() { seed = seed * 48271 % 2147483647; return seed / 2147483647.0; }
    private double between(double a, double b) { return a + random() * (b - a); }

    // ---- What you can tell it

    /** An expression: see expressions. It stays until the next one, also while the face talks. */
    public void express(String name) {
        if (!expressions.contains(name)) throw new IllegalArgumentException("Unknown expression \"" + name + "\". Try: " + String.join(", ", expressions));
        if (tour >= 0 || loop) stop();
        begin(name);
    }

    /** Shows what the face can do: "auto" goes through everything, "talk" repeats a sample speech. */
    public void demo(String name) {
        if (!name.equals("auto") && !name.equals("talk")) throw new IllegalArgumentException("Unknown demo \"" + name + "\". Try: auto, talk");
        stop();
        if (name.equals("talk")) speech(); else { tour = 0; perform(); }
    }
    public void demo() { demo("auto"); }

    private void begin(String name) { expression = name; custom = null; since = 0; }
    private void speech() { begin("neutral"); line = reader.cues(reader.ipa(face.text, "en"), 1); lineAt = 0; loop = true; }
    private void perform() { Object[] t = face.tour.get(tour); tourLeft = (Double) t[1]; hush(); if (t[0].equals("talk")) speech(); else begin((String) t[0]); }

    /** Your own mix of shapes, such as smile 0.6 and browOuterL 1. */
    public void shape(Map<String, Double> mix) {
        express("neutral"); custom = new double[S];
        for (Map.Entry<String, Double> e : mix.entrySet()) {
            int i = shape(e.getKey()), l = shape(e.getKey() + "L"), r = shape(e.getKey() + "R");
            if (i < 0 && l < 0 && r < 0) throw new IllegalArgumentException("Unknown shape \"" + e.getKey() + "\"");
            if (i >= 0) custom[i] += e.getValue();
            else { if (l >= 0) custom[l] += e.getValue(); if (r >= 0) custom[r] += e.getValue(); }
        }
    }

    public void blink() { lid("both", 0.05); }
    /** "left" or "right", as the person sees it. */
    public void wink(String side) { lid(side, 0.28); }
    private void lid(String side, double hold) { Lid l = new Lid(); l.side = side; l.hold = hold; lids.add(l); }

    /** Turns the eyes: right and up, -1 to 1. */
    public void look(double x, double y) { spot = null; lookAt = new double[] {clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)}; since = 0; }
    /** Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves. */
    public void follow(double x, double y) { lookAt = null; spot = new double[] {x, y}; }
    /** The eyes wander by themselves again, after look() or follow(). */
    public void lookAround() { if (lookAt != null) since = 0; lookAt = null; spot = null; }

    /** Holds one of the 22 mouth shapes, for live speech. */
    public void viseme(int id, double strength) {
        if (tour >= 0 || loop) express("neutral");
        hush(); since = 0; held = new double[S];
        Face.Viseme v = face.visemes.get(id);
        add(held, v.pose, strength * (v.to.length > 0 ? 0.5 : 1)); add(held, v.to, strength * 0.5);
    }
    /** Lets go of the mouth shape. */
    public void releaseMouth() { held = null; }

    /** The number of a mouth shape from a name such as "PP" or a phonetic letter. */
    public int visemeOf(String name) {
        Object n = face.names.get(name.toLowerCase(Locale.ROOT));
        if (n != null) return Json.whole(n);
        if (face.ipa.containsKey(name)) return (int) face.ipa.get(name)[0];
        throw new IllegalArgumentException("Unknown viseme \"" + name + "\"");
    }

    /** Moves the lips with a voice: mouth shapes with their times in seconds, as speech synthesizers give them, in order. */
    public void speak(int[] visemes, double[] times) { speak(visemes, times, 0, null); }
    /** The same with a sound that you play: the lips follow its clock, wait for it, and pause and end with it. */
    public void speak(int[] visemes, double[] times, Clock clock) { speak(visemes, times, 0, clock); }
    /** The same for a line that lasts at least this long, in seconds. The clock may be null. */
    public void speak(int[] visemes, double[] times, double length, Clock clock) {
        talk(reader.timed(visemes, times, length)); sound = clock;
    }
    /** The same with phonetic text: one letter, a whole word, or marks and pauses between them. Names such as "PP" work too. */
    public void speak(String[] sounds, double[] times) { speak(sounds, times, 0, null); }
    public void speak(String[] sounds, double[] times, Clock clock) { speak(sounds, times, 0, clock); }
    public void speak(String[] sounds, double[] times, double length, Clock clock) { talk(reader.timed(sounds, times, length)); sound = clock; }

    /** Adds a language to mime(), from the bytes of a .lang file. Returns its code. */
    public String learn(byte[] file) throws java.io.IOException { return reader.learn(file); }
    public String learn(java.io.InputStream file) throws java.io.IOException { return reader.learn(Face.all(file)); }
    /** The languages that mime() can read now. English is always there. */
    public List<String> languages() { return new ArrayList<>(reader.languages.keySet()); }

    /** Moves the lips to a text. It makes no sound. The language is "en" or one from learn(), or "ipa" for any language in the phonetic alphabet. */
    public void mime(String text, String lang) { mime(text, lang, 1); }
    /** A rate of 2 is twice as fast. */
    public void mime(String text, String lang, double rate) { talk(reader.cues(lang.equals("ipa") ? text : reader.ipa(text, lang), rate)); }
    /** Along with a voice that doesn't tell the times that speak() needs: its length in seconds, or 0 if you don't know it, and a clock as for speak(), or null. */
    public void mime(String text, String lang, double length, Clock clock) { talk(reader.cues(lang.equals("ipa") ? text : reader.ipa(text, lang), 1).fit(length)); sound = clock; }
    /** The same, and guesses the language from those that are loaded. */
    public void mime(String text) { mime(text, "auto"); }

    private void talk(Reader.Line l) {
        if (tour >= 0 || loop) express("neutral");
        hush(); held = null; line = l; lineAt = heard = quiet = 0;
    }
    private void hush() { line = null; sound = null; loop = false; }

    /** Ends the speech, a held mouth shape or a demo. */
    public void stop() { hush(); held = null; tour = -1; }
    public boolean isSpeaking() { return line != null; }
    /** How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face. */
    public double getMouthOpen() { return clamp(weights[jawOpen] - weights[mouthClose], 0, 1); }
    /** How strong a shape is now, by the names that shape() takes. Without L or R it is the average of both sides. */
    public double weight(String name) {
        int i = shape(name), l = shape(name + "L"), r = shape(name + "R");
        if (i < 0 && (l < 0 || r < 0)) throw new IllegalArgumentException("Unknown shape \"" + name + "\"");
        return i >= 0 ? weights[i] : (weights[l] + weights[r]) / 2;
    }

    /** Turns the head: left and right, up and down, in radians. */
    public void turn(double yaw, double pitch, boolean smoothly) {
        double[] to = {clamp(yaw, -1.15, 1.15), clamp(pitch, -0.7, 0.7)};
        touched = true; back = smoothly ? to : null; since = 0;
        if (!smoothly) { this.yaw = to[0]; this.pitch = to[1]; }
    }

    /** The dots arrive, leave or play in place: see animations. */
    public void enter(String name) { start(name, "enter", -1); }
    public void exit(String name) { if (!leaving()) start(name, "exit", -1); }
    public void animate(String name) {
        Face.Move m = face.moves.get(name);
        String way = m == null ? "fun" : m.group;
        if (!way.equals("enter") && leaving()) start("dissolve", "enter", 0.5);
        start(name, way, -1);
    }

    private boolean leaving() { Act a = waiting != null ? waiting : act; return a != null ? a.way.equals("exit") : gone; }

    private void start(String name, String way, double seconds) {
        Act a = new Act();
        a.move = face.moves.get(name);
        if (a.move == null) throw new IllegalArgumentException("Unknown animation \"" + name + "\". Try: " + String.join(", ", animations));
        a.way = way; a.length = seconds >= 0 ? seconds : a.move.seconds;
        if (act != null) { waiting = a; act.speed = max(act.speed, (act.length - act.t) / 0.3); } else run(a);
    }
    private void run(Act a) { act = a; gone = a.way.equals("exit"); }

    // ---- One moment further

    /** Moves everything on by some seconds. */
    public void step(double dt) {
        if (act != null) {
            act.t += dt * act.speed; act.clock += dt;
            if (act.t >= act.length) { Act next = waiting; act = waiting = null; if (next != null) run(next); }
        }
        if (sway && !touched) {
            clock += dt;
            yaw += (sin(clock * 0.55) * 0.5 - yaw) * min(1, dt * 3); pitch += (sin(clock * 0.37) * 0.1 - pitch) * min(1, dt * 3);
        } else if (back != null) {
            double k = 1 - exp(-dt * 5);
            yaw += (back[0] - yaw) * k; pitch += (back[1] - pitch) * k;
            if (abs(back[0] - yaw) + abs(back[1] - pitch) < 1e-3) back = null;
        }
        behave(dt);
        deform(1 - exp(-dt * 45));
    }

    private double half(int j) { return mid == null ? (near[j] + far[j]) / 2 : mid[j]; }

    private static void add(double[] to, double[] pairs, double k) { for (int i = 0; i < pairs.length; i += 2) to[(int) pairs[i]] += pairs[i + 1] * k; }

    private int mouthAt(double t, double[] out) {   // neighbouring shapes blend, firm ones win
        double total = 0;
        int stress = 0;
        for (double[] c : line.list) {
            if (c[4] < t - 0.16) continue;
            if (c[3] > t + 0.16) break;
            Face.Viseme v = face.visemes.get((int) c[0]);
            double d = t < c[3] ? c[3] - t : t > c[4] ? t - c[4] : 0, w = v.hold * exp(-(d / 0.05) * (d / 0.05)), g = v.to.length > 0 ? clamp(((t - c[3]) / max(1e-9, c[4] - c[3]) - 0.3) / 0.5, 0, 1) : 0;
            add(out, v.pose, (1 - g) * c[1] * w); add(out, v.to, g * c[1] * w);
            total += w;
            if (d == 0 && c[2] > 0) stress = (int) c[2];
        }
        if (total < 0.02) { Arrays.fill(out, 0); out[lipsShut] = 0.4; return 0; }
        for (int i = 0; i < S; i++) out[i] /= max(total, 0.6);
        return stress;
    }

    private double drift(int i) { return 0.55 * sin(lifeT * 0.43 + phase[i]) + 0.3 * sin(lifeT * 0.97 + phase[i + 4]) + 0.15 * sin(lifeT * 2.2 + phase[i + 8]); }

    // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
    private boolean living(double dt, double strength, boolean quiet, double[] target, double[] head) {
        lifeT += dt;
        boolean blink = false;
        double nod = 0;
        if ((lifeShift -= dt) <= 0) {
            double[] to = {between(-0.085, 0.085), between(-0.045, 0.05), between(-0.06, 0.06)};
            blink = abs(to[0] - seat[0]) > 0.07 && random() < 0.6;
            seat = to; lifeShift = between(2.2, 6.5);
        }
        for (int i = 0; i < 3; i++) { speed[i] += ((seat[i] - at[i]) * 14 - speed[i] * 6.4) * dt; at[i] += speed[i] * dt; }
        double breath = sin(lifeT * 1.55 + 0.35 * sin(lifeT * 0.31));
        if ((lifeNext -= dt) <= 0) {
            double sum = 0;
            Face.Habit h = null;
            for (Face.Habit x : face.habits) if (!(quiet && x.rest)) { sum += x.often; if (h == null) h = x; }
            double r = random() * sum;
            for (Face.Habit x : face.habits) if (!(quiet && x.rest) && (r -= x.often) <= 0) { h = x; break; }
            Small s = new Small();
            s.hold = between(h.from, h.to); s.rise = between(0.14, 0.32); s.fall = between(0.3, 0.7); s.size = between(0.65, 1.2);
            s.pose = h.sided && random() >= 0.5 ? h.right : h.left; s.nod = between(-0.012, 0.018);
            running.add(s);
            lifeNext = between(0.7, 3.4);
            if (random() < 0.2) lifeNext += 2;
        }
        for (int k = 0; k < 2; k++) { target[sneer[k]] += 0.05 * max(0, breath) * strength; target[browInner[k]] += (0.05 + 0.05 * drift(3)) * strength; target[browOuter[k]] += (0.05 + 0.05 * drift(2)) * strength; }
        List<Small> still = new ArrayList<>();
        for (Small h : running) {
            h.at += dt;
            double end = h.rise + h.hold + h.fall, k = ramp(h.at, 0, h.rise) * (1 - ramp(h.at, h.rise + h.hold, end)) * h.size;
            add(target, h.pose, k * strength); nod += h.nod * k;
            if (h.at < end) still.add(h);
        }
        running = still;
        head[0] = (at[0] + 0.02 * drift(0)) * strength; head[1] = (at[1] + 0.012 * drift(1) + 0.007 * breath + nod) * strength; head[2] = (at[2] + 0.014 * drift(2)) * strength;
        return blink;
    }

    // How far the line is: by its own time, or as far as its sound.
    private void hear(double dt) {
        hearing = true;
        if (sound == null) lineAt += dt;
        else {
            double now = sound.seconds();
            if (!(now > 0)) now = 0;
            if (now != heard) {
                if (now == 0) { hush(); return; }   // back at the start: the sound has ended
                heard = lineAt = now; quiet = 0;
            } else if (now > 0 && (quiet += dt) < 0.25) lineAt += dt;   // many players only tell their place now and then
            hearing = now > 0 && quiet < 0.25;   // waiting, paused or over: the mouth rests
            if (now > 0 && !hearing && (line.list.isEmpty() || now > line.list.get(line.list.size() - 1)[3] - 0.3)) { hush(); return; }
        }
        if (lineAt >= line.length) { if (loop) lineAt = 0; else hush(); }
    }

    private void behave(double dt) {
        since += dt;
        if (tour >= 0 && (tourLeft -= dt) <= 0) { tour = (tour + 1) % face.tour.size(); perform(); }
        Face.Expression e = face.expressions.get(expression);
        boolean moving = e.moving && custom == null;
        double[] target = new double[S], turn = new double[3], look = null;
        if (custom != null) System.arraycopy(custom, 0, target, 0, S);
        else {
            double[] v = Programs.once(e, since);
            int n = e.shapes.length;
            int[] o = e.out;
            for (int i = 0; i < n; i++) target[e.shapes[i]] = v[o[i]];
            for (int i = 0; i < 3; i++) turn[i] = o[n + i] < 0 ? 0 : v[o[n + i]];
            if (o[n + 3] >= 0) look = new double[] {v[o[n + 3]], v[o[n + 4]]};
        }
        if (line != null) hear(dt);
        boolean talks = line != null && hearing, busy = talks || held != null || custom != null || !expression.equals("neutral");
        double quick = moving ? 20 : 9;
        double[] said = held;
        int stress = 0;
        if (talks) { said = new double[S]; stress = mouthAt(lineAt + 0.02, said); }
        if (said != null) { for (int i = 0; i < S; i++) target[i] = target[i] * 0.6 + said[i]; quick = 55; }
        if (talks) {
            double s = lineAt, beat = stress == 2 ? 1 : 0;
            for (int k = 0; k < 2; k++) { target[browOuter[k]] += 0.05 + 0.25 * beat; target[browInner[k]] += 0.05 + 0.18 * beat; }
            turn[0] += 0.05 * sin(s * 1.1) + 0.02 * sin(s * 2.7); turn[1] += 0.035 * sin(s * 2.1) + (stress > 0 ? 0.012 : 0); turn[2] += 0.03 * sin(s * 0.8);
        }
        double[] drift = new double[3];
        if (idle > 0) {
            double strength = min(2, idle) * (talks ? 0.7 : moving ? 0.4 : expression.equals("neutral") || custom != null ? 1 : 0.75);
            double[] extra = new double[S];
            boolean blink = living(dt, strength, busy, extra, drift);
            double tone = talks ? 1 : 1 + 0.07 * strength * drift(1);
            for (int i = 0; i < S; i++) target[i] = target[i] * tone + extra[i];
            for (int i = 0; i < 3; i++) turn[i] += drift[i];
            if (blink && blinks) { blink(); nextBlink = max(nextBlink, 1.2); }
        }
        if (blinks && (nextBlink -= dt) <= 0) { blink(); if (random() < 0.15) nextBlink = 0.35; else nextBlink = 2 + random() * 3.5; }
        double shutL = 0, shutR = 0, squeeze = 0;
        boolean left = false;
        List<Lid> open = new ArrayList<>();
        for (Lid l : lids) {
            l.at += dt;
            double c = 0.075, end = c + l.hold, v = l.at < c ? l.at / c : l.at < end ? 1 : 1 - (l.at - end) / 0.15;
            if (v <= 0 && l.at > end) continue;
            open.add(l);
            double k = v * v * (3 - 2 * v);
            if (!l.side.equals("left")) shutR = max(shutR, k); else left = true;
            if (!l.side.equals("right")) shutL = max(shutL, k);
            if (!l.side.equals("both")) squeeze = max(squeeze, k);
        }
        lids = open;
        if (glances && (nextGlance -= dt) <= 0) {
            boolean away = random() < (talks ? 0.45 : 0.25);
            double side = random() < 0.5 ? -1 : 1, x = random(), y = random();
            glance = away ? new double[] {side * (0.25 + x * 0.3), (y - 0.4) * 0.4} : new double[] {(x - 0.5) * 0.1, (y - 0.5) * 0.08};
            nextGlance = away ? 0.4 + random() * 0.8 : 0.7 + random() * 2.4;
        }
        if (talks) look = null;
        double wx = glances ? glance[0] : 0, wy = glances ? glance[1] : 0;
        boolean rolling = expression.equals("eyeroll") && look != null && hypot(look[0], look[1]) > 0.02;
        double[] goal = spot != null && !rolling ? eyesTo() : null;   // eyes (2), how much they meet, body (2)
        double gx = goal != null ? goal[0] + wx * 0.06 : lookAt != null ? lookAt[0] : look != null ? look[0] + wx * 0.15 : wx, gy = goal != null ? goal[1] + wy * 0.06 : lookAt != null ? lookAt[1] : look != null ? look[1] + wy * 0.15 : wy;
        for (int i = 0; i < 2; i++) swayed[i] += (drift[i] - swayed[i]) * (1 - exp(-dt * 5));
        if (goal == null && lookAt == null) { gx -= swayed[0] / LOOK_X; gy += swayed[1] / LOOK_Y; }
        if (goal != null) { turn[0] += clamp(goal[3] * 0.3, -0.4, 0.4); turn[1] -= clamp(goal[4] * 0.3, -0.3, 0.3); }
        eyes[2] += ((goal != null ? goal[2] : 0) - eyes[2]) * (1 - exp(-dt * 12));
        double jump = 1 - exp(-dt * (expression.equals("eyeroll") || expression.equals("bored") ? 16 : 32));
        eyes[0] += (gx - eyes[0]) * jump; eyes[1] += (gy - eyes[1]) * jump;
        if (squeeze > 0) target[left ? smileL : smileR] += 0.4 * squeeze;
        target[lidsUp] = max(0, eyes[1]) * 0.9; target[lidsDown] = max(0, -eyes[1]) * (goal != null ? 0.42 : 0.9);
        double ease = 1 - exp(-dt * quick), soft = 1 - exp(-dt * 9);
        double[] w = weights;
        for (int i = 0; i < S; i++) {
            boolean lid = i == blinkL || i == blinkR;
            base[i] += (target[i] - base[i]) * (i == lidsUp || i == lidsDown ? jump : face.mouth[i] == 1 || lid && moving ? ease : soft);
            w[i] = lid ? max(base[i], i == blinkL ? shutL : shutR) : base[i];
        }
        w[mouthClose] = w[jawOpen] * clamp(max(w[lipsShut], w[lowerLipUp]), 0, 1);   // lips that have to meet do so whatever the jaw is doing
        w[eyeWideL] *= 1 - shutL; w[eyeWideR] *= 1 - shutR; w[lidsUp] *= 1 - max(shutL, shutR); w[lidsDown] *= 1 - max(max(w[blinkL], w[blinkR]), 0);
        for (int i = 0; i < 3; i++) head[i] += (turn[i] - head[i]) * (1 - exp(-dt * (moving && since > 0.5 ? 14 : 5)));
    }

    private static double soft(double v, double m) { double k = abs(v / m); return signum(v) * (k < 0.7 ? k : 0.7 + 0.4 * tanh((k - 0.7) / 0.4)); }

    private double[] eyesTo() {
        double fit = min(1, aspect / 0.98), z = 1.5, s = (CAMERA - z) / (CAMERA * zoom * 0.76 * fit);
        double[] goal = {spot[0] * aspect * s, spot[1] * s, z}, p = middle, R = new double[9], a = new double[4];
        for (int k = 0; k < 2; k++) {
            if (k == 0) rotation(yaw + head[0], pitch + head[1], head[2], R); else rotation(yaw, pitch, 0, R);
            double[] d = new double[3], v = new double[3];
            for (int i = 0; i < 3; i++) d[i] = goal[i] - (R[i] * p[0] + R[3 + i] * p[1] + R[6 + i] * p[2]);
            for (int i = 0; i < 3; i++) v[i] = R[i * 3] * d[0] + R[i * 3 + 1] * d[1] + R[i * 3 + 2] * d[2];
            a[k * 2] = atan2(v[0], max(0.05, v[2])); a[k * 2 + 1] = atan2(v[1], hypot(v[0], max(0.05, v[2])));
        }
        double far = sqrt((goal[0] - p[0]) * (goal[0] - p[0]) + (goal[1] - p[1]) * (goal[1] - p[1]) + (z - p[2]) * (z - p[2]));
        return new double[] {soft(a[0], LOOK_X), soft(a[1], LOOK_Y), 0.3 * atan2(apart, far) / LOOK_X, a[2], a[3]};
    }

    // Column by column: tilt, then turn, then nod.
    private static void rotation(double yaw, double pitch, double roll, double[] R) {
        double cy = cos(yaw), sy = sin(yaw), cp = cos(pitch), sp = sin(pitch), cr = cos(roll), sr = sin(roll);
        R[0] = cy * cr; R[1] = sp * sy * cr + cp * sr; R[2] = -cp * sy * cr + sp * sr;
        R[3] = -cy * sr; R[4] = -sp * sy * sr + cp * cr; R[5] = cp * sy * sr + sp * cr;
        R[6] = sy; R[7] = -sp * cy; R[8] = cp * cy;
    }

    // ---- The mesh moves, the dots follow

    private double[] lit() {   // light on each control point
        double[] c = cur, n = new double[c.length], out = new double[c.length / 3];
        int[] T = face.triangles;
        for (int t = 0; t < T.length; t += 3) {
            int a = T[t] * 3, b = T[t + 1] * 3, d = T[t + 2] * 3;
            double ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2];
            double x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
            if (z < 0) { x = -x; y = -y; z = -z; }
            n[a] += x; n[a + 1] += y; n[a + 2] += z; n[b] += x; n[b + 1] += y; n[b + 2] += z; n[d] += x; n[d + 1] += y; n[d + 2] += z;
        }
        for (int i = 0; i < out.length; i++) {
            double x = n[i * 3], y = n[i * 3 + 1], z = n[i * 3 + 2], l = sqrt(x * x + y * y + z * z);
            out[i] = (x * -0.42 + y * 0.5 + z * 0.76) / (l == 0 ? 1 : l);
        }
        return out;
    }

    private void deform(double k) {
        double[] rest = face.points, c = cur, w = weights, B = face.bind, P = face.positions, R = turnedBy;
        int[] T = face.triangles;
        System.arraycopy(rest, 0, c, 0, c.length);
        for (int s = 0; s < S; s++) if (abs(w[s]) >= 0.002) {
            double[] m = face.pull[s];
            double v = w[s] / 1000;
            for (int i = 0; i < m.length; i += 4) { int p = (int) m[i] * 3; c[p] += m[i + 1] * v; c[p + 1] += m[i + 2] * v; c[p + 2] += m[i + 3] * v; }
        }
        double[] now = lit();
        for (int i = 0; i < N; i++) {
            int t = (int) B[i * 3] * 3, a = T[t], b = T[t + 1], d = T[t + 2];
            double v = B[i * 3 + 1] / 100, q = B[i * 3 + 2] / 100, u = 1 - v - q;
            for (int j = 0; j < 3; j++) pos[i * 3 + j] = P[i * 3 + j] + u * (c[a * 3 + j] - rest[a * 3 + j]) + v * (c[b * 3 + j] - rest[b * 3 + j]) + q * (c[d * 3 + j] - rest[d * 3 + j]);
            light[i] = clamp(1 + 1.1 * (u * (now[a] - light0[a]) + v * (now[b] - light0[b]) + q * (now[d] - light0[d])), 0.5, 1.35);
        }
        turnEye(0, eyes[0] + eyes[2]); turnEye(1, eyes[0] - eyes[2]);
        for (int s = 0; s < 2; s++) {
            int[] g = face.groups.get(s == 0 ? "lidR" : "lidL");
            Arrays.fill(visible, g[0], g[0] + g[1], clamp((w[s == 0 ? blinkR : blinkL] + 0.7 * w[lidsDown] - 0.15) / 0.5, 0, 1));
        }
        // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
        rotation(yaw + head[0], pitch + head[1], head[2], R);
        double turned = clamp((hypot(eyes[0], eyes[1]) - 0.1) / 0.15, 0, 1);
        // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
        int[] tongue = face.tongue, skin = face.groups.get("skin"), lips = face.contours.get("mouth");
        double out = tongue != null && tongueShow >= 0 && w[tongueShow] > 0.01 ? w[tongueShow] : 0;
        int low = lips[0];
        for (int p : lips) if (c[p * 3 + 1] < c[low * 3 + 1]) low = p;
        double front = c[low * 3 + 2];
        for (String name : new String[] {"eyeR", "eyeL", "mouth"}) {
            int[] ring = face.contours.get(name), g = face.groups.get(name);
            int m = ring.length;
            double[] X = new double[m], Y = new double[m], xy = new double[2];
            for (int i = 0; i < m; i++) { seen(c, ring[i] * 3, xy); X[i] = xy[0]; Y[i] = xy[1]; }
            for (int i = g[0]; i < g[0] + g[1]; i++) {
                seen(pos, i * 3, xy);
                boolean inside = false;
                for (int a = 0, b = m - 1; a < m; b = a++) if ((Y[a] > xy[1]) != (Y[b] > xy[1]) && xy[0] < (X[b] - X[a]) * (xy[1] - Y[a]) / (Y[b] - Y[a]) + X[a]) inside = !inside;
                double show = inside ? part[i] == 1 ? 1 - turned : part[i] == 2 ? turned : 1 : 0;
                if (tongue != null && B[i * 3] >= tongue[0]) show = inside || pos[i * 3 + 2] > front ? min(1, out) : 0;
                visible[i] += (show - visible[i]) * k;
            }
        }
        if (out > 0) cover(k, front, skin); else if (covered) Arrays.fill(visible, skin[0], skin[0] + skin[1], 1);
        covered = out > 0;
    }

    private void cover(double k, double front, int[] skin) {   // hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
        int first = face.tongue[0], n = face.tongue[1];
        double[][] parts = new double[n][13];   // for each corner x, y, depth, and how far it is in front of the face; then the size
        double[] xy = new double[2];
        for (int t = 0; t < n; t++) {
            double[] q = parts[t];
            for (int j = 0; j < 3; j++) { int p = face.triangles[(first + t) * 3 + j] * 3; seen(cur, p, xy); q[j * 4] = xy[0]; q[j * 4 + 1] = xy[1]; q[j * 4 + 2] = depth(cur, p); q[j * 4 + 3] = cur[p + 2]; }
            q[12] = (q[4] - q[0]) * (q[9] - q[1]) - (q[8] - q[0]) * (q[5] - q[1]);
        }
        for (int i = skin[0]; i < skin[0] + skin[1]; i++) {
            seen(pos, i * 3, xy);
            double z = depth(pos, i * 3), shown = 1;
            for (double[] q : parts) if (abs(q[12]) > 1e-9) {
                double x = xy[0] - q[0], y = xy[1] - q[1], v = (x * (q[9] - q[1]) - (q[8] - q[0]) * y) / q[12], u = ((q[4] - q[0]) * y - x * (q[5] - q[1])) / q[12];
                if (v >= -0.25 && u >= -0.25 && v + u <= 1.25 && z < q[2] + v * (q[6] - q[2]) + u * (q[10] - q[2]) && q[3] + v * (q[7] - q[3]) + u * (q[11] - q[3]) > front) { shown = 0; break; }
            }
            visible[i] += (shown - visible[i]) * k;
        }
    }

    private double depth(double[] a, int i) { return turnedBy[2] * a[i] + turnedBy[5] * a[i + 1] + turnedBy[8] * a[i + 2]; }

    private void seen(double[] a, int i, double[] out) {
        double[] R = turnedBy;
        double s = CAMERA / (CAMERA - (R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2]));
        out[0] = (R[0] * a[i] + R[3] * a[i + 1] + R[6] * a[i + 2]) * s; out[1] = (R[1] * a[i] + R[4] * a[i + 1] + R[7] * a[i + 2]) * s;
    }

    private void turnEye(int side, double x0) {   // every eyeball dot sits on a ball that turns behind the lids
        int[] g = face.groups.get(side == 0 ? "eyeR" : "eyeL");
        double[] ball = face.balls[side], P = face.positions;
        double bx = ball[0] / 1000, by = ball[1] / 1000, r = ball[2] / 1000, a = x0 * LOOK_X, b = eyes[1] * LOOK_Y, ca = cos(a), sa = sin(a), cb = cos(b), sb = sin(b);
        for (int i = g[0] * 3; i < (g[0] + g[1]) * 3; i += 3) {
            double x = (P[i] - bx) / r, y = (P[i + 1] - by) / r, z = sqrt(max(0, 1 - x * x - y * y)), y1 = y * cb + z * sb, z1 = z * cb - y * sb;
            pos[i] = P[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = P[i + 1] + r * (y1 - y); pos[i + 2] = P[i + 2] + r * (z1 * ca - x * sa - z);
        }
    }

    // For some animations: the face pulled out to a flat square.
    private void flatten() {
        double[] P = face.positions, lo = new double[48], hi = new double[48];
        double low = 1e9, high = -1e9;
        for (int i = 0; i < N; i++) { low = min(low, P[i * 3 + 1]); high = max(high, P[i * 3 + 1]); }
        for (int i = 0; i < N; i++) { int r = min(47, (int) ((P[i * 3 + 1] - low) / (high - low) * 48)); lo[r] = min(lo[r], P[i * 3]); hi[r] = max(hi[r], P[i * 3]); }
        for (int i = 0; i < N; i++) {
            double y = (P[i * 3 + 1] - low) / (high - low), f = clamp(y * 48 - 0.5, 0, 48 - 1.001);
            int r = (int) f;
            double a = lo[r] + (lo[r + 1] - lo[r]) * (f - r), b = hi[r] + (hi[r + 1] - hi[r]) * (f - r);
            flatX[i] = clamp((P[i * 3] - a) / max(0.05, b - a) * 2 - 1, -1, 1); flatY[i] = y * 2 - 1;
        }
    }

    // ---- The picture

    /** Works out the dots for a picture of this size and returns how many there are. Read them with dot(). */
    public int dots(int width, int height) {
        aspect = (double) width / height;
        if (gone && act == null) return 0;
        double[] R = turnedBy, C = face.colors, F = face.normals;
        double fit = min(1, aspect / 0.98), tall = 1 / (0.76 * zoom * fit), px = 0.92 * fit * zoom * height * dotSize, scale = 0.76 * fit * zoom;
        int dye = mode.equals("photo") ? 0 : mode.equals("depth") ? 2 : 1, n = 0;
        Face.Move m = act == null ? null : act.move;
        double[][] s = slots;
        if (m != null) {
            double k = act.length > 0 ? min(1, act.t / act.length) : 1;
            double[] v = Programs.once(m, act.way.equals("enter") ? 1 - k : k, act.clock, tall * aspect, tall);
            if (s.length < m.slots) { s = slots = Arrays.copyOf(s, m.slots); for (int i = 0; i < s.length; i++) if (s[i] == null) s[i] = new double[N]; }
            for (int i = 0; i < N; i++) {
                double x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2];
                s[6][i] = x; s[7][i] = y;
                if (m.view) { double t = x, u = y, q = a, r = b; x = R[0] * t + R[3] * u + R[6] * z; y = R[1] * t + R[4] * u + R[7] * z; z = R[2] * t + R[5] * u + R[8] * z; a = R[0] * q + R[3] * r + R[6] * c; b = R[1] * q + R[4] * r + R[7] * c; c = R[2] * q + R[5] * r + R[8] * c; }
                s[0][i] = x; s[1][i] = y; s[2][i] = z; s[3][i] = a; s[4][i] = b; s[5][i] = c;
                s[8][i] = i * 0.61803398875 % 1; s[9][i] = i * 0.7548776662 % 1; s[10][i] = i * 0.5698402910 % 1; s[11][i] = flatX[i]; s[12][i] = flatY[i];
            }
            Programs.each(m, v, s, N);
        }
        if (dots.length < N * PER_DOT) { dots = new double[N * PER_DOT]; order = new long[N]; }
        double[] g = new double[15], rgb = new double[3];
        for (int i = 0; i < N; i++) {
            double alive = visible[i];
            if (alive < 0.05) continue;
            double x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2], deep = z, fade = 1, glow = 0, grow = 1, loose = 0, dyed = 0, even = 0;
            if (m != null) {
                for (int j = 0; j < 15; j++) g[j] = m.out[j] >= 0 ? s[m.out[j]][i] : j < 6 ? s[j][i] : j == 6 || j == 8 || j > 11 ? 1 : 0;
                x = g[0]; y = g[1]; z = g[2]; a = g[3]; b = g[4]; c = g[5]; fade = g[6]; glow = g[7]; grow = g[8]; loose = g[9]; dyed = g[10]; even = g[11];
            }
            if (m == null || !m.view) { double t = x, u = y, q = a, r = b; x = R[0] * t + R[3] * u + R[6] * z; y = R[1] * t + R[4] * u + R[7] * z; z = R[2] * t + R[5] * u + R[8] * z; a = R[0] * q + R[3] * r + R[6] * c; b = R[1] * q + R[4] * r + R[7] * c; c = R[2] * q + R[5] * r + R[8] * c; }
            double w = CAMERA - z;
            if (w < 0.1) continue;
            double close = CAMERA / w, lum = min(1, own[i] * lift) * (1 - even) + 0.72 * even, facing = (c * w - a * x - b * y) / sqrt(x * x + y * y + w * w) * (1 - loose) + loose;
            double alpha = clamp(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(alive, 0, 0.6);
            if (alpha < 0.12) continue;
            double bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * light[i] * (1 + glow), D = dye == 2 ? ramp(deep, -0.75, 0.8) : 0;
            for (int j = 0; j < 3; j++) {
                double q = dye == 0 ? pow(C[i * 3 + j], 0.96) * 1.12 + 0.035 : dye == 1 ? mono[j] * (0.16 + 1.05 * lum) : (D < 0.5 ? far[j] + (half(j) - far[j]) * D * 2 : half(j) + (near[j] - half(j)) * (D * 2 - 1)) * (0.5 + 0.75 * lum);
                if (dyed != 0) q += (g[12 + j] * (0.3 + 0.85 * lum) - q) * dyed;
                rgb[j] = clamp(q * bright, 0, 1);
            }
            int o = n * PER_DOT;
            dots[o] = (x * close * scale / aspect + 1) * width / 2; dots[o + 1] = (1 - y * close * scale) * height / 2;
            dots[o + 2] = max(1, px * close * grow * face.sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive));
            dots[o + 3] = rgb[0]; dots[o + 4] = rgb[1]; dots[o + 5] = rgb[2]; dots[o + 6] = alpha; dots[o + 7] = z;
            order[n] = (long) ((z + 100) * 1e6) << 24 | n; n++;   // those at the back come first
        }
        Arrays.sort(order, 0, n);
        return n;
    }

    /** One dot of the last dots() call: 0 x, 1 y, 2 size in pixels, 3 red, 4 green, 5 blue, 6 opacity from 0 to 1. The dots at the back come first. */
    public double dot(int number, int what) { return dots[(int) (order[number] & 0xffffff) * PER_DOT + what]; }

    /** Draws the face into a picture of width x height pixels, each 0xAARRGGBB with the colours already multiplied by the opacity. */
    public void paint(int width, int height, int[] pixels) {
        int n = dots(width, height);
        double[] g = background;
        Arrays.fill(pixels, 0, width * height, g == null ? 0 : 0xff000000 | (int) round(g[0] * 255) << 16 | (int) round(g[1] * 255) << 8 | (int) round(g[2] * 255));
        for (int k = 0; k < n; k++) {
            int o = (int) (order[k] & 0xffffff) * PER_DOT;
            double x = dots[o], y = dots[o + 1], half = dots[o + 2] / 2, r = dots[o + 3] * 255, gr = dots[o + 4] * 255, b = dots[o + 5] * 255, alpha = dots[o + 6];
            int x0 = max(0, (int) floor(x - half)), x1 = min(width - 1, (int) ceil(x + half)), y0 = max(0, (int) floor(y - half)), y1 = min(height - 1, (int) ceil(y + half));
            for (int v = y0; v <= y1; v++) for (int u = x0; u <= x1; u++) {
                double dx = (u + 0.5 - x) / half, dy = (v + 0.5 - y) / half, d = dx * dx + dy * dy;
                if (d >= 1) continue;
                double a = d < 0.6084 ? alpha : alpha * (1 - ramp(sqrt(d), 0.78, 1)), rest = 1 - a;
                int i = v * width + u, p = pixels[i];
                pixels[i] = (int) (255 * a + (p >>> 24) * rest + 0.5) << 24 | (int) (r * a + (p >> 16 & 255) * rest + 0.5) << 16 | (int) (gr * a + (p >> 8 & 255) * rest + 0.5) << 8 | (int) (b * a + (p & 255) * rest + 0.5);
            }
        }
    }
}
