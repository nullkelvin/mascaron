import Foundation

private let camera = 5.2, lookX = 0.46, lookY = 0.4, perDot = 8

/// The colours of the dots: one colour, those of the photo, or by depth.
public enum DotMode: String, Sendable { case mono, photo, depth }
public enum Side: String, Sendable { case left, right, both }

/// Moves a face over time. Call step() for every frame, then paint().
public final class Player {
    public let face: Face, reader: Reader
    public var mode = DotMode.mono
    /// Colours from 0 to 1. A background of nil is see-through.
    public var mono = [0.80, 0.93, 0.92], near = [1, 0.80, 0.62], far = [0.16, 0.36, 0.44], background: [Double]?
    /// A colour halfway between near and far for depth mode, or nil for none.
    public var mid: [Double]?
    public var zoom = 1.0, dotSize = 1.0, idle = 1.0, sway = true, blinks = true, glances = true
    /// The names that express() takes.
    public var expressions: [String] { face.names }
    /// The names for enter(), exit() and animate().
    public var animations: [String] { face.moveNames }

    private struct Lid { let side: Side, hold: Double; var at = 0.0 }
    private struct Act { let move: Move, exits: Bool, enters: Bool, length: Double; var t = 0.0, clock = 0.0, speed = 1.0 }
    private struct Small { let hold, rise, fall, size: Double, pose: [Double], nod: Double; var at = 0.0 }

    private let S: Int, N: Int
    private var seed: Int
    let pos: Numbers, visible: Numbers, light: Numbers
    var turnedBy = [Double](repeating: 0, count: 9)
    private let cur: Numbers, flatU: Numbers, flatV: Numbers, own: Numbers
    private var base: [Double], weights: [Double], light0: [Double] = [], part: [UInt8], middle = [0.0, 0, 0], apart = 0.0, lift = 1.0
    private var head = [0.0, 0, 0], eyes = [0.0, 0, 0], swayed = [0.0, 0]
    private var yaw = 0.0, pitch = 0.0, clock = 0.0, since = 0.0, tourLeft = 0.0, lineAt = 0.0, heard = 0.0, quiet = 0.0, nextBlink = 1.8, nextGlance = 1.2, aspect = 1.0
    private var back: [Double]?, lookAt: [Double]?, spot: [Double]?, custom: [Double]?, held: [Double]?, glance = [0.0, 0], seat = [0.0, 0, 0]
    private var touched = false, loop = false, hearing = false, gone = false, covered = false, expression = "neutral", tour = -1, line: Line?, sound: (() -> Double)?, lids: [Lid] = [], act: Act?, waiting: Act?
    private var lifeT = 0.0, lifeNext = 0.0, lifeShift = 0.0, phase: [Double] = [], at = [0.0, 0, 0], speed = [0.0, 0, 0], running: [Small] = []
    private var slots: [Numbers] = [], order: [Int32] = [], depth: Numbers, table: Numbers
    private let blinkL, blinkR, lidsUp, lidsDown, mouthClose, jawOpen, lipsShut, lowerLipUp, tongueShow: Int, wide, smile, sneer, inner, outer: [Int]

    /// The same seed, from 1 to 2147483646, gives the same blinks and small movements.
    public init(_ face: Face, seed: Int? = nil, mode: DotMode = .mono) {
        self.face = face; self.mode = mode; reader = Reader(face); S = face.shapes.count; N = face.count; self.seed = seed ?? Int.random(in: 1...2147483645)
        func find(_ n: String) -> Int { face.shapes.firstIndex(of: n) ?? -1 }
        func both(_ n: String) -> [Int] { [find(n + "L"), find(n + "R")] }
        blinkL = find("blinkL"); blinkR = find("blinkR"); lidsUp = find("lidsUp"); lidsDown = find("lidsDown"); mouthClose = find("mouthClose"); jawOpen = find("jawOpen"); lipsShut = find("lipsShut"); lowerLipUp = find("lowerLipUp"); tongueShow = find("tongueShow")
        wide = both("eyeWide"); smile = both("smile"); sneer = both("sneer"); inner = both("browInner"); outer = both("browOuter")
        pos = Numbers(face.positions); visible = Numbers(N, 1); light = Numbers(N, 1); cur = Numbers(face.points); flatU = Numbers(N); flatV = Numbers(N); own = Numbers(N); depth = Numbers(N); table = Numbers(N * perDot)
        base = [Double](repeating: 0, count: S); weights = base; part = [UInt8](repeating: 0, count: N); order = [Int32](repeating: 0, count: N)
        light0 = lit()
        phase = (0..<12).map { _ in between(0, 6.28) }
        lifeNext = between(0.8, 1.8); lifeShift = between(1.5, 3)
        for k in 0..<2 {   // 1: lid shadow, 2: the clean eyeball under it
            let g = face.groups[k == 0 ? "eyeR" : "eyeL"]!
            for i in g[0]..<g[0] + face.shadow[k] { part[i] = 1 }
            for i in g[0] + g[1] - face.under[k]..<g[0] + g[1] { part[i] = 2 }
        }
        let r = face.balls[0], l = face.balls[1]
        middle = [(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35]; apart = (l[0] - r[0]) / 2000
        flatten()
        for i in 0..<N { own[i] = face.colors[i * 3] * 0.3 + face.colors[i * 3 + 1] * 0.59 + face.colors[i * 3 + 2] * 0.11 }
        let bright = stride(from: 0, to: face.groups["skin"]![1], by: 7).map { own[$0] }.sorted()
        lift = clamp(0.66 / max(0.05, bright[Int(Double(bright.count) * 0.8)]), 0.85, 2.6)
        turnedBy = rotation(0, 0, 0)
    }

    private func random() -> Double { seed = seed * 48271 % 2147483647; return Double(seed) / 2147483647 }
    private func between(_ a: Double, _ b: Double) -> Double { a + random() * (b - a) }

    // MARK: What you can tell it

    /// An expression: see expressions. It stays until the next one, also while the face talks.
    public func express(_ name: String) {
        precondition(expressions.contains(name), "Unknown expression \"\(name)\". Try: \(expressions.joined(separator: ", "))")
        if tour >= 0 || loop { stop() }
        begin(name)
    }
    public enum Demo: String { case auto, talk }
    /// Shows what the face can do: auto goes through everything, talk repeats a sample speech.
    public func demo(_ name: Demo = .auto) {
        stop()
        if name == .talk { speech() } else { tour = 0; perform() }
    }
    private func begin(_ name: String) { expression = name; custom = nil; since = 0 }
    private func speech() { begin("neutral"); line = reader.cues((try? reader.ipa(face.text, "en")) ?? "", 1); lineAt = 0; loop = true }
    private func perform() { let (name, seconds) = face.tour[tour]; tourLeft = seconds; hush(); if name == "talk" { speech() } else { begin(name) } }

    /// Your own mix of shapes, such as ["smile": 0.6, "browOuterL": 1].
    public func shape(_ mix: [String: Double]) {
        express("neutral")
        var c = [Double](repeating: 0, count: S)
        for (name, v) in mix {
            let found = face.shapes.contains(name) ? [name] : [name + "L", name + "R"].filter { face.shapes.contains($0) }
            precondition(!found.isEmpty, "Unknown shape \"\(name)\"")
            for n in found { c[face.shapes.firstIndex(of: n)!] += v }
        }
        custom = c
    }
    public func blink() { lids.append(Lid(side: .both, hold: 0.05)) }
    /// Left or right, as the person sees it.
    public func wink(_ side: Side = .right) { lids.append(Lid(side: side, hold: 0.28)) }
    /// Turns the eyes: right and up, -1 to 1.
    public func look(_ x: Double, _ y: Double = 0) { spot = nil; lookAt = [clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)]; since = 0 }
    /// Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves.
    public func follow(_ x: Double, _ y: Double) { lookAt = nil; spot = [x, y] }
    /// The eyes wander by themselves again, after look() or follow().
    public func lookAround() { if lookAt != nil { since = 0 }; lookAt = nil; spot = nil }

