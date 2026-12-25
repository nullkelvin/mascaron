import Foundation

func clamp(_ v: Double, _ a: Double, _ b: Double) -> Double { v < a ? a : (v > b ? b : v) }
func ramp(_ t: Double, _ a: Double, _ b: Double) -> Double { let k = clamp((t - a) / (b - a), 0, 1); return k * k * (3 - 2 * k) }

public enum MascaronError: Error, LocalizedError {
    case file(String), language(String)
    public var errorDescription: String? { switch self { case .file(let s), .language(let s): return s } }
}

/// A list of numbers with a fixed length. Much faster than an array when a loop visits every dot.
final class Numbers {
    let p: UnsafeMutablePointer<Double>, count: Int
    init(_ n: Int, _ v: Double = 0) { p = .allocate(capacity: max(1, n)); p.initialize(repeating: v, count: max(1, n)); count = n }
    init(_ a: Numbers) { p = .allocate(capacity: max(1, a.count)); p.initialize(from: a.p, count: a.count); count = a.count }
    deinit { p.deallocate() }
    @inline(__always) subscript(i: Int) -> Double { get { p[i] } set { p[i] = newValue } }
    func fill(_ from: Int, _ to: Int, _ v: Double) { for i in from..<to { p[i] = v } }
}

class Program {
    let constants: [Double], once: [Int], out: [Int]
    init(_ v: [String: Any]) { constants = nums(v["constants"]); once = ints(v["once"]); out = ints(v["out"]) }
    /// Plain numbers: the inputs, then the constants, then one result after another.
    func run(_ inputs: Double...) -> [Double] {
        var v = inputs + constants
        for i in stride(from: 0, to: once.count, by: 3) { v.append(calc(once[i], v[once[i + 1]], v[once[i + 2]])) }
        return v
    }
}
final class Expression: Program {
    let moving: Bool, shapes: [Int]
    override init(_ v: [String: Any]) { moving = v["moving"] as! Bool; shapes = ints(v["shapes"]); super.init(v) }
}
final class Move: Program {
    let group: String, seconds: Double, view: Bool, slots: Int, each: [Int]
    override init(_ v: [String: Any]) { group = v["group"] as! String; seconds = num(v["seconds"]); view = v["view"] as! Bool; slots = Int(num(v["slots"])); each = ints(v["each"]); super.init(v) }
    /// The same for every dot, whole lists at a time.
    func run(_ v: [Double], _ slots: [Numbers], _ n: Int) {
        for i in stride(from: 0, to: each.count, by: 4) {
            let what = each[i], d = slots[each[i + 1]].p
            if what == 14 { let c = v[each[i + 2]]; for k in 0..<n { d[k] = c }; continue }
            let a = slots[each[i + 2]].p, b = slots[each[i + 3]].p
            switch what {
            case 0: for k in 0..<n { d[k] = a[k] + b[k] }
            case 1: for k in 0..<n { d[k] = a[k] - b[k] }
            case 2: for k in 0..<n { d[k] = a[k] * b[k] }
            default: for k in 0..<n { d[k] = calc(what, a[k], b[k]) }
            }
        }
    }
}
struct Habit {
    let often, from, to: Double, left, right: [Double], sided, rest: Bool
    init(_ v: [String: Any]) { often = num(v["often"]); from = num(v["from"]); to = num(v["to"]); left = nums(v["left"]); right = nums(v["right"]); sided = v["sided"] as! Bool; rest = v["rest"] as! Bool }
}
struct MouthShape {
    let hold: Double, pose, to: [Double]
    init(_ v: [String: Any]) { hold = num(v["hold"]); pose = nums(v["pose"]); to = nums(v["to"]) }
}

@inline(__always) func calc(_ what: Int, _ a: Double, _ b: Double) -> Double {
    switch what {
    case 0: return a + b
    case 1: return a - b
    case 2: return a * b
    case 3: return a / b
    case 4: return min(a, b)
    case 5: return max(a, b)
    case 6: return abs(a)
    case 7: return a.rounded(.down)
    case 8: return a.squareRoot()
    case 9: return sin(a)
    case 10: return cos(a)
    case 11: return exp(a)
    case 12: return pow(max(a, 0), b)
    default: return a < b ? 1 : 0
    }
}

