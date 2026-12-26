import Foundation

struct Cue { var id: Int, strength: Double, stress: Int, from: Double, to: Double }
struct Line {
    var list: [Cue], length: Double
    var stress = false, fresh = true   // what the next piece has to know

    /// Without the pause at the end.
    mutating func trim() { while list.last?.id == 0 { list.removeLast() } }
    /// Makes the line last as long as its voice.
    func fit(_ seconds: Double) -> Line {
        guard seconds > 0 else { return self }
        var l = self
        l.trim()
        let k = l.list.last.map { seconds / $0.to } ?? 1
        for i in l.list.indices { l.list[i].from *= k; l.list[i].to *= k }
        l.length = seconds + 0.18
        return l
    }
}
/// Kokoro has letters of its own for some sounds.
private let kokoro: [Unicode.Scalar: String] = ["A": "eɪ", "I": "aɪ", "O": "oʊ", "W": "aʊ", "Y": "ɔɪ", "Q": "əʊ", "ᵊ": "ə", "ᵻ": "ɪ"]

/// Text to sounds, and sounds to mouth shapes.
public final class Reader {
    private let f: Face
    private(set) var languages: [Language] = []
    init(_ face: Face) { f = face; for d in f.reading.values { add(Language(dict(d))) } }

    @discardableResult private func add(_ l: Language) -> String { if let i = languages.firstIndex(where: { $0.code == l.code }) { languages[i] = l } else { languages.append(l) }; return l.code }

    /// Adds a language from the bytes of a .lang file.
    func learn(_ data: Data) throws -> String { add(Language(dict(try JSONSerialization.jsonObject(with: Data(unpack(data, "MASL", ".lang")))))) }

    /// The loaded language that fits a text best.
    private func guess(_ text: Letters) -> Language {
        var best = languages[0], most = -1
        for l in languages {
            let t = l.tidy(text)
            var score = 0, i = 0
            while i < t.count {
                let from = i
                while i < t.count, l.rules[t[i]] != nil { score += t[i].isASCII ? 1 : 4; i += 1 }
                if l.common.contains(Letters(t[from..<i])) { score += 4 * (i - from) }
                i += 1
            }
            if score > most { best = l; most = score }
        }
        return best
    }

    /// Text to sounds, written in the phonetic alphabet.
    public func ipa(_ text: String, _ lang: String = "auto") throws -> String {
        let en = languages.first { $0.code == "en" }!
        guard let own = lang == "auto" ? guess(Letters(text.unicodeScalars)) : languages.first(where: { $0.code == lang }) else {
            throw MascaronError.language("The language \"\(lang)\" isn't loaded. Load \(lang).lang with learn(), or pass phonetic text with the language \"ipa\"")
        }
        func latin(_ c: Unicode.Scalar) -> Bool { let x = en.tidy([c]); return x.count == 1 && en.rules[x[0]] != nil }
        let t = own.plain(text)
        var out = String.UnicodeScalarView(), strange = false, said = false, i = 0
        while i < t.count {
            var j = i, word = Letters()
            let c = t[i]
            while j < t.count, own.rules[t[j]] != nil { j += 1 }
            if j > i { word = own.word(Letters(t[i..<j])) }
            else if ".!?…".unicodeScalars.contains(c) { out.append(".") }
            else if ",;:–—".unicodeScalars.contains(c) { out.append(",") }
            else if latin(c) {   // a word in Latin letters, in a language that has others
                while j < t.count, own.rules[t[j]] == nil, latin(t[j]) { j += 1 }
                word = en.word(en.tidy(Letters(t[i..<j])))
            } else if (0x370..<0x2000).contains(c.value) || (0x3040..<0xd800).contains(c.value) { strange = true }
            if !word.isEmpty { if !out.isEmpty { out.append(" ") }; out.append(contentsOf: word); said = true }
            i = max(j, i + 1)
        }
        if strange && !said { throw MascaronError.language("\(own.name) can't be read in this alphabet. Choose another language, or pass phonetic text with the language \"ipa\"") }
        return String(out)
    }

