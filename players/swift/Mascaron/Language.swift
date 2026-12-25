import Foundation

typealias Letters = [Unicode.Scalar]

/// How a language is read aloud: the content of a .lang file, see spec/lang-format.md.
/// Works on single code points, because Swift joins letters and marks that the rules look at one by one.
public final class Language {
    public let code: String, name: String
    let common: Set<Letters>, rules: [Unicode.Scalar: [(left: Letters, right: Letters, sounds: Letters)]]
    private let swap: [Letters: Letters], kinds: [Unicode.Scalar: Unicode.Scalar], words: [Letters: Letters], solid: Bool, gap: String, accent: Int, longest: Int
    private let small, hundreds, years: [String], joiner, point, percent, and: String, units: [[Any]]
    private static let vowels = Set("aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ".unicodeScalars), mark: Unicode.Scalar = "ˈ"

    init(_ d: [String: Any]) {
        func cut(_ s: Any?, _ by: Unicode.Scalar) -> [Letters] { (s as! String).unicodeScalars.split(separator: by).map { Letters($0) } }
        code = d["code"] as! String; name = d["name"] as! String; solid = d["solid"] as! Bool; accent = Int(num(d["accent"]))
        gap = solid || d["glued"] as! Bool ? "" : " "; common = Set(cut(d["common"], " "))
        // Swift takes é and e + ´ for the same key and keeps one of the two, so both are put back
        swap = Dictionary(dict(d["swap"]).flatMap { k, v in [k, k.precomposedStringWithCanonicalMapping, k.decomposedStringWithCanonicalMapping].map { (Letters($0.unicodeScalars), Letters((v as! String).unicodeScalars)) } }) { $1 }
        kinds = Dictionary(dict(d["kinds"]).flatMap { k, v in (v as! String).unicodeScalars.map { ($0, k.unicodeScalars.first!) } }) { $1 }
        rules = Dictionary(dict(d["rules"]).map { k, v in
            (k.unicodeScalars.first!, (v as! String).unicodeScalars.split(separator: "|").map { r in
                let a = r.firstIndex(of: "_")!, b = r.firstIndex(of: "=")!
                return (Letters(r[r.startIndex..<a]), Letters(r[r.index(after: a)..<b]), Letters(r[r.index(after: b)...]))
            })
        }) { $1 }
        words = Dictionary(cut(d["words"], " ").map { x in let i = x.firstIndex(of: ":")!; return (Letters(x[..<i]), Letters(x[(i + 1)...])) }) { $1 }
        longest = words.keys.map(\.count).max() ?? 0
        let n = dict(d["numbers"])
        small = n["small"] as! [String]; hundreds = n["hundreds"] as! [String]; years = n["years"] as? [String] ?? []; units = n["units"] as! [[Any]]
        joiner = n["joiner"] as! String; point = n["point"] as! String; percent = n["percent"] as! String; and = n["and"] as! String
    }

    /// Capitals, marks and signs become the letters that the rules know.
    func tidy(_ t: Letters) -> Letters {
        var out = Letters(), i = 0
        while i < t.count {
            var n = min(3, t.count - i), to: Letters?
            while n > 0 { to = swap[Letters(t[i..<i + n])]; if to != nil { break }; n -= 1 }
            if let to = to { out += to } else { out.append(t[i]) }
            i += max(n, 1)
        }
        return out
    }

    private func number(_ s: String) -> String {
        guard s.count <= 12, s.count == 1 || !s.hasPrefix("0"), let n = Int(s) else { return s.map { small[Int(String($0))!] }.joined(separator: " ") }
        if !years.isEmpty && n >= 1100 && n < 2100 && n % 1000 >= 100 { let e = n % 100; return small[n / 100] + " " + (e == 0 ? years[1] : (e < 10 ? years[0] + " " : "") + small[e]) }
        return say(n)
    }