func num(_ v: Any?) -> Double { (v as! NSNumber).doubleValue }
func nums(_ v: Any?) -> [Double] { (v as! [Any]).map { num($0) } }
func ints(_ v: Any?) -> [Int] { (v as! [Any]).map { Int(num($0).rounded()) } }
func dict(_ v: Any?) -> [String: Any] { v as! [String: Any] }

/// What a .masc file holds: the dots, the mesh they sit on, and how it moves.
public final class Face: @unchecked Sendable {
    public let name: String, count: Int
    let positions, colors, normals, sizes, bind, points: Numbers
    let triangles: [Int], pull: [[Double]], groups, contours: [String: [Int]]
    let tongue: Range<Int>?   // its triangles, nil in faces from before 0.2
    let balls: [[Double]], shadow, under: [Int]   // right eye, left eye
    let shapes: [String], mouth: [Int], expressions: [String: Expression], names: [String], moveNames: [String], moves: [String: Move], habits: [Habit], visemes: [MouthShape], tour: [(String, Double)]
    let ipa: [String: [Double]], visemeNames, reading: [String: Any], text: String

    /// Loads a .masc file.
    public convenience init(contentsOf url: URL) throws { try self.init(Data(contentsOf: url)) }

    /// Reads the bytes of a .masc file.
    public init(_ data: Data) throws {
        let c = try unpack(data, "MASC", ".masc")
        var part: [String: (at: Int, size: Int)] = [:], i = 0
        while i < c.count { let n = u32(c, i + 4); part[String(decoding: c[i..<i + 4], as: UTF8.self)] = (i + 8, n); i += 8 + n }
        func text(_ name: String) throws -> [String: Any] { let p = part[name]!; return dict(try JSONSerialization.jsonObject(with: Data(c[p.at..<p.at + p.size]))) }
        func numbers(_ name: String, _ scale: Double = 1) -> Numbers {
            var at = part[name]!.at
            let n = u32(c, at), wide = Int(c[at + 4]), out = Numbers(n * wide)
            at += 5
            for k in 0..<wide {
                let steps = c[at] == 1
                at += 1
                var v = 0
                for i in 0..<n {
                    let x = Int(c[at + i]) | Int(c[at + n + i]) << 8
                    v = steps ? (v + x) & 65535 : x
                    out[i * wide + k] = Double(v > 32767 ? v - 65536 : v) / scale
                }
                at += 2 * n
            }
            return out
        }
        let meta = try text("META"), m = try text("MOVE"), eyes = dict(meta["eyes"])
        name = meta["name"] as! String; count = Int(num(meta["count"]))
        groups = dict(meta["groups"]).mapValues { ints($0) }; contours = dict(meta["contours"]).mapValues { ints($0) }
        let two = ["R", "L"].map { dict(eyes[$0]) }
        balls = two.map { nums($0["ball"]) }; shadow = two.map { Int(num($0["shadow"])) }; under = two.map { Int(num($0["under"])) }
        positions = numbers("DOTP", 1000); colors = numbers("DOTC", 255); normals = numbers("DOTN", 100); sizes = numbers("DOTS", 100); bind = numbers("BIND"); points = numbers("MESH", 1000)
        let t = numbers("TRIS"), counts = numbers("SHPN"), all = numbers("SHPS")
        triangles = (0..<t.count).map { Int(t[$0]) }
        let own = meta["tongue"].map { ints($0) } ?? []
        tongue = own.count == 2 && own[0] >= 0 && own[1] >= 0 && own[0] + own[1] <= triangles.count / 3 ? own[0]..<own[0] + own[1] : nil
        var at = 0
        pull = (0..<counts.count).map { i in let n = Int(counts[i]) * 4; defer { at += n }; return (at..<at + n).map { all[$0] } }
        shapes = m["shapes"] as! [String]; mouth = ints(m["mouth"])
        expressions = dict(m["expressions"]).mapValues { Expression(dict($0)) }; names = expressions.keys.sorted()
        moves = dict(m["moves"]).mapValues { Move(dict($0)) }; moveNames = moves.keys.sorted()
        habits = (m["habits"] as! [Any]).map { Habit(dict($0)) }; visemes = (m["visemes"] as! [Any]).map { MouthShape(dict($0)) }
        tour = (m["tour"] as! [Any]).map { let x = $0 as! [Any]; return (x[0] as! String, num(x[1])) }
        ipa = dict(m["ipa"]).mapValues { nums($0) }; visemeNames = dict(m["names"]); reading = dict(m["reading"]); self.text = m["text"] as! String
    }
}