    private func add(_ to: inout [Double], _ pairs: [Double], _ k: Double) { for i in stride(from: 0, to: pairs.count, by: 2) { to[Int(pairs[i])] += pairs[i + 1] * k } }

    /// Holds one of the 22 mouth shapes, for live speech.
    public func viseme(_ id: Int, _ strength: Double = 1) {
        if tour >= 0 || loop { express("neutral") }
        hush(); since = 0
        let v = face.visemes[id]
        var h = [Double](repeating: 0, count: S)
        add(&h, v.pose, strength * (v.to.isEmpty ? 1 : 0.5)); add(&h, v.to, strength * 0.5)
        held = h
    }
    /// Lets go of the mouth shape.
    public func releaseMouth() { held = nil }
    /// The number of a mouth shape from a name such as "PP" or a phonetic letter.
    public func viseme(named name: String) -> Int? { (face.visemeNames[name.lowercased()] as? NSNumber)?.intValue ?? face.ipa[name].map { Int($0[0]) } }

    /// Moves the lips with a voice: mouth shapes with their times in seconds, as speech synthesizers give them, in order.
    /// With a clock, a function that says how far your sound is in seconds, the lips follow it, wait for it, and pause and end with it.
    public func speak(_ timed: [(viseme: Int, at: Double)], length: Double = 0, clock: (() -> Double)? = nil) {
        let none = Line(list: [], length: 0)
        talk(reader.timed(timed.map { (reader.piece($0.viseme, none), $0.at) }, length)); sound = clock
    }
    /// The same with phonetic text: one letter, a whole word, or marks and pauses between them. Names such as "PP" work too.
    public func speak(_ timed: [(sound: String, at: Double)], length: Double = 0, clock: (() -> Double)? = nil) {
        var before = Line(list: [], length: 0)
        talk(reader.timed(timed.map { before = reader.piece($0.sound, before); return (before, $0.at) }, length)); sound = clock
    }
    /// Adds a language to mime(), from a .lang file or its bytes. Returns its code.
    @discardableResult public func learn(contentsOf url: URL) throws -> String { try learn(Data(contentsOf: url)) }
    @discardableResult public func learn(_ data: Data) throws -> String { try reader.learn(data) }
    /// The languages that mime() can read now. English is always there.
    public var languages: [String] { reader.languages.map(\.code) }
    /// Moves the lips to a text. It makes no sound. The language is "en" or one from learn(), or "ipa" for any language in the phonetic alphabet.
    /// If your voice doesn't tell the times that speak() needs, the lips can still go along with it: pass its length in seconds, and a clock as for speak().
    public func mime(_ text: String, _ lang: String = "auto", rate: Double = 1, length: Double = 0, clock: (() -> Double)? = nil) throws {
        talk(reader.cues(lang == "ipa" ? text : try reader.ipa(text, lang), rate).fit(length)); sound = clock
    }
    private func talk(_ l: Line) {
        if tour >= 0 || loop { express("neutral") }
        hush(); held = nil; line = l; lineAt = 0; heard = 0; quiet = 0
    }
    private func hush() { line = nil; sound = nil; loop = false }
    /// Ends the speech, a held mouth shape or a demo.
    public func stop() { hush(); held = nil; tour = -1 }
    public var speaking: Bool { line != nil }
    /// How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face.
    public var mouthOpen: Double { clamp(weights[jawOpen] - weights[mouthClose], 0, 1) }
    /// How strong a shape is now, by the names that shape() takes. Without L or R it is the average of both sides.
    public func weight(_ name: String) -> Double {
        let found = (face.shapes.contains(name) ? [name] : [name + "L", name + "R"]).compactMap { face.shapes.firstIndex(of: $0) }
        precondition(!found.isEmpty, "Unknown shape \"\(name)\"")
        return found.reduce(0) { $0 + weights[$1] } / Double(found.count)
    }