    private func say(_ n: Int) -> String {
        if n < 100 { return small[n] }
        if n < 1000 { let h = hundreds[n / 100 - 1].components(separatedBy: "/"); return n % 100 == 0 ? h[0] : h.last! + joiner + small[n % 100] }
        let u = units.first { n >= Int(num($0[0])) }!, value = Int(num(u[0])), c = n / value, rest = n % value
        let head = u[c == 1 ? 1 : c == 2 ? 2 : u.count > 4 && (c % 100 > 19 || c % 100 == 0) ? 4 : 3] as! String
        return (c > 2 ? head.replacingOccurrences(of: "*", with: say(c)) : head) + (rest > 0 ? gap + say(rest) : "")
    }

    private static let thousands = try! NSRegularExpression(pattern: "([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))"), share = try! NSRegularExpression(pattern: "([0-9.,]*[0-9]) ?%"), part = try! NSRegularExpression(pattern: "([0-9])[.,]([0-9]+)"), digits = try! NSRegularExpression(pattern: "[0-9]+")
    private func each(_ r: NSRegularExpression, _ s: String, _ f: ([String]) -> String) -> String {
        let n = s as NSString
        var out = "", from = 0
        for m in r.matches(in: s, range: NSRange(location: 0, length: n.length)) {
            out += n.substring(with: NSRange(location: from, length: m.range.location - from)) + f((0..<m.numberOfRanges).map { n.substring(with: m.range(at: $0)) })
            from = m.range.location + m.range.length
        }
        return out + n.substring(from: from)
    }

    /// Text with its numbers and signs written out.
    func plain(_ text: String) -> Letters {
        var given = String.UnicodeScalarView()
        given.append(contentsOf: tidy(Letters(text.unicodeScalars)))
        var s = each(Self.thousands, String(given)) { $0[1] }
        s = each(Self.share, s) { " " + self.percent.replacingOccurrences(of: "*", with: $0[1]) + " " }
        s = s.replacingOccurrences(of: "%", with: " " + percent.replacingOccurrences(of: "*", with: "") + " ").replacingOccurrences(of: "&", with: " " + and + " ")
        s = each(Self.part, s) { $0[1] + " " + self.point + " " + $0[2].map(String.init).joined(separator: " ") }
        return Letters(each(Self.digits, s) { " " + self.number($0[0]) + " " }.unicodeScalars)
    }

    /// Whether a rule's surroundings match. A digit in them stands for a kind of letter.
    private func fits(_ p: Letters, _ s: Letters, _ at: Int) -> Bool {
        for i in 0..<p.count where p[i] != s[at + i] && !(p[i].value <= 57 && p[i] == kinds[s[at + i]]) { return false }
        return true
    }

    /// The sounds of letters by the rules alone.
    private func read(_ w: ArraySlice<Unicode.Scalar>) -> Letters {
        let edge = Letters(repeating: "#", count: 3), s = edge + w + edge
        var out = Letters()
        for i in 3..<w.count + 3 { if let r = rules[s[i]]?.first(where: { fits($0.right, s, i + 1) && fits($0.left, s, i - $0.left.count) }) { out += r.sounds } }
        return out
    }

    /// The sounds of a word, or of a whole phrase in a language without spaces.
    func word(_ w: Letters) -> Letters {
        var out = Letters()
        if let ready = words[w] { out = ready } else if !solid { out = read(w[...]) } else {   // known words first, the longest that starts at each place. The rules read what is left in between
            var i = 0, start = 0
            while i < w.count {
                var n = min(longest, w.count - i), hit: Letters?
                while n > 1 { hit = words[Letters(w[i..<i + n])]; if hit != nil { break }; n -= 1 }
                if let hit = hit { out += read(w[start..<i]) + hit; start = i + n }
                i += max(n, 1)
            }
            out += read(w[start...])
        }
        if out.contains(Self.mark) { return out }
        let starts = out.indices.filter { Self.vowels.contains(out[$0]) && ($0 == 0 || !Self.vowels.contains(out[$0 - 1])) }
        if !starts.isEmpty { out.insert(Self.mark, at: starts[accent > 0 ? 0 : max(0, starts.count + accent)]) }
        return out
    }
}
