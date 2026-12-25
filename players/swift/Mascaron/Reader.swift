import Foundation

struct Cue { var id: Int, strength: Double, stress: Int, from: Double, to: Double }
struct Line { var list: [Cue], length: Double }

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

    func cues(_ ipa: String, _ rate: Double) -> Line {
        var u = [String]()
        for c in ipa.precomposedStringWithCanonicalMapping.unicodeScalars where c.value != 0x361 && c.value != 0x35c { u += c == "ç" ? ["ç"] : String(c).decomposedStringWithCanonicalMapping.unicodeScalars.map { String($0) } }
        var list: [Cue] = [], t = 0.0, stress = false, fresh = true, i = 0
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
            else if ".!?…‖".contains(key) { secs = 0.5; fresh = true }
            else if ",;:|–—".contains(key) { c.strength = 0.8; secs = 0.26; fresh = true }
            else { continue }
            t += secs / rate; c.to = t; list.append(c)
        }
        return Line(list: list, length: t + 0.18)
    }
}