    /// Turns the head: left and right, up and down, in radians.
    public func turn(_ yaw: Double, _ pitch: Double = 0, smoothly: Bool = true) {
        let to = [clamp(yaw, -1.15, 1.15), clamp(pitch, -0.7, 0.7)]
        touched = true; back = smoothly ? to : nil; since = 0
        if !smoothly { self.yaw = to[0]; self.pitch = to[1] }
    }

    /// The dots arrive, leave or play in place: see animations.
    public func enter(_ name: String = "gather", seconds: Double? = nil) { start(name, "enter", seconds) }
    public func exit(_ name: String = "burst", seconds: Double? = nil) { if !leaving { start(name, "exit", seconds) } }
    public func animate(_ name: String, seconds: Double? = nil) {
        let way = face.moves[name]?.group ?? "fun"
        if way != "enter" && leaving { start("dissolve", "enter", 0.5) }
        start(name, way, seconds)
    }
    private var leaving: Bool { (waiting ?? act)?.exits ?? gone }
    private func start(_ name: String, _ way: String, _ seconds: Double?) {
        guard let m = face.moves[name] else { preconditionFailure("Unknown animation \"\(name)\". Try: \(animations.joined(separator: ", "))") }
        let next = Act(move: m, exits: way == "exit", enters: way == "enter", length: seconds ?? m.seconds)
        if let a = act { waiting = next; act!.speed = max(a.speed, (a.length - a.t) / 0.3) } else { run(next) }
    }
    private func run(_ a: Act) { act = a; gone = a.exits }

    // MARK: One moment further

    /// Moves everything on by some seconds.
    public func step(_ dt: Double) {
        if var a = act {
            a.t += dt * a.speed; a.clock += dt; act = a
            if a.t >= a.length { let next = waiting; act = nil; waiting = nil; if let n = next { run(n) } }
        }
        if sway && !touched {
            clock += dt
            yaw += (sin(clock * 0.55) * 0.5 - yaw) * min(1, dt * 3); pitch += (sin(clock * 0.37) * 0.1 - pitch) * min(1, dt * 3)
        } else if let b = back {
            let k = 1 - exp(-dt * 5)
            yaw += (b[0] - yaw) * k; pitch += (b[1] - pitch) * k
            if abs(b[0] - yaw) + abs(b[1] - pitch) < 1e-3 { back = nil }
        }
        behave(dt)
        deform(1 - exp(-dt * 45))
    }

    private func mouthAt(_ t: Double, _ line: Line) -> ([Double], Int) {   // neighbouring shapes blend, firm ones win
        var out = [Double](repeating: 0, count: S), total = 0.0, stress = 0
        for c in line.list {
            if c.to < t - 0.16 { continue }
            if c.from > t + 0.16 { break }
            let v = face.visemes[c.id], d = t < c.from ? c.from - t : t > c.to ? t - c.to : 0
            let w = v.hold * exp(-(d / 0.05) * (d / 0.05)), g = v.to.isEmpty ? 0 : clamp(((t - c.from) / max(1e-9, c.to - c.from) - 0.3) / 0.5, 0, 1)
            add(&out, v.pose, (1 - g) * c.strength * w); add(&out, v.to, g * c.strength * w)
            total += w
            if d == 0 && c.stress > 0 { stress = c.stress }
        }
        if total < 0.02 { out = [Double](repeating: 0, count: S); out[lipsShut] = 0.4; return (out, 0) }
        return (out.map { $0 / max(total, 0.6) }, stress)
    }
    private func drift(_ i: Int) -> Double { 0.55 * sin(lifeT * 0.43 + phase[i]) + 0.3 * sin(lifeT * 0.97 + phase[i + 4]) + 0.15 * sin(lifeT * 2.2 + phase[i + 8]) }

    // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
    private func living(_ dt: Double, _ strength: Double, _ quiet: Bool, _ target: inout [Double]) -> (Bool, [Double]) {
        lifeT += dt; lifeShift -= dt; lifeNext -= dt
        var blink = false, nod = 0.0
        if lifeShift <= 0 {
            let to = [between(-0.085, 0.085), between(-0.045, 0.05), between(-0.06, 0.06)]
            blink = abs(to[0] - seat[0]) > 0.07 && random() < 0.6
            seat = to; lifeShift = between(2.2, 6.5)
        }
        for i in 0..<3 { speed[i] += ((seat[i] - at[i]) * 14 - speed[i] * 6.4) * dt; at[i] += speed[i] * dt }
        let breath = sin(lifeT * 1.55 + 0.35 * sin(lifeT * 0.31))
        if lifeNext <= 0 {
            let able = face.habits.filter { !(quiet && $0.rest) }
            var r = random() * able.reduce(0) { $0 + $1.often }, h = able[0]
            for x in able { r -= x.often; if r <= 0 { h = x; break } }
            let hold = between(h.from, h.to), rise = between(0.14, 0.32), fall = between(0.3, 0.7), size = between(0.65, 1.2), pose = h.sided && random() >= 0.5 ? h.right : h.left
            running.append(Small(hold: hold, rise: rise, fall: fall, size: size, pose: pose, nod: between(-0.012, 0.018)))
            lifeNext = between(0.7, 3.4)
            if random() < 0.2 { lifeNext += 2 }
        }
        for k in 0..<2 { target[sneer[k]] += 0.05 * max(0, breath) * strength; target[inner[k]] += (0.05 + 0.05 * drift(3)) * strength; target[outer[k]] += (0.05 + 0.05 * drift(2)) * strength }
        for i in running.indices {
            running[i].at += dt
            let h = running[i], k = ramp(h.at, 0, h.rise) * (1 - ramp(h.at, h.rise + h.hold, h.rise + h.hold + h.fall)) * h.size
            add(&target, h.pose, k * strength); nod += h.nod * k
        }
        running.removeAll { $0.at >= $0.rise + $0.hold + $0.fall }
        return (blink, [(at[0] + 0.02 * drift(0)) * strength, (at[1] + 0.012 * drift(1) + 0.007 * breath + nod) * strength, (at[2] + 0.014 * drift(2)) * strength])
    }