    /// Sounds to mouth shapes in time. It can go on from the piece before.
    func cues(_ ipa: String, _ rate: Double, _ before: Line? = nil) -> Line {
        var u = [String]()
        for c in ipa.unicodeScalars.map({ kokoro[$0] ?? String($0) }).joined().precomposedStringWithCanonicalMapping.unicodeScalars where c.value != 0x361 && c.value != 0x35c { u += c == "ç" ? ["ç"] : String(c).decomposedStringWithCanonicalMapping.unicodeScalars.map { String($0) } }
        var list: [Cue] = [], t = 0.0, stress = before?.stress ?? false, fresh = before?.fresh ?? true, i = 0
        while i < u.count {
            var key = u[i], width = 1
            for k in [3, 2] where i + k <= u.count { let s = u[i..<i + k].joined(); if f.ipa[s] != nil { key = s; width = k; break } }
            i += width
            var c = Cue(id: 0, strength: 1, stress: 0, from: t, to: 0), secs = 0.0
            if let hit = f.ipa[key] {
                let strong = stress && hit[0] >= 1 && hit[0] <= 11 && !["j", "w", "ɥ"].contains(key)
                c.id = Int(hit[0]); c.strength = hit[1] * (strong ? 1.12 : 1); secs = hit[2] * (i < u.count && u[i] == "ː" ? 1.45 : 1) * (strong ? 1.2 : 1); c.stress = strong ? (fresh ? 2 : 1) : 0
                if strong { stress = false; fresh = false }
            } else if key == "ˈ" || key == "'" { stress = true; continue }
            else if key == "." && i < u.count && f.ipa[u[i]] != nil { continue }   // it only parts syllables
            else if ".!?…‖".contains(key) { secs = 0.5; fresh = true }
            else if ",;:|–—".contains(key) { c.strength = 0.8; secs = 0.26; fresh = true }
            else { continue }
            t += secs / rate; c.to = t; list.append(c)
        }
        return Line(list: list, length: t + 0.18, stress: stress, fresh: fresh)
    }

    /// The number of a mouth shape as a piece of a line.
    func piece(_ id: Int, _ before: Line) -> Line {
        precondition(f.visemes.indices.contains(id), "Unknown viseme \(id): use 0 to 21")
        return Line(list: [Cue(id: id, strength: 1, stress: 0, from: 0, to: 1)], length: 1, stress: before.stress, fresh: before.fresh)
    }
    /// One sound with a time: the name of a mouth shape, or phonetic text of any length. The line is empty for marks alone, such as a stress.
    func piece(_ text: String, _ before: Line) -> Line {
        if let known = f.visemeNames[text.lowercased()] as? NSNumber { return piece(known.intValue, before) }
        var l = cues(text, 1, before)
        let pause = !l.list.isEmpty || text.allSatisfy(\.isWhitespace)
        l.trim()
        if l.list.isEmpty && pause { l.list = piece(0, before).list }
        return l
    }
    /// Pieces with their times to mouth shapes in time.
    func timed(_ pieces: [(Line, Double)], _ length: Double) -> Line {
        let parts = pieces.filter { !$0.0.list.isEmpty }
        var list: [Cue] = []
        for (i, (p, at)) in parts.enumerated() {
            let last = p.list.last!, own = last.to, many = p.list.count > 1
            var end = i + 1 < parts.count ? parts[i + 1].1 : max(length, at + (many ? own : 0.14))
            if many || last.id != 0 { end = min(end, at + (many ? 1.5 * own : 0.45)) }   // a shape never lingers: after a long gap the mouth relaxes
            for c in p.list { list.append(Cue(id: c.id, strength: c.strength, stress: c.stress, from: at + c.from / own * (end - at), to: at + c.to / own * (end - at))) }
        }
        return Line(list: list, length: max(length, (list.last?.to ?? 0) + 0.18))
    }
}