/// The content of a .masc or .lang file.
func unpack(_ data: Data, _ sign: String, _ kind: String) throws -> [UInt8] {
    let b = [UInt8](data)
    guard b.count >= 12, b[0..<4].elementsEqual(sign.utf8) else { throw MascaronError.file("This is not a \(kind) file") }
    guard b[4] == 1 else { throw MascaronError.file("This \(kind) file has version \(b[4]). This player reads version 1") }
    let size = u32(b, 8)
    guard size <= 64_000_000 else { throw MascaronError.file("This \(kind) file is too large") }
    return try inflate(b, 12, size, MascaronError.file("This \(kind) file is damaged"))
}

private func u32(_ b: [UInt8], _ i: Int) -> Int { Int(b[i]) | Int(b[i + 1]) << 8 | Int(b[i + 2]) << 16 | Int(b[i + 3]) << 24 }

/// Unpacks raw DEFLATE.
private func inflate(_ s: [UInt8], _ start: Int, _ size: Int, _ damaged: MascaronError) throws -> [UInt8] {
    typealias Table = (counts: [Int], symbols: [Int])
    var out = [UInt8](), at = start, hold = 0, have = 0
    out.reserveCapacity(size)
    func bits(_ k: Int) throws -> Int {
        while have < k { guard at < s.count else { throw damaged }; hold |= Int(s[at]) << have; at += 1; have += 8 }
        let v = hold & (1 << k - 1)
        hold >>= k; have -= k
        return v
    }
    func table(_ lengths: [Int]) -> Table {
        var counts = [Int](repeating: 0, count: 16), first = counts, symbols = [Int](repeating: 0, count: lengths.count)
        for l in lengths { counts[l] += 1 }
        counts[0] = 0
        for i in 1..<16 { first[i] = first[i - 1] + counts[i - 1] }
        for (i, l) in lengths.enumerated() where l > 0 { symbols[first[l]] = i; first[l] += 1 }
        return (counts, symbols)
    }
    func symbol(_ t: Table) throws -> Int {
        var code = 0, first = 0, index = 0
        for l in 1..<16 {
            code |= try bits(1)
            let c = t.counts[l]
            if code - c < first { return t.symbols[index + code - first] }
            index += c; first = (first + c) << 1; code <<= 1
        }
        throw damaged
    }
    let base = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258], extra = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
    let far = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577], order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]
    var last = false
    while !last {
        last = try bits(1) == 1
        let kind = try bits(2)
        if kind == 0 {
            hold = 0; have = 0
            guard at + 4 <= s.count else { throw damaged }
            let k = Int(s[at]) | Int(s[at + 1]) << 8
            at += 4
            guard at + k <= s.count, out.count + k <= size else { throw damaged }
            out += s[at..<at + k]; at += k
            continue
        }
        var letters = table((0..<288).map { $0 < 144 ? 8 : $0 < 256 ? 9 : $0 < 280 ? 7 : 8 }), steps = table([Int](repeating: 5, count: 30))
        if kind == 2 {
            let a = try bits(5) + 257, b = try bits(5) + 1, c = try bits(4) + 4
            var l = [Int](repeating: 0, count: 19), all = [Int]()
            for i in 0..<c { l[order[i]] = try bits(3) }
            let t = table(l)
            while all.count < a + b {
                let k = try symbol(t)
                if k < 16 { all.append(k); continue }
                let v = k == 16 ? all.last ?? 0 : 0
                all += [Int](repeating: v, count: k == 16 ? try 3 + bits(2) : k == 17 ? try 3 + bits(3) : try 11 + bits(7))
            }
            letters = table(Array(all[0..<a])); steps = table(Array(all[a..<a + b]))
        }
        while true {
            let k = try symbol(letters)
            if k == 256 { break }
            if k < 256 { guard out.count < size else { throw damaged }; out.append(UInt8(k)); continue }
            let length = try base[k - 257] + bits(extra[k - 257]), d = try symbol(steps), back = try far[d] + bits(max(0, d >> 1 - 1))
            guard back <= out.count, out.count + length <= size else { throw damaged }
            for _ in 0..<length { out.append(out[out.count - back]) }
        }
    }
    guard out.count == size else { throw damaged }
    return out
}