    // How far the line is: by its own time, or as far as its sound.
    private func hear(_ dt: Double, _ l: Line) {
        hearing = true
        if let sound = sound {
            let told = sound(), now = told > 0 ? told : 0
            if now != heard {
                if now == 0 { hush(); return }   // back at the start: the sound has ended
                heard = now; lineAt = now; quiet = 0
            } else if now > 0 { quiet += dt; if quiet < 0.25 { lineAt += dt } }   // many players only tell their place now and then
            hearing = now > 0 && quiet < 0.25   // waiting, paused or over: the mouth rests
            if now > 0 && !hearing && now > (l.list.last?.from ?? 0) - 0.3 { hush(); return }
        } else { lineAt += dt }
        if lineAt >= l.length { if loop { lineAt = 0 } else { hush() } }
    }

    private func behave(_ dt: Double) {
        since += dt
        if tour >= 0 { tourLeft -= dt; if tourLeft <= 0 { tour = (tour + 1) % face.tour.count; perform() } }
        let e = face.expressions[expression]!, moving = e.moving && custom == nil
        var target = custom ?? [Double](repeating: 0, count: S), turn = [0.0, 0, 0], look: [Double]?
        if custom == nil {
            let v = e.run(since), n = e.shapes.count, o = e.out
            for i in 0..<n { target[e.shapes[i]] = v[o[i]] }
            for i in 0..<3 where o[n + i] >= 0 { turn[i] = v[o[n + i]] }
            if o[n + 3] >= 0 { look = [v[o[n + 3]], v[o[n + 4]]] }
        }
        if let l = line { hear(dt, l) }
        let talks = line != nil && hearing, busy = talks || held != nil || custom != nil || expression != "neutral"
        var quick = moving ? 20.0 : 9, said = held, stress = 0
        if talks, let l = line { let m = mouthAt(lineAt + 0.02, l); said = m.0; stress = m.1 }
        if let m = said { for i in 0..<S { target[i] = target[i] * 0.6 + m[i] }; quick = 55 }
        if talks {
            let s = lineAt, beat = stress == 2 ? 1.0 : 0
            for k in 0..<2 { target[outer[k]] += 0.05 + 0.25 * beat; target[inner[k]] += 0.05 + 0.18 * beat }
            turn[0] += 0.05 * sin(s * 1.1) + 0.02 * sin(s * 2.7); turn[1] += 0.035 * sin(s * 2.1) + (stress > 0 ? 0.012 : 0); turn[2] += 0.03 * sin(s * 0.8)
        }
        var drifted = [0.0, 0, 0]
        if idle > 0 {
            let strength = min(2, idle) * (talks ? 0.7 : moving ? 0.4 : expression == "neutral" || custom != nil ? 1 : 0.75)
            var extra = [Double](repeating: 0, count: S)
            let now = living(dt, strength, busy, &extra), tone = talks ? 1 : 1 + 0.07 * strength * drift(1)
            drifted = now.1
            for i in 0..<S { target[i] = target[i] * tone + extra[i] }
            for i in 0..<3 { turn[i] += drifted[i] }
            if now.0 && blinks { blink(); nextBlink = max(nextBlink, 1.2) }
        }
        if blinks { nextBlink -= dt; if nextBlink <= 0 { blink(); nextBlink = random() < 0.15 ? 0.35 : 2 + random() * 3.5 } }
        var shutL = 0.0, shutR = 0.0, squeeze = 0.0, left = false
        lids = lids.compactMap { given in
            var l = given
            l.at += dt
            let end = 0.075 + l.hold, v = l.at < 0.075 ? l.at / 0.075 : l.at < end ? 1 : 1 - (l.at - end) / 0.15
            if v <= 0 && l.at > end { return nil }
            let k = v * v * (3 - 2 * v)
            if l.side == .left { left = true } else { shutR = max(shutR, k) }
            if l.side != .right { shutL = max(shutL, k) }
            if l.side != .both { squeeze = max(squeeze, k) }
            return l
        }
        if glances {
            nextGlance -= dt
            if nextGlance <= 0 {
                let away = random() < (talks ? 0.45 : 0.25), side = random() < 0.5 ? -1.0 : 1, x = random(), y = random()
                glance = away ? [side * (0.25 + x * 0.3), (y - 0.4) * 0.4] : [(x - 0.5) * 0.1, (y - 0.5) * 0.08]
                nextGlance = away ? 0.4 + random() * 0.8 : 0.7 + random() * 2.4
            }
        }
        if talks { look = nil }
        let wander = glances ? glance : [0, 0], rolling = expression == "eyeroll" && look != nil && hypot(look![0], look![1]) > 0.02
        let goal = spot != nil && !rolling ? eyesTo(spot!) : nil
        var gaze = (0..<2).map { i -> Double in if let g = goal { return g.eyes[i] + wander[i] * 0.06 }; if let l = lookAt { return l[i] }; if let l = look { return l[i] + wander[i] * 0.15 }; return wander[i] }
        for i in 0..<2 { swayed[i] += (drifted[i] - swayed[i]) * (1 - exp(-dt * 5)) }
        if goal == nil && lookAt == nil { gaze[0] -= swayed[0] / lookX; gaze[1] += swayed[1] / lookY }
        if let g = goal { turn[0] += clamp(g.body[0] * 0.3, -0.4, 0.4); turn[1] -= clamp(g.body[1] * 0.3, -0.3, 0.3) }
        eyes[2] += ((goal?.meet ?? 0) - eyes[2]) * (1 - exp(-dt * 12))
        let jump = 1 - exp(-dt * (expression == "eyeroll" || expression == "bored" ? 16 : 32))
        for i in 0..<2 { eyes[i] += (gaze[i] - eyes[i]) * jump }
        if squeeze > 0 { target[smile[left ? 0 : 1]] += 0.4 * squeeze }
        target[lidsUp] = max(0, eyes[1]) * 0.9; target[lidsDown] = max(0, -eyes[1]) * (goal != nil ? 0.42 : 0.9)
        let ease = 1 - exp(-dt * quick), soft = 1 - exp(-dt * 9)
        var w = weights
        for i in 0..<S {
            let lid = i == blinkL || i == blinkR, rate = i == lidsUp || i == lidsDown ? jump : face.mouth[i] == 1 || lid && moving ? ease : soft
            base[i] += (target[i] - base[i]) * rate
            w[i] = lid ? max(base[i], i == blinkL ? shutL : shutR) : base[i]
        }
        w[mouthClose] = w[jawOpen] * clamp(max(w[lipsShut], w[lowerLipUp]), 0, 1)   // lips that have to meet do so whatever the jaw is doing
        w[wide[0]] *= 1 - shutL; w[wide[1]] *= 1 - shutR; w[lidsUp] *= 1 - max(shutL, shutR); w[lidsDown] *= 1 - max(w[blinkL], w[blinkR], 0)
        weights = w
        for i in 0..<3 { head[i] += (turn[i] - head[i]) * (1 - exp(-dt * (moving && since > 0.5 ? 14 : 5))) }
    }

    private func eyesTo(_ spot: [Double]) -> (eyes: [Double], meet: Double, body: [Double]) {
        let fit = min(1, aspect / 0.98), s = (camera - 1.5) / (camera * zoom * 0.76 * fit), goal = [spot[0] * aspect * s, spot[1] * s, 1.5], p = middle
        func way(_ R: [Double]) -> [Double] {
            let d = (0..<3).map { goal[$0] - (R[$0] * p[0] + R[3 + $0] * p[1] + R[6 + $0] * p[2]) }, v = (0..<3).map { R[$0 * 3] * d[0] + R[$0 * 3 + 1] * d[1] + R[$0 * 3 + 2] * d[2] }, z = max(0.05, v[2])
            return [atan2(v[0], z), atan2(v[1], hypot(v[0], z))]
        }
        func soft(_ v: Double, _ m: Double) -> Double { let k = abs(v / m); return (v < 0 ? -1 : 1) * (k < 0.7 ? k : 0.7 + 0.4 * tanh((k - 0.7) / 0.4)) }
        let now = way(rotation(yaw + head[0], pitch + head[1], head[2])), x = goal[0] - p[0], y = goal[1] - p[1], z = 1.5 - p[2]
        return ([soft(now[0], lookX), soft(now[1], lookY)], 0.3 * atan2(apart, (x * x + y * y + z * z).squareRoot()) / lookX, way(rotation(yaw, pitch, 0)))
    }

    // Column by column: tilt, then turn, then nod.
    private func rotation(_ yaw: Double, _ pitch: Double, _ roll: Double) -> [Double] {
        let cy = cos(yaw), sy = sin(yaw), cp = cos(pitch), sp = sin(pitch), cr = cos(roll), sr = sin(roll)
        return [cy * cr, sp * sy * cr + cp * sr, -cp * sy * cr + sp * sr, -cy * sr, -sp * sy * sr + cp * cr, cp * sy * sr + sp * cr, sy, -sp * cy, cp * cy]
    }

    // MARK: The mesh moves, the dots follow

    private func lit() -> [Double] {   // light on each control point
        let c = cur.p, n = Numbers(cur.count), T = face.triangles
        for t in stride(from: 0, to: T.count, by: 3) {
            let a = T[t] * 3, b = T[t + 1] * 3, d = T[t + 2] * 3
            let ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2]
            var x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx
            if z < 0 { x = -x; y = -y; z = -z }
            n[a] += x; n[a + 1] += y; n[a + 2] += z; n[b] += x; n[b + 1] += y; n[b + 2] += z; n[d] += x; n[d + 1] += y; n[d + 2] += z
        }
        return (0..<cur.count / 3).map { i in
            let x = n[i * 3], y = n[i * 3 + 1], z = n[i * 3 + 2], l = (x * x + y * y + z * z).squareRoot()
            return (x * -0.42 + y * 0.5 + z * 0.76) / (l == 0 ? 1 : l)
        }
    }

    private func deform(_ k: Double) {
        let rest = face.points.p, c = cur.p, B = face.bind.p, P = face.positions.p, pos = self.pos.p, visible = self.visible.p, T = face.triangles
        for i in 0..<cur.count { c[i] = rest[i] }
        for s in 0..<S where abs(weights[s]) >= 0.002 {
            let m = face.pull[s], v = weights[s] / 1000
            for i in stride(from: 0, to: m.count, by: 4) { let p = Int(m[i]) * 3; c[p] += m[i + 1] * v; c[p + 1] += m[i + 2] * v; c[p + 2] += m[i + 3] * v }
        }
        let now = lit(), was = light0
        for i in 0..<N {
            let t = Int(B[i * 3]) * 3, a = T[t], b = T[t + 1], d = T[t + 2], v = B[i * 3 + 1] / 100, q = B[i * 3 + 2] / 100, u = 1 - v - q
            for j in 0..<3 {
                let x = u * (c[a * 3 + j] - rest[a * 3 + j]), y = v * (c[b * 3 + j] - rest[b * 3 + j]), z = q * (c[d * 3 + j] - rest[d * 3 + j])
                pos[i * 3 + j] = P[i * 3 + j] + x + y + z
            }
            let x = u * (now[a] - was[a]), y = v * (now[b] - was[b]), z = q * (now[d] - was[d])
            light[i] = clamp(1 + 1.1 * (x + y + z), 0.5, 1.35)
        }
        turnEye(0, eyes[0] + eyes[2]); turnEye(1, eyes[0] - eyes[2])
        for s in 0..<2 { let g = face.groups[s == 0 ? "lidR" : "lidL"]!; self.visible.fill(g[0], g[0] + g[1], clamp((weights[s == 0 ? blinkR : blinkL] + 0.7 * weights[lidsDown] - 0.15) / 0.5, 0, 1)) }
        // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
        turnedBy = rotation(yaw + head[0], pitch + head[1], head[2])
        let R = turnedBy, turned = clamp((hypot(eyes[0], eyes[1]) - 0.1) / 0.15, 0, 1)
        func seen(_ a: UnsafeMutablePointer<Double>, _ i: Int) -> (Double, Double) {
            let x = a[i], y = a[i + 1], z = a[i + 2], s = camera / (camera - (R[2] * x + R[5] * y + R[8] * z))
            return ((R[0] * x + R[3] * y + R[6] * z) * s, (R[1] * x + R[4] * y + R[7] * z) * s)
        }
        // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
        let lips = face.contours["mouth"]!, front = c[lips.min { c[$0 * 3 + 1] < c[$1 * 3 + 1] }! * 3 + 2]
        let out = face.tongue != nil && tongueShow >= 0 && weights[tongueShow] > 0.01 ? weights[tongueShow] : 0, first = face.tongue.map { Double($0.lowerBound) } ?? .infinity
        for name in ["eyeR", "eyeL", "mouth"] {
            let ring = face.contours[name]!.map { seen(c, $0 * 3) }, g = face.groups[name]!
            for i in g[0]..<g[0] + g[1] {
                let (x, y) = seen(pos, i * 3)
                var inside = false, b = ring.count - 1
                for a in 0..<ring.count { let p = ring[a], q = ring[b]; if (p.1 > y) != (q.1 > y) && x < (q.0 - p.0) * (y - p.1) / (q.1 - p.1) + p.0 { inside.toggle() }; b = a }
                var show = inside ? (part[i] == 1 ? 1 - turned : part[i] == 2 ? turned : 1) : 0
                if B[i * 3] >= first { show = inside || pos[i * 3 + 2] > front ? min(1, out) : 0 }
                visible[i] += (show - visible[i]) * k
            }
        }
        let skin = face.groups["skin"]!
        if out > 0, let tongue = face.tongue {   // hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
            func depth(_ a: UnsafeMutablePointer<Double>, _ i: Int) -> Double { let x = R[2] * a[i], y = R[5] * a[i + 1], z = R[8] * a[i + 2]; return x + y + z }
            struct Part { var x = [0.0, 0, 0], y = [0.0, 0, 0], z = [0.0, 0, 0], ahead = [0.0, 0, 0], size = 0.0 }   // of its corners; ahead: how far they are in front of the face
            struct Flat { let x, y, xb, yb, xd, yd, z, zb, zd, a, ab, ad, size: Double }
            var parts: [Flat] = []
            for t in tongue {
                var q = Part()
                for j in 0..<3 { let p = T[t * 3 + j] * 3, at = seen(c, p); q.x[j] = at.0; q.y[j] = at.1; q.z[j] = depth(c, p); q.ahead[j] = c[p + 2] }
                let xb = q.x[1] - q.x[0], yb = q.y[1] - q.y[0], xd = q.x[2] - q.x[0], yd = q.y[2] - q.y[0], size = xb * yd - xd * yb
                if abs(size) > 1e-9 { parts.append(Flat(x: q.x[0], y: q.y[0], xb: xb, yb: yb, xd: xd, yd: yd, z: q.z[0], zb: q.z[1] - q.z[0], zd: q.z[2] - q.z[0], a: q.ahead[0], ab: q.ahead[1] - q.ahead[0], ad: q.ahead[2] - q.ahead[0], size: size)) }
            }
            for i in skin[0]..<skin[0] + skin[1] {
                let at = seen(pos, i * 3), z = depth(pos, i * 3)
                var shown = 1.0
                for q in parts {
                    let x = at.0 - q.x, y = at.1 - q.y, v = (x * q.yd - q.xd * y) / q.size, u = (q.xb * y - x * q.yb) / q.size
                    if v < -0.25 || u < -0.25 || v + u > 1.25 { continue }
                    if z < q.z + v * q.zb + u * q.zd && q.a + v * q.ab + u * q.ad > front { shown = 0; break }
                }
                visible[i] += (shown - visible[i]) * k
            }
        } else if covered { self.visible.fill(skin[0], skin[0] + skin[1], 1) }
        covered = out > 0
    }

    private func turnEye(_ side: Int, _ x0: Double) {   // every eyeball dot sits on a ball that turns behind the lids
        let g = face.groups[side == 0 ? "eyeR" : "eyeL"]!, ball = face.balls[side], P = face.positions.p, bx = ball[0] / 1000, by = ball[1] / 1000, r = ball[2] / 1000
        let a = x0 * lookX, b = eyes[1] * lookY, ca = cos(a), sa = sin(a), cb = cos(b), sb = sin(b)
        for i in stride(from: g[0] * 3, to: (g[0] + g[1]) * 3, by: 3) {
            let x = (P[i] - bx) / r, y = (P[i + 1] - by) / r, z = max(0, 1 - x * x - y * y).squareRoot(), y1 = y * cb + z * sb, z1 = z * cb - y * sb
            pos[i] = P[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = P[i + 1] + r * (y1 - y); pos[i + 2] = P[i + 2] + r * (z1 * ca - x * sa - z)
        }
    }

    // For some animations: the face pulled out to a flat square.
    private func flatten() {
        let P = face.positions
        var lo = [Double](repeating: 0, count: 48), hi = lo, low = 1e9, high = -1e9
        for i in 0..<N { low = min(low, P[i * 3 + 1]); high = max(high, P[i * 3 + 1]) }
        for i in 0..<N { let r = min(47, Int((P[i * 3 + 1] - low) / (high - low) * 48)); lo[r] = min(lo[r], P[i * 3]); hi[r] = max(hi[r], P[i * 3]) }
        for i in 0..<N {
            let y = (P[i * 3 + 1] - low) / (high - low), f = clamp(y * 48 - 0.5, 0, 48 - 1.001), r = Int(f), a = lo[r] + (lo[r + 1] - lo[r]) * (f - Double(r)), b = hi[r] + (hi[r + 1] - hi[r]) * (f - Double(r))
            flatU[i] = clamp((P[i * 3] - a) / max(0.05, b - a) * 2 - 1, -1, 1); flatV[i] = y * 2 - 1
        }
    }

    // MARK: The picture

    /// Works out the dots for a picture of this size and returns how many there are. Read them with dot().
    @discardableResult public func dots(_ width: Int, _ height: Int) -> Int {
        aspect = Double(width) / Double(height)
        if gone && act == nil { return 0 }
        let W = Double(width), H = Double(height), fit = min(1, aspect / 0.98), tall = 1 / (0.76 * zoom * fit), px = 0.92 * fit * zoom * H * dotSize, scale = 0.76 * fit * zoom
        let r0 = turnedBy[0], r1 = turnedBy[1], r2 = turnedBy[2], r3 = turnedBy[3], r4 = turnedBy[4], r5 = turnedBy[5], r6 = turnedBy[6], r7 = turnedBy[7], r8 = turnedBy[8]
        @inline(__always) func rotate(_ x: Double, _ y: Double, _ z: Double) -> (Double, Double, Double) { (r0 * x + r3 * y + r6 * z, r1 * x + r4 * y + r7 * z, r2 * x + r5 * y + r8 * z) }
        let pos = self.pos.p, C = face.colors.p, F = face.normals.p, visible = self.visible.p, light = self.light.p, own = self.own.p, sizes = face.sizes.p, out = table.p, depth = self.depth.p, m = act?.move, dye = mode
        if let a = act, let m = m {
            let k = a.length > 0 ? min(1, a.t / a.length) : 1, v = m.once.isEmpty ? [a.enters ? 1 - k : k, a.clock, tall * aspect, tall] + m.constants : m.run(a.enters ? 1 - k : k, a.clock, tall * aspect, tall)
            while slots.count < m.slots { slots.append(Numbers(N)) }
            let s = slots.map { $0.p }
            for i in 0..<N {
                var p = (pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]), n = (F[i * 3], F[i * 3 + 1], F[i * 3 + 2])
                s[6][i] = p.0; s[7][i] = p.1
                if m.view { p = rotate(p.0, p.1, p.2); n = rotate(n.0, n.1, n.2) }
                s[0][i] = p.0; s[1][i] = p.1; s[2][i] = p.2; s[3][i] = n.0; s[4][i] = n.1; s[5][i] = n.2
                let j = Double(i)
                s[8][i] = (j * 0.61803398875).truncatingRemainder(dividingBy: 1); s[9][i] = (j * 0.7548776662).truncatingRemainder(dividingBy: 1); s[10][i] = (j * 0.5698402910).truncatingRemainder(dividingBy: 1)
                s[11][i] = flatU[i]; s[12][i] = flatV[i]
            }
            m.run(v, slots, N)
        }
        // where to read each result of the animation; nil keeps the plain value
        let get: [UnsafeMutablePointer<Double>?] = m.map { m in (0..<15).map { m.out[$0] >= 0 ? slots[m.out[$0]].p : $0 < 6 ? slots[$0].p : nil } } ?? []
        let near = self.near, far = self.far, mono = self.mono, lift = self.lift, mid = self.mid ?? (0..<3).map { (near[$0] + far[$0]) / 2 }
        var n = 0
        for i in 0..<N {
            let alive = visible[i]
            if alive < 0.05 { continue }
            var p = (pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]), q = (F[i * 3], F[i * 3 + 1], F[i * 3 + 2]), fade = 1.0, glow = 0.0, grow = 1.0, loose = 0.0, dyed = 0.0, even = 0.0
            let deep = p.2
            if let m = m {
                p = (get[0]![i], get[1]![i], get[2]![i]); q = (get[3]![i], get[4]![i], get[5]![i])
                fade = get[6]?[i] ?? 1; glow = get[7]?[i] ?? 0; grow = get[8]?[i] ?? 1; loose = get[9]?[i] ?? 0; dyed = get[10]?[i] ?? 0; even = get[11]?[i] ?? 0
                if !m.view { p = rotate(p.0, p.1, p.2); q = rotate(q.0, q.1, q.2) }
            } else { p = rotate(p.0, p.1, p.2); q = rotate(q.0, q.1, q.2) }
            let w = camera - p.2
            if w < 0.1 { continue }
            let close = camera / w, lum = min(1, own[i] * lift) * (1 - even) + 0.72 * even, across = (p.0 * p.0 + p.1 * p.1 + w * w).squareRoot(), facing = (q.2 * w - q.0 * p.0 - q.1 * p.1) / across * (1 - loose) + loose
            let alpha = clamp(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(alive, 0, 0.6)
            if alpha < 0.12 { continue }
            let bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * light[i] * (1 + glow), D = dye == .depth ? ramp(deep, -0.75, 0.8) : 0, o = n * perDot
            for j in 0..<3 {
                var c = 0.0
                switch dye {
                case .photo: c = pow(C[i * 3 + j], 0.96) * 1.12 + 0.035
                case .mono: c = mono[j] * (0.16 + 1.05 * lum)
                case .depth: c = (D < 0.5 ? far[j] + (mid[j] - far[j]) * D * 2 : mid[j] + (near[j] - mid[j]) * (D * 2 - 1)) * (0.5 + 0.75 * lum)
                }
                if dyed != 0 { c += ((get[12 + j]?[i] ?? 1) * (0.3 + 0.85 * lum) - c) * dyed }
                out[o + 3 + j] = clamp(c * bright, 0, 1)
            }
            out[o] = (p.0 * close * scale / aspect + 1) * W / 2; out[o + 1] = (1 - p.1 * close * scale) * H / 2
            let size = px * close * grow * sizes[i] * (0.0056 + 0.0040 * lum)
            out[o + 2] = max(1, size * (0.5 + 0.5 * alive)); out[o + 6] = alpha; depth[n] = p.2; n += 1
        }
        sort(n)
        return n
    }

    // From back to front, in one pass over 4096 steps of depth. That is much faster than sorting.
    private func sort(_ n: Int) {
        var count = [Int](repeating: 0, count: 4097), low = 1e9, high = -1e9
        for i in 0..<n { low = min(low, depth[i]); high = max(high, depth[i]) }
        let k = 4095 / max(1e-9, high - low)
        for i in 0..<n { count[Int((depth[i] - low) * k) + 1] += 1 }
        for i in 0..<4096 { count[i + 1] += count[i] }
        for i in 0..<n { let c = Int((depth[i] - low) * k); order[count[c]] = Int32(i); count[c] += 1 }
    }

    /// One dot of the last dots() call: 0 x, 1 y, 2 size in pixels, 3 red, 4 green, 5 blue, 6 opacity from 0 to 1. The dots at the back come first.
    public func dot(_ number: Int, _ what: Int) -> Double { table[Int(order[number]) * perDot + what] }

    /// Draws the face into a picture: 4 bytes per pixel, red, green, blue, opacity, with the colours already multiplied by the opacity.
    public func paint(_ width: Int, _ height: Int, into pixels: UnsafeMutablePointer<UInt8>) {
        let n = dots(width, height), out = table.p, g: [UInt8] = background.map { $0.prefix(3).map { UInt8($0 * 255 + 0.5) } + [255] } ?? [0, 0, 0, 0]
        for i in stride(from: 0, to: width * height * 4, by: 4) { pixels[i] = g[0]; pixels[i + 1] = g[1]; pixels[i + 2] = g[2]; pixels[i + 3] = g[3] }
        for k in 0..<n {
            let o = Int(order[k]) * perDot, x = out[o], y = out[o + 1], half = out[o + 2] / 2, r = out[o + 3] * 255, gr = out[o + 4] * 255, b = out[o + 5] * 255, alpha = out[o + 6]
            let x0 = max(0, Int((x - half).rounded(.down))), x1 = min(width - 1, Int((x + half).rounded(.up))), y0 = max(0, Int((y - half).rounded(.down))), y1 = min(height - 1, Int((y + half).rounded(.up)))
            if x0 > x1 || y0 > y1 { continue }
            for v in y0...y1 {
                for u in x0...x1 {
                    let dx = (Double(u) + 0.5 - x) / half, dy = (Double(v) + 0.5 - y) / half, d = dx * dx + dy * dy
                    if d >= 1 { continue }
                    let a = d < 0.6084 ? alpha : alpha * (1 - ramp(d.squareRoot(), 0.78, 1)), rest = 1 - a, p = pixels + (v * width + u) * 4
                    p[0] = UInt8(r * a + Double(p[0]) * rest + 0.5); p[1] = UInt8(gr * a + Double(p[1]) * rest + 0.5); p[2] = UInt8(b * a + Double(p[2]) * rest + 0.5); p[3] = UInt8(255 * a + Double(p[3]) * rest + 0.5)
                }
            }
        }
    }
    public func paint(_ width: Int, _ height: Int) -> [UInt8] {
        var p = [UInt8](repeating: 0, count: width * height * 4)
        p.withUnsafeMutableBufferPointer { paint(width, height, into: $0.baseAddress!) }
        return p
    }
}
