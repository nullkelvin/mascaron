// Mascaron for C++17: loads a .masc file and draws the face. One header, no dependencies.
//   mascaron::Player player(mascaron::Face::load("ana.masc"));
//   player.express("smile"); player.mime("Hello!", "en");
//   player.step(1 / 60.0); player.paint(600, 600, pixels);
// Copyright 2026 The Mascaron authors, Apache License 2.0, http://www.apache.org/licenses/LICENSE-2.0
#pragma once

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <functional>
#include <iterator>
#include <map>
#include <memory>
#include <optional>
#include <random>
#include <regex>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace mascaron {

using Nums = std::vector<double>;
using Ints = std::vector<int>;

inline double clamp(double v, double a, double b) { return v < a ? a : (v > b ? b : v); }
inline double ramp(double t, double a, double b) { const double k = clamp((t - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); }

// ---- The JSON inside a .masc file ------------------------------------------------------------------

struct Json {
    enum Kind { None, Bool, Number, Text, List, Map } kind = None;
    double number = 0;
    std::string text;
    std::vector<Json> list;
    std::vector<std::pair<std::string, Json>> map;

    const Json& operator[](const std::string& k) const { for (auto& e : map) if (e.first == k) return e.second; static const Json none; return none; }
    const Json& operator[](size_t i) const { return list.at(i); }
    bool yes() const { return number != 0; }
    int whole() const { return int(std::lround(number)); }
    Nums nums() const { Nums o; o.reserve(list.size()); for (auto& x : list) o.push_back(x.number); return o; }
    Ints ints() const { Ints o; o.reserve(list.size()); for (auto& x : list) o.push_back(x.whole()); return o; }

    static Json parse(const std::string& s) { size_t i = 0; return read(s, i); }

private:
    static void space(const std::string& s, size_t& i) { while (i < s.size() && (unsigned char)s[i] <= ' ') i++; }
    static Json read(const std::string& s, size_t& i) {
        Json j;
        space(s, i);
        const char c = s.at(i);
        if (c == '{') {
            j.kind = Map; i++; space(s, i);
            while (s.at(i) != '}') { std::string k = read(s, i).text; space(s, i); i++; j.map.emplace_back(std::move(k), read(s, i)); space(s, i); if (s.at(i) == ',') { i++; space(s, i); } }
            i++;
        } else if (c == '[') {
            j.kind = List; i++; space(s, i);
            while (s.at(i) != ']') { j.list.push_back(read(s, i)); space(s, i); if (s.at(i) == ',') { i++; space(s, i); } }
            i++;
        } else if (c == '"') {
            j.kind = Text; i++;
            while (s.at(i) != '"') {
                if (s[i] != '\\') { j.text += s[i++]; continue; }
                const char e = s.at(i + 1);
                i += 2;
                if (e == 'u') { const int u = std::stoi(s.substr(i, 4), nullptr, 16); i += 4; if (u < 128) j.text += char(u); else if (u < 2048) { j.text += char(192 | u >> 6); j.text += char(128 | (u & 63)); } else { j.text += char(224 | u >> 12); j.text += char(128 | (u >> 6 & 63)); j.text += char(128 | (u & 63)); } }
                else j.text += e == 'n' ? '\n' : e == 't' ? '\t' : e == 'r' ? '\r' : e;
            }
            i++;
        } else if (c == 't') { j.kind = Bool; j.number = 1; i += 4; } else if (c == 'f') { j.kind = Bool; i += 5; } else if (c == 'n') { i += 4; }
        else {
            j.kind = Number;
            const size_t from = i;
            while (i < s.size() && std::string("+-.eE0123456789").find(s[i]) != std::string::npos) i++;
            // Not strtod: it reads "0.5" wrongly where the system writes "0,5"
            double v = 0, scale = 1; int e = 0; bool minus = false, dot = false; size_t k = from;
            if (s[k] == '-') { minus = true; k++; }
            std::string digits;
            for (; k < i && s[k] != 'e' && s[k] != 'E'; k++) { if (s[k] == '.') dot = true; else { digits += s[k]; if (dot) e--; } }
            if (k < i) e += std::stoi(s.substr(k + 1, i - k - 1));
            for (char d : digits) v = v * 10 + (d - '0');
            for (int p = 0; p < std::abs(e); p++) scale *= 10;
            j.number = (e < 0 ? v / scale : v * scale) * (minus ? -1 : 1);
        }
        return j;
    }
};

// ---- Small programs for movement: see spec/masc-format.md ----------------------------------------------

inline double calc(int what, double a, double b) {
    switch (what) {
        case 0: return a + b;
        case 1: return a - b;
        case 2: return a * b;
        case 3: return a / b;
        case 4: return std::min(a, b);
        case 5: return std::max(a, b);
        case 6: return std::abs(a);
        case 7: return std::floor(a);
        case 8: return std::sqrt(a);
        case 9: return std::sin(a);
        case 10: return std::cos(a);
        case 11: return std::exp(a);
        case 12: return std::pow(std::max(a, 0.0), b);
        default: return a < b ? 1 : 0;
    }
}

struct Program {
    Nums constants;
    Ints once, out;
    Program() = default;
    explicit Program(const Json& v) : constants(v["constants"].nums()), once(v["once"].ints()), out(v["out"].ints()) {}
    // Plain numbers: the inputs, then the constants, then one result after another.
    Nums run(Nums v) const {
        v.insert(v.end(), constants.begin(), constants.end());
        v.reserve(v.size() + once.size() / 3);
        for (size_t i = 0; i < once.size(); i += 3) v.push_back(calc(once[i], v[once[i + 1]], v[once[i + 2]]));
        return v;
    }
};
struct Expression : Program {
    bool moving = false;
    Ints shapes;
    Expression() = default;
    explicit Expression(const Json& v) : Program(v), moving(v["moving"].yes()), shapes(v["shapes"].ints()) {}
};
struct Move : Program {
    std::string group;
    double seconds = 0;
    bool view = false;
    int lanes = 0;
    Ints each;
    Move() = default;
    explicit Move(const Json& v) : Program(v), group(v["group"].text), seconds(v["seconds"].number), view(v["view"].yes()), lanes(v["slots"].whole()), each(v["each"].ints()) {}
    // The same for every dot, whole lists at a time.
    void all(const Nums& v, std::vector<Nums>& s, int n) const {
        for (size_t i = 0; i < each.size(); i += 4) {
            double* d = s[each[i + 1]].data();
            if (each[i] == 14) { std::fill(d, d + n, v[each[i + 2]]); continue; }
            const double *a = s[each[i + 2]].data(), *b = s[each[i + 3]].data();
            switch (const int what = each[i]) {
                case 0: for (int k = 0; k < n; k++) d[k] = a[k] + b[k]; break;
                case 1: for (int k = 0; k < n; k++) d[k] = a[k] - b[k]; break;
                case 2: for (int k = 0; k < n; k++) d[k] = a[k] * b[k]; break;
                default: for (int k = 0; k < n; k++) d[k] = calc(what, a[k], b[k]);
            }
        }
    }
};
struct Habit { double often, from, to; Nums left, right; bool sided, rest; };
struct MouthShape { double hold; Nums pose, to; };

// ---- The file --------------------------------------------------------------------------------------------

/// What a .masc file holds: the dots, the mesh they sit on, and how it moves.
class Face {
public:
    std::string name;
    int count = 0;

    /// Loads a .masc file.
    static std::shared_ptr<const Face> load(const std::string& path) {
        std::ifstream f(path, std::ios::binary);
        if (!f) throw std::runtime_error("Can't open " + path);
        return read(std::vector<uint8_t>(std::istreambuf_iterator<char>(f), {}));
    }
    /// Reads the bytes of a .masc file.
    static std::shared_ptr<const Face> read(const std::vector<uint8_t>& b) {
        return std::shared_ptr<const Face>(new Face(unpack(b, "MASC", ".masc")));
    }
    /// The content of a .masc or .lang file.
    static std::vector<uint8_t> unpack(const std::vector<uint8_t>& b, const std::string& sign, const std::string& kind) {
        if (b.size() < 12 || !std::equal(sign.begin(), sign.end(), b.begin())) throw std::runtime_error("This is not a " + kind + " file");
        if (b[4] != 1) throw std::runtime_error("This " + kind + " file has version " + std::to_string(b[4]) + ". This player reads version 1");
        const uint32_t size = u32(b, 8);
        if (size > 64000000) throw std::runtime_error("This " + kind + " file is too large");
        return inflate(b, 12, size, std::runtime_error("This " + kind + " file is damaged"));
    }

    Nums positions, colors, normals, sizes, bind, points;
    Ints triangles, mouth, tongue;   // tongue: its first triangle and how many it has, empty in faces from before 0.2
    std::vector<Nums> pull;   // for every shape: control point, x, y, z, ...
    std::map<std::string, Ints> groups, contours;
    Nums balls[2];            // right eye, left eye: x, y, radius
    int shadow[2], under[2];
    std::vector<std::string> shapes, expressionNames, moveNames;
    std::map<std::string, Expression> expressions;
    std::map<std::string, Move> moves;
    std::vector<Habit> habits;
    std::vector<MouthShape> visemes;
    std::vector<std::pair<std::string, double>> tour;
    std::unordered_map<std::string, Nums> ipa;
    Json names, reading;
    std::string text;

    int shape(const std::string& n) const { auto i = std::find(shapes.begin(), shapes.end(), n); return i == shapes.end() ? -1 : int(i - shapes.begin()); }

private:
    static uint32_t u32(const std::vector<uint8_t>& b, size_t i) { return b.at(i) | b.at(i + 1) << 8 | b.at(i + 2) << 16 | uint32_t(b.at(i + 3)) << 24; }

    explicit Face(const std::vector<uint8_t>& b) {
        std::map<std::string, std::pair<size_t, size_t>> part;
        for (size_t i = 0; i < b.size();) { const size_t n = u32(b, i + 4); if (i + 8 + n > b.size()) throw std::runtime_error("This .masc file is damaged"); part[std::string(b.begin() + i, b.begin() + i + 4)] = {i + 8, n}; i += 8 + n; }
        auto json = [&](const char* k) { auto p = part.at(k); return Json::parse(std::string(b.begin() + p.first, b.begin() + p.first + p.second)); };
        auto numbers = [&](const char* k, double scale) {
            size_t at = part.at(k).first;
            const size_t n = u32(b, at), wide = b.at(at + 4);
            if (5 + wide * (2 * n + 1) > part.at(k).second) throw std::runtime_error("This .masc file is damaged");
            Nums o(n * wide);
            at += 5;
            for (size_t c = 0; c < wide; c++) {
                const bool steps = b[at++] == 1;
                int v = 0;
                for (size_t i = 0; i < n; i++) { const int x = b[at + i] | b[at + n + i] << 8; v = steps ? (v + x) & 65535 : x; o[i * wide + c] = (v > 32767 ? v - 65536 : v) / scale; }
                at += 2 * n;
            }
            return o;
        };
        const Json meta = json("META"), m = json("MOVE");
        name = meta["name"].text; count = meta["count"].whole();
        for (auto& e : meta["groups"].map) groups[e.first] = e.second.ints();
        for (auto& e : meta["contours"].map) contours[e.first] = e.second.ints();
        for (int k = 0; k < 2; k++) { const Json& eye = meta["eyes"][k == 0 ? "R" : "L"]; balls[k] = eye["ball"].nums(); shadow[k] = eye["shadow"].whole(); under[k] = eye["under"].whole(); }
        positions = numbers("DOTP", 1000); colors = numbers("DOTC", 255); normals = numbers("DOTN", 100); sizes = numbers("DOTS", 100); bind = numbers("BIND", 1); points = numbers("MESH", 1000);
        for (double v : numbers("TRIS", 1)) triangles.push_back(int(v));
        tongue = meta["tongue"].ints();
        if (tongue.size() != 2 || tongue[0] < 0 || tongue[1] < 0 || size_t(tongue[0]) + size_t(tongue[1]) > triangles.size() / 3) tongue.clear();
        const Nums counts = numbers("SHPN", 1), all = numbers("SHPS", 1);
        for (size_t i = 0, at = 0; i < counts.size(); i++) { const size_t n = size_t(counts[i]) * 4; pull.emplace_back(all.begin() + at, all.begin() + at + n); at += n; }
        for (auto& s : m["shapes"].list) shapes.push_back(s.text);
        mouth = m["mouth"].ints();
        for (auto& e : m["expressions"].map) { expressions.emplace(e.first, Expression(e.second)); expressionNames.push_back(e.first); }
        for (auto& e : m["moves"].map) { moves.emplace(e.first, Move(e.second)); moveNames.push_back(e.first); }
        for (auto& h : m["habits"].list) habits.push_back({h["often"].number, h["from"].number, h["to"].number, h["left"].nums(), h["right"].nums(), h["sided"].yes(), h["rest"].yes()});
        for (auto& v : m["visemes"].list) visemes.push_back({v["hold"].number, v["pose"].nums(), v["to"].nums()});
        for (auto& t : m["tour"].list) tour.emplace_back(t[0].text, t[1].number);
        for (auto& e : m["ipa"].map) ipa[e.first] = e.second.nums();
        names = m["names"]; reading = m["reading"]; text = m["text"].text;
    }

    // Unpacks raw DEFLATE.
    static std::vector<uint8_t> inflate(const std::vector<uint8_t>& s, size_t at, size_t size, const std::runtime_error& damaged) {
        struct Table { int counts[16] = {}; Ints symbols; explicit Table(const Ints& l) : symbols(l.size()) { int first[16] = {}; for (int x : l) counts[x]++; counts[0] = 0; for (int i = 1; i < 16; i++) first[i] = first[i - 1] + counts[i - 1]; for (size_t i = 0; i < l.size(); i++) if (l[i]) symbols[first[l[i]]++] = int(i); } };
        std::vector<uint8_t> out;
        out.reserve(size);
        uint32_t hold = 0; int have = 0;
        auto bits = [&](int k) { while (have < k) { if (at >= s.size()) throw damaged; hold |= uint32_t(s[at++]) << have; have += 8; } const int v = int(hold & ((1u << k) - 1)); hold >>= k; have -= k; return v; };
        auto symbol = [&](const Table& t) { int code = 0, first = 0, index = 0; for (int l = 1; l < 16; l++) { code |= bits(1); const int c = t.counts[l]; if (code - c < first) return t.symbols[index + code - first]; index += c; first = (first + c) << 1; code <<= 1; } throw damaged; };
        static const int base[] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258}, extra[] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
        static const int reach[] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577}, order[] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
        for (bool last = false; !last;) {
            last = bits(1);
            const int kind = bits(2);
            if (kind == 0) { hold = 0; have = 0; if (at + 4 > s.size()) throw damaged; const size_t k = s[at] | s[at + 1] << 8; at += 4; if (at + k > s.size() || out.size() + k > size) throw damaged; out.insert(out.end(), s.begin() + at, s.begin() + at + k); at += k; continue; }
            Ints a(288, 8), b(30, 5);
            if (kind == 1) { std::fill(a.begin() + 144, a.begin() + 256, 9); std::fill(a.begin() + 256, a.begin() + 280, 7); }
            else {
                const int na = bits(5) + 257, nb = bits(5) + 1, nc = bits(4) + 4;
                Ints l(19), all;
                for (int i = 0; i < nc; i++) l[order[i]] = bits(3);
                const Table t(l);
                while (int(all.size()) < na + nb) { const int k = symbol(t); if (k < 16) { all.push_back(k); continue; } if (k == 16 && all.empty()) throw damaged; const int v = k == 16 ? all.back() : 0, times = k == 16 ? 3 + bits(2) : k == 17 ? 3 + bits(3) : 11 + bits(7); all.insert(all.end(), times, v); }
                a.assign(all.begin(), all.begin() + na); b.assign(all.begin() + na, all.begin() + na + nb);
            }
            const Table letters(a), steps(b);
            for (int k; (k = symbol(letters)) != 256;) {
                if (k < 256) { if (out.size() >= size) throw damaged; out.push_back(uint8_t(k)); continue; }
                if (k > 285) throw damaged;
                const int length = base[k - 257] + bits(extra[k - 257]), d = symbol(steps);
                if (d > 29) throw damaged;
                const size_t back = size_t(reach[d]) + bits(std::max(0, d / 2 - 1));
                if (back > out.size() || out.size() + length > size) throw damaged;
                for (int i = 0; i < length; i++) out.push_back(out[out.size() - back]);
            }
        }
        if (out.size() != size) throw damaged;
        return out;
    }
};

// ---- Text and sounds -----------------------------------------------------------------------------------------

struct Cue { int id; double strength; int stress; double from, to; };
struct Line {
    std::vector<Cue> list;
    double length = 0;
    bool stress = false, fresh = true;   // what the next piece has to know

    /// Without the pause at the end.
    void trim() { while (!list.empty() && list.back().id == 0) list.pop_back(); }
    /// Makes the line last as long as its voice.
    Line fit(double seconds) && {
        if (!(seconds > 0)) return std::move(*this);
        trim();
        const double k = list.empty() ? 1 : seconds / list.back().to;
        for (auto& c : list) { c.from *= k; c.to *= k; }
        length = seconds + 0.18;
        return std::move(*this);
    }
};

inline std::wstring wide(const std::string& s) {
    std::wstring o;
    for (size_t i = 0; i < s.size();) { const unsigned char c = s[i]; const int n = c < 0x80 ? 1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : 4; uint32_t u = n == 1 ? c : c & (0xff >> (n + 1)); for (int k = 1; k < n && i + k < s.size(); k++) u = u << 6 | (s[i + k] & 63); i += n; o += u > 0xffff && sizeof(wchar_t) == 2 ? L'\xfffd' : wchar_t(u); }
    return o;
}
inline std::string narrow(const std::wstring& s) {
    std::string o;
    for (wchar_t w : s) { const uint32_t u = uint32_t(w); if (u < 0x80) o += char(u); else if (u < 0x800) { o += char(192 | u >> 6); o += char(128 | (u & 63)); } else if (u < 0x10000) { o += char(224 | u >> 12); o += char(128 | (u >> 6 & 63)); o += char(128 | (u & 63)); } else { o += char(240 | u >> 18); o += char(128 | (u >> 12 & 63)); o += char(128 | (u >> 6 & 63)); o += char(128 | (u & 63)); } }
    return o;
}

/// How a language is read aloud: the content of a .lang file, see spec/lang-format.md.
class Language {
public:
    struct Rule { std::wstring left, right, sounds; };
    std::string code, name;
    std::unordered_set<std::wstring> common;
    std::unordered_map<wchar_t, std::vector<Rule>> rules;

    explicit Language(const Json& d) : code(d["code"].text), name(d["name"].text), numbers(d["numbers"]), solid(d["solid"].yes()), gap(solid || d["glued"].yes() ? "" : " "), accent(d["accent"].whole()) {
        for (auto& w : split(wide(d["common"].text), L' ')) common.insert(w);
        for (auto& e : d["swap"].map) swap[wide(e.first)] = wide(e.second.text);
        for (auto& e : d["kinds"].map) for (wchar_t c : wide(e.second.text)) kinds[c] = wchar_t(e.first[0]);
        for (auto& e : d["rules"].map) for (auto& r : split(wide(e.second.text), L'|')) { const size_t a = r.find(L'_'), b = r.find(L'='); rules[wide(e.first)[0]].push_back({r.substr(0, a), r.substr(a + 1, b - a - 1), r.substr(b + 1)}); }
        for (auto& x : split(wide(d["words"].text), L' ')) { const size_t i = x.find(L':'); if (i == std::wstring::npos) continue; words[x.substr(0, i)] = x.substr(i + 1); longest = std::max(longest, i); }
    }
    bool knows(wchar_t c) const { return rules.count(c) > 0; }

    /// Capitals, marks and signs become the letters that the rules know.
    std::wstring tidy(const std::wstring& text) const {
        std::wstring o;
        for (size_t i = 0; i < text.size();) {
            size_t n = std::min<size_t>(3, text.size() - i);
            auto to = swap.end();
            while (n > 0 && (to = swap.find(text.substr(i, n))) == swap.end()) n--;
            if (n > 0) o += to->second; else o += text[i];
            i += std::max<size_t>(n, 1);
        }
        return o;
    }

    /// Text with its numbers and signs written out.
    std::wstring plain(const std::wstring& text) const {
        static const std::wregex thousands(L"([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))"), share(L"([0-9.,]*[0-9]) ?%"), part(L"([0-9])[.,]([0-9]+)"), digits(L"[0-9]+");
        const std::string percent = numbers["percent"].text;
        const std::wstring point = L" " + wide(numbers["point"].text), both = L" " + wide(numbers["and"].text) + L" ";
        using Match = std::wsmatch;
        std::wstring s = each(thousands, tidy(text), [](const Match& m) { return m.str(1); });
        s = each(share, s, [&](const Match& m) { return L" " + wide(put(percent, narrow(m.str(1)))) + L" "; });
        std::wstring o;
        for (wchar_t c : s) { if (c == L'%') o += L" " + wide(put(percent, "")) + L" "; else if (c == L'&') o += both; else o += c; }
        s = each(part, o, [&](const Match& m) { std::wstring r = m.str(1) + point; for (wchar_t c : m.str(2)) { r += L' '; r += c; } return r; });
        return each(digits, s, [&](const Match& m) { return L" " + wide(number(narrow(m.str()))) + L" "; });
    }

    /// The sounds of a word, or of a whole phrase in a language without spaces.
    std::wstring word(const std::wstring& w) const {
        std::wstring o;
        const auto ready = words.find(w);
        if (ready != words.end()) o = ready->second;
        else if (!solid) o = read(w);
        else {   // known words first, the longest that starts at each place. The rules read what is left in between
            size_t start = 0;
            for (size_t i = 0; i < w.size();) {
                size_t n = std::min(longest, w.size() - i);
                auto hit = words.end();
                while (n > 1 && (hit = words.find(w.substr(i, n))) == words.end()) n--;
                if (n > 1) { o += read(w.substr(start, i - start)) + hit->second; start = i + n; }
                i += std::max<size_t>(n, 1);
            }
            o += read(w.substr(start));
        }
        if (o.find(L'\u02c8') != std::wstring::npos) return o;
        static const std::wstring vowels = L"a\u0251\u00e6\u028c\u0250\u0254\u0252\u025be\u025c\u026aio\u00f8\u0153\u028auy\u028f\u0289\u026f\u0264\u025d\u025a\u0268";
        Ints starts;
        for (size_t i = 0; i < o.size(); i++) if (vowels.find(o[i]) != std::wstring::npos && (i == 0 || vowels.find(o[i - 1]) == std::wstring::npos)) starts.push_back(int(i));
        if (!starts.empty()) o.insert(o.begin() + starts[accent > 0 ? 0 : std::max(0, int(starts.size()) + accent)], L'\u02c8');
        return o;
    }

private:
    std::unordered_map<std::wstring, std::wstring> swap, words;
    std::unordered_map<wchar_t, wchar_t> kinds;
    Json numbers;
    bool solid;
    std::string gap;
    int accent;
    size_t longest = 0;

    static std::vector<std::wstring> split(const std::wstring& s, wchar_t by) { std::vector<std::wstring> o; size_t a = 0; for (size_t i; (i = s.find(by, a)) != std::wstring::npos; a = i + 1) o.push_back(s.substr(a, i - a)); o.push_back(s.substr(a)); return o; }
    static std::string put(std::string s, const std::string& in) { const size_t i = s.find('*'); return i == std::string::npos ? s : s.replace(i, 1, in); }
    template <class F> static std::wstring each(const std::wregex& r, const std::wstring& s, F to) {
        std::wstring o; size_t from = 0;
        for (std::wsregex_iterator m(s.begin(), s.end(), r), end; m != end; ++m) { o += s.substr(from, size_t(m->position()) - from) + to(*m); from = size_t(m->position() + m->length()); }
        return o + s.substr(from);
    }
    // The sounds of letters by the rules alone
    std::wstring read(const std::wstring& w) const {
        std::wstring o;
        const std::wstring s = L"###" + w + L"###";
        for (size_t i = 3; i < w.size() + 3; i++) {
            const auto all = rules.find(s[i]);
            if (all != rules.end()) for (auto& r : all->second) if (fits(r.right, s, i + 1) && fits(r.left, s, i - r.left.size())) { o += r.sounds; break; }
        }
        return o;
    }
    // Whether a rule's surroundings match. A digit in them stands for a kind of letter
    bool fits(const std::wstring& p, const std::wstring& s, size_t at) const {
        for (size_t i = 0; i < p.size(); i++) if (p[i] != s[at + i]) { if (p[i] > L'9') return false; const auto k = kinds.find(s[at + i]); if (k == kinds.end() || k->second != p[i]) return false; }
        return true;
    }
    std::string number(const std::string& s) const {
        const Json& small = numbers["small"], & years = numbers["years"];
        if (s.size() > 12 || (s.size() > 1 && s[0] == '0')) { std::string o; for (char c : s) o += (o.empty() ? "" : " ") + small[size_t(c - '0')].text; return o; }
        const long long n = std::stoll(s), e = n % 100;
        if (!years.list.empty() && n >= 1100 && n < 2100 && n % 1000 >= 100) return small[size_t(n / 100)].text + " " + (e == 0 ? years[1].text : (e < 10 ? years[0].text + " " : "") + small[size_t(e)].text);
        return say(n);
    }
    std::string say(long long n) const {
        const Json& small = numbers["small"];
        if (n < 100) return small[size_t(n)].text;
        if (n < 1000) { const std::string h = numbers["hundreds"][size_t(n / 100 - 1)].text; const size_t i = h.find('/'); return n % 100 == 0 ? h.substr(0, i) : h.substr(i == std::string::npos ? 0 : i + 1) + numbers["joiner"].text + small[size_t(n % 100)].text; }
        for (auto& u : numbers["units"].list) {
            const long long value = (long long)u[0].number;
            if (n < value) continue;
            const long long c = n / value, rest = n % value;
            const std::string head = u[c == 1 ? 1 : c == 2 ? 2 : u.list.size() > 4 && (c % 100 > 19 || c % 100 == 0) ? 4 : 3].text;
            return (c > 2 ? put(head, say(c)) : head) + (rest ? gap + say(rest) : "");
        }
        return "";
    }
};

/// Text to sounds, and sounds to mouth shapes.
class Reader {
public:
    std::vector<std::shared_ptr<const Language>> languages;
    explicit Reader(std::shared_ptr<const Face> face) : f(std::move(face)) { for (auto& e : f->reading.map) add(e.second); }

    /// Adds a language from the bytes of a .lang file.
    std::string learn(const std::vector<uint8_t>& b) { const auto c = Face::unpack(b, "MASL", ".lang"); return add(Json::parse(std::string(c.begin(), c.end()))); }

    /// Text to sounds, written in the phonetic alphabet. Text is UTF-8.
    std::string ipa(const std::string& given, const std::string& lang = "auto") const {
        const std::wstring text = wide(given);
        const Language* own = lang == "auto" ? guess(text) : find(lang), & en = *find("en");
        if (!own) throw std::invalid_argument("The language \"" + lang + "\" isn't loaded. Load " + lang + ".lang with learn(), or pass phonetic text with the language \"ipa\"");
        auto latin = [&](wchar_t c) { const std::wstring x = en.tidy(std::wstring(1, c)); return x.size() == 1 && en.knows(x[0]); };
        const std::wstring t = own->plain(text), stops = L".!?\u2026", breaks = L",;:\u2013\u2014";
        std::wstring o;
        bool strange = false, said = false;
        for (size_t i = 0; i < t.size();) {
            size_t j = i;
            const wchar_t c = t[i];
            std::wstring word;
            while (j < t.size() && own->knows(t[j])) j++;
            if (j > i) word = own->word(t.substr(i, j - i));
            else if (stops.find(c) != std::wstring::npos) o += L'.';
            else if (breaks.find(c) != std::wstring::npos) o += L',';
            else if (latin(c)) {   // a word in Latin letters, in a language that has others
                while (j < t.size() && !own->knows(t[j]) && latin(t[j])) j++;
                word = en.word(en.tidy(t.substr(i, j - i)));
            } else if ((c >= 0x370 && c < 0x2000) || (c >= 0x3040 && c < 0xd800)) strange = true;
            if (!word.empty()) { o += (o.empty() ? L"" : L" ") + word; said = true; }
            i = std::max(j, i + 1);
        }
        if (strange && !said) throw std::invalid_argument(own->name + " can't be read in this alphabet. Choose another language, or pass phonetic text with the language \"ipa\"");
        return narrow(o);
    }

    /// Sounds to mouth shapes in time. It can go on from the piece before.
    Line cues(const std::string& ipa, double rate, const Line& before = {}) const {
        // Kokoro has letters of its own for some sounds
        static const std::map<wchar_t, const wchar_t*> kokoro{{L'A', L"e\u026a"}, {L'I', L"a\u026a"}, {L'O', L"o\u028a"}, {L'W', L"a\u028a"}, {L'Y', L"\u0254\u026a"}, {L'Q', L"\u0259\u028a"}, {L'\u1d4a', L"\u0259"}, {L'\u1d7b', L"\u026a"}};
        std::wstring s;
        for (wchar_t c : wide(ipa)) { const size_t k = std::wstring(L"\u00e3\u00f5\u1ebd\u0129\u0169").find(c); if (k != std::wstring::npos) s += L"aoeiu"[k]; else if (c == L'\u0327' && !s.empty() && s.back() == L'c') s.back() = L'\u00e7'; else if (kokoro.count(c)) s += kokoro.at(c); else if (c != L'\u0361' && c != L'\u035c') s += c; }
        Line o;
        double t = 0;
        bool stress = before.stress, fresh = before.fresh;
        for (size_t i = 0; i < s.size();) {
            size_t n = 1;
            for (size_t k = 3; k > 1; k--) if (i + k <= s.size() && f->ipa.count(narrow(s.substr(i, k)))) { n = k; break; }
            const std::wstring key = s.substr(i, n);
            i += n;
            Cue c{0, 1, 0, t, 0};
            double secs;
            auto hit = f->ipa.find(narrow(key));
            if (hit != f->ipa.end()) {
                const Nums& h = hit->second;
                const bool strong = stress && h[0] >= 1 && h[0] <= 11 && key != L"j" && key != L"w" && key != L"\u0265";
                c.id = int(h[0]); c.strength = h[1] * (strong ? 1.12 : 1); secs = h[2] * (i < s.size() && s[i] == L'\u02d0' ? 1.45 : 1) * (strong ? 1.2 : 1); c.stress = strong ? (fresh ? 2 : 1) : 0;
                if (strong) stress = fresh = false;
            } else if (key == L"\u02c8" || key == L"'") { stress = true; continue; }
            else if (key == L"." && i < s.size() && f->ipa.count(narrow(s.substr(i, 1)))) continue;   // it only parts syllables
            else if (std::wstring(L".!?\u2026\u2016").find(key) != std::wstring::npos) { secs = 0.5; fresh = true; }
            else if (std::wstring(L",;:|\u2013\u2014").find(key) != std::wstring::npos) { c.strength = 0.8; secs = 0.26; fresh = true; }
            else continue;
            c.to = t += secs / rate;
            o.list.push_back(c);
        }
        o.length = t + 0.18; o.stress = stress; o.fresh = fresh;
        return o;
    }

    /// One sound with a time: the number or the name of a mouth shape, or phonetic text of any length. The line is empty for marks alone, such as a stress.
    Line piece(int id, const Line& before) const {
        if (id < 0 || size_t(id) >= f->visemes.size()) throw std::invalid_argument("Unknown viseme " + std::to_string(id));
        return {{{id, 1, 0, 0, 1}}, 1, before.stress, before.fresh};
    }
    Line piece(const std::string& text, const Line& before) const {
        std::string name = text;
        for (char& c : name) if (c >= 'A' && c <= 'Z') c = char(c + 32);
        const Json& known = f->names[name];
        if (known.kind == Json::Number) return piece(known.whole(), before);
        Line l = cues(text, 1, before);
        const bool pause = !l.list.empty() || text.find_first_not_of(" \t\r\n") == std::string::npos;
        l.trim();
        if (l.list.empty() && pause) l.list = piece(0, before).list;
        return l;
    }
    /// Sounds with their times to mouth shapes in time.
    template <class Sound> Line timed(const std::vector<std::pair<Sound, double>>& sounds, double length) const {
        std::vector<std::pair<std::vector<Cue>, double>> parts;
        Line before, o;
        for (auto& x : sounds) { before = piece(x.first, before); if (!before.list.empty()) parts.emplace_back(before.list, x.second); }
        for (size_t i = 0; i < parts.size(); i++) {
            const auto& p = parts[i].first;
            const bool many = p.size() > 1;
            const double at = parts[i].second, own = p.back().to;
            double end = i + 1 < parts.size() ? parts[i + 1].second : std::max(length, at + (many ? own : 0.14));
            if (many || p.back().id != 0) end = std::min(end, at + (many ? 1.5 * own : 0.45));   // a shape never lingers: after a long gap the mouth relaxes
            for (auto& c : p) o.list.push_back({c.id, c.strength, c.stress, at + c.from / own * (end - at), at + c.to / own * (end - at)});
        }
        o.length = std::max(length, (o.list.empty() ? 0 : o.list.back().to) + 0.18);
        return o;
    }

private:
    std::shared_ptr<const Face> f;

    const Language* find(const std::string& code) const { for (auto& l : languages) if (l->code == code) return l.get(); return nullptr; }
    std::string add(const Json& d) {
        auto l = std::make_shared<const Language>(d);
        for (auto& x : languages) if (x->code == l->code) { x = l; return l->code; }
        languages.push_back(l);
        return l->code;
    }
    // The loaded language that fits a text best
    const Language* guess(const std::wstring& text) const {
        const Language* best = find("en");
        int most = -1;
        for (auto& l : languages) {
            const std::wstring t = l->tidy(text);
            int score = 0;
            for (size_t i = 0; i < t.size(); i++) {
                const size_t from = i;
                for (; i < t.size() && l->knows(t[i]); i++) score += t[i] < 128 ? 1 : 4;
                if (l->common.count(t.substr(from, i - from))) score += 4 * int(i - from);
            }
            if (score > most) { best = l.get(); most = score; }
        }
        return best;
    }
};

// ---- The player ---------------------------------------------------------------------------------------------------

/// The colours of the dots: one colour, those of the photo, or by depth.
enum class Mode { mono, photo, depth };
enum class Side { left, right, both };

/// Moves a face over time. Call step() for every frame, then paint().
class Player {
public:
    using Color = std::array<double, 3>;
    Mode mode = Mode::mono;
    /// Colours from 0 to 1. Without a background it is see-through.
    Color mono{0.80, 0.93, 0.92}, near_{1, 0.80, 0.62}, far_{0.16, 0.36, 0.44};
    std::optional<Color> background;
    /// A colour halfway between near_ and far_ for depth mode. Without it they blend directly.
    std::optional<Color> mid;
    double zoom = 1, dotSize = 1, idle = 1;
    bool sway = true, blinks = true, glances = true;
    const std::shared_ptr<const Face> face;
    Reader reader;
    // The dots of the face as they are now, for tests and for your own drawing
    Nums pos, visible, light;
    std::array<double, 9> turnedBy{};

    /// The same seed, from 1 to 2147483646, gives the same blinks and small movements.
    explicit Player(std::shared_ptr<const Face> f, long long seed = 0)
        : face(std::move(f)), reader(face), pos(face->positions), visible(face->count, 1), light(face->count, 1), S(int(face->shapes.size())), N(face->count), seed(seed > 0 ? seed : 1 + std::random_device{}() % 2147483645),
          cur(face->points), base(S), weights(S), flatU(N), flatV(N), own(N), part(N) {
        auto find = [&](const char* n) { return face->shape(n); };
        blinkL = find("blinkL"); blinkR = find("blinkR"); lidsUp = find("lidsUp"); lidsDown = find("lidsDown"); mouthClose = find("mouthClose"); jawOpen = find("jawOpen"); lipsShut = find("lipsShut"); lowerLipUp = find("lowerLipUp"); tongueShow = find("tongueShow");
        const char* two[5][2] = {{"eyeWideL", "eyeWideR"}, {"smileL", "smileR"}, {"sneerL", "sneerR"}, {"browInnerL", "browInnerR"}, {"browOuterL", "browOuterR"}};
        int* where[5] = {openWide, smile, sneer, inner, outer};
        for (int i = 0; i < 5; i++) for (int k = 0; k < 2; k++) where[i][k] = find(two[i][k]);
        light0 = lit();
        for (double& p : phase) p = between(0, 6.28);
        lifeNext = between(0.8, 1.8); lifeShift = between(1.5, 3);
        for (int k = 0; k < 2; k++) {   // 1: lid shadow, 2: the clean eyeball under it
            const Ints& g = face->groups.at(k == 0 ? "eyeR" : "eyeL");
            std::fill_n(part.begin() + g[0], face->shadow[k], 1); std::fill_n(part.begin() + g[0] + g[1] - face->under[k], face->under[k], 2);
        }
        const Nums &r = face->balls[0], &l = face->balls[1], &c = face->colors;
        middle = {(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35}; apart = (l[0] - r[0]) / 2000;
        flatten();
        for (int i = 0; i < N; i++) own[i] = c[i * 3] * 0.3 + c[i * 3 + 1] * 0.59 + c[i * 3 + 2] * 0.11;
        Nums bright;
        for (int i = 0; i < face->groups.at("skin")[1]; i += 7) bright.push_back(own[i]);
        std::sort(bright.begin(), bright.end());
        lift = clamp(0.66 / std::max(0.05, bright[size_t(bright.size() * 0.8)]), 0.85, 2.6);
        turnedBy = rotation(0, 0, 0);
    }

    // -- What you can tell it

    /// The names that express() takes.
    const std::vector<std::string>& expressions() const { return face->expressionNames; }
    /// The names for enter(), exit() and animate().
    const std::vector<std::string>& animations() const { return face->moveNames; }

    /// An expression: see expressions(). It stays until the next one, also while the face talks.
    void express(const std::string& name) {
        if (std::find(expressions().begin(), expressions().end(), name) == expressions().end()) throw std::invalid_argument("Unknown expression \"" + name + "\"");
        if (tour >= 0 || loop) stop();
        begin(name);
    }
    /// Shows what the face can do: "auto" goes through everything, "talk" repeats a sample speech.
    void demo(const std::string& name = "auto") {
        if (name != "auto" && name != "talk") throw std::invalid_argument("Unknown demo \"" + name + "\"");
        stop();
        if (name == "talk") speech(); else { tour = 0; perform(); }
    }
    /// Your own mix of shapes, such as {{"smile", 0.6}, {"browOuterL", 1}}.
    void shape(const std::map<std::string, double>& mix) {
        express("neutral");
        Nums c(S);
        for (auto& e : mix) {
            const int i = face->shape(e.first), l = face->shape(e.first + "L"), r = face->shape(e.first + "R");
            if (i < 0 && l < 0 && r < 0) throw std::invalid_argument("Unknown shape \"" + e.first + "\"");
            if (i >= 0) c[i] += e.second; else { if (l >= 0) c[l] += e.second; if (r >= 0) c[r] += e.second; }
        }
        custom = c;
    }
    void blink() { lids.push_back({Side::both, 0.05, 0}); }
    /// Left or right, as the person sees it.
    void wink(Side side = Side::right) { lids.push_back({side, 0.28, 0}); }
    /// Turns the eyes: right and up, -1 to 1.
    void look(double x, double y = 0) { spot.reset(); lookAt = Two{clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)}; since = 0; }
    /// Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves.
    void follow(double x, double y) { lookAt.reset(); spot = Two{x, y}; }
    /// The eyes wander by themselves again, after look() or follow().
    void lookAround() { if (lookAt) since = 0; lookAt.reset(); spot.reset(); }
    /// Holds one of the 22 mouth shapes, for live speech.
    void viseme(int id, double strength = 1) {
        const MouthShape& v = face->visemes.at(id);
        if (tour >= 0 || loop) express("neutral");
        hush(); since = 0; held = Nums(S);
        add(*held, v.pose, strength * (v.to.empty() ? 1 : 0.5)); add(*held, v.to, strength * 0.5);
    }
    /// Lets go of the mouth shape.
    void releaseMouth() { held.reset(); }
    /// The number of a mouth shape from a name such as "PP" or a phonetic letter.
    int visemeOf(std::string name) const {
        const auto hit = face->ipa.find(name);
        std::transform(name.begin(), name.end(), name.begin(), [](unsigned char c) { return char(c < 128 ? std::tolower(c) : c); });
        const Json& n = face->names[name];
        if (n.kind == Json::Number) return n.whole();
        if (hit == face->ipa.end()) throw std::invalid_argument("Unknown viseme \"" + name + "\"");
        return int(hit->second[0]);
    }
    /// Moves the lips with a voice: mouth shapes with their times in seconds, as speech synthesizers give them, in order.
    /// With a clock, a function that says how far your sound is in seconds, the lips follow it, wait for it, and pause and end with it.
    void speak(const std::vector<std::pair<int, double>>& timed, double length = 0, std::function<double()> clock = {}) {
        talk(reader.timed(timed, length)); sound = std::move(clock);
    }
    /// The same with phonetic text (UTF-8): one letter, a whole word, or marks and pauses between them. Names such as "PP" work too.
    void speak(const std::vector<std::pair<std::string, double>>& timed, double length = 0, std::function<double()> clock = {}) {
        talk(reader.timed(timed, length)); sound = std::move(clock);
    }
    /// Adds a language to mime(), from a .lang file or its bytes. Returns its code.
    std::string learn(const std::string& path) {
        std::ifstream file(path, std::ios::binary);
        if (!file) throw std::runtime_error("Can't open " + path);
        return learn(std::vector<uint8_t>(std::istreambuf_iterator<char>(file), {}));
    }
    std::string learn(const std::vector<uint8_t>& file) { return reader.learn(file); }
    /// The languages that mime() can read now. English is always there.
    std::vector<std::string> languages() const { std::vector<std::string> o; for (auto& l : reader.languages) o.push_back(l->code); return o; }
    /// Moves the lips to a text (UTF-8). It makes no sound. The language is "en" or one from learn(), or "ipa" for any language in the phonetic alphabet.
    /// If your voice doesn't tell the times that speak() needs, the lips can still go along with it: pass its length in seconds, and a clock as for speak().
    void mime(const std::string& text, const std::string& lang = "auto", double rate = 1, double length = 0, std::function<double()> clock = {}) {
        talk(reader.cues(lang == "ipa" ? text : reader.ipa(text, lang), rate).fit(length)); sound = std::move(clock);
    }
    /// Ends the speech, a held mouth shape or a demo.
    void stop() { hush(); held.reset(); tour = -1; }
    bool speaking() const { return line.has_value(); }
    /// How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face.
    double mouthOpen() const { return clamp(weights[jawOpen] - weights[mouthClose], 0, 1); }
    /// How strong a shape is now, by the names that shape() takes. Without L or R it is the average of both sides.
    double weight(const std::string& name) const {
        const int i = face->shape(name), l = face->shape(name + "L"), r = face->shape(name + "R");
        if (i < 0 && (l < 0 || r < 0)) throw std::invalid_argument("Unknown shape \"" + name + "\"");
        return i >= 0 ? weights[i] : (weights[l] + weights[r]) / 2;
    }
    /// Turns the head: left and right, up and down, in radians.
    void turn(double y, double p = 0, bool smoothly = true) {
        const Two to{clamp(y, -1.15, 1.15), clamp(p, -0.7, 0.7)};
        touched = true; since = 0; back.reset();
        if (smoothly) back = to; else { yaw = to[0]; pitch = to[1]; }
    }
    /// The dots arrive, leave or play in place: see animations(). Without seconds it takes its own time.
    void enter(const std::string& name = "gather", double seconds = -1) { start(name, "enter", seconds); }
    void exit(const std::string& name = "burst", double seconds = -1) { if (!leaving()) start(name, "exit", seconds); }
    void animate(const std::string& name, double seconds = -1) {
        const auto m = face->moves.find(name);
        const std::string way = m == face->moves.end() ? "fun" : m->second.group;
        if (way != "enter" && leaving()) start("dissolve", "enter", 0.5);
        start(name, way, seconds);
    }

    // -- One moment further

    /// Moves everything on by some seconds.
    void step(double dt) {
        if (act) {
            act->t += dt * act->speed; act->clock += dt;
            if (act->t >= act->length) { const auto next = waiting; act.reset(); waiting.reset(); if (next) run(*next); }
        }
        if (sway && !touched) {
            clock += dt;
            yaw += (std::sin(clock * 0.55) * 0.5 - yaw) * std::min(1.0, dt * 3); pitch += (std::sin(clock * 0.37) * 0.1 - pitch) * std::min(1.0, dt * 3);
        } else if (back) {
            const double k = 1 - std::exp(-dt * 5);
            yaw += ((*back)[0] - yaw) * k; pitch += ((*back)[1] - pitch) * k;
            if (std::abs((*back)[0] - yaw) + std::abs((*back)[1] - pitch) < 1e-3) back.reset();
        }
        behave(dt);
        deform(1 - std::exp(-dt * 45));
    }

    // -- The picture

    struct Dot { double x, y, size, red, green, blue, opacity; };

    /// The dots as they are now for a picture of this size; those at the back come first. Sizes are in pixels, colours from 0 to 1.
    const std::vector<Dot>& dots(int width, int height) {
        aspect = double(width) / height;
        found.clear(); depth.clear(); sorted.clear();
        if (gone && !act) return sorted;
        const double fit = std::min(1.0, aspect / 0.98), tall = 1 / (0.76 * zoom * fit), px = 0.92 * fit * zoom * height * dotSize, scale = 0.76 * fit * zoom;
        const auto R = turnedBy;
        const Nums &C = face->colors, &F = face->normals;
        const Color half = mid ? *mid : Color{(near_[0] + far_[0]) / 2, (near_[1] + far_[1]) / 2, (near_[2] + far_[2]) / 2};
        auto rotate = [&R](double& x, double& y, double& z) { const double a = x, b = y, c = z; x = R[0] * a + R[3] * b + R[6] * c; y = R[1] * a + R[4] * b + R[7] * c; z = R[2] * a + R[5] * b + R[8] * c; };
        const Move* m = act ? act->move : nullptr;
        const double* get[15] = {};
        if (m) {
            const double k = act->length > 0 ? std::min(1.0, act->t / act->length) : 1;
            const Nums v = m->run({act->enters ? 1 - k : k, act->clock, tall * aspect, tall});
            while (int(lanes.size()) < m->lanes) lanes.emplace_back(N);
            auto& s = lanes;
            for (int i = 0; i < N; i++) {
                double x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = F[i * 3], b = F[i * 3 + 1], c = F[i * 3 + 2];
                s[6][i] = x; s[7][i] = y;
                if (m->view) { rotate(x, y, z); rotate(a, b, c); }
                s[0][i] = x; s[1][i] = y; s[2][i] = z; s[3][i] = a; s[4][i] = b; s[5][i] = c;
                s[8][i] = std::fmod(i * 0.61803398875, 1); s[9][i] = std::fmod(i * 0.7548776662, 1); s[10][i] = std::fmod(i * 0.5698402910, 1); s[11][i] = flatU[i]; s[12][i] = flatV[i];
            }
            m->all(v, s, N);
            for (int j = 0; j < 15; j++) get[j] = m->out[j] >= 0 ? s[m->out[j]].data() : j < 6 ? s[j].data() : nullptr;
        }
        auto from = [&](int j, int i, double plain) { return get[j] ? get[j][i] : plain; };
        for (int i = 0; i < N; i++) {
            const double alive = visible[i], deep = pos[i * 3 + 2];
            if (alive < 0.05) continue;
            double x = from(0, i, pos[i * 3]), y = from(1, i, pos[i * 3 + 1]), z = from(2, i, deep), a = from(3, i, F[i * 3]), b = from(4, i, F[i * 3 + 1]), c = from(5, i, F[i * 3 + 2]);
            const double fade = from(6, i, 1), glow = from(7, i, 0), grow = from(8, i, 1), loose = from(9, i, 0), dyed = from(10, i, 0), even = from(11, i, 0);
            if (!m || !m->view) { rotate(x, y, z); rotate(a, b, c); }
            const double w = 5.2 - z;
            if (w < 0.1) continue;
            const double close = 5.2 / w, lum = std::min(1.0, own[i] * lift) * (1 - even) + 0.72 * even, facing = (c * w - a * x - b * y) / std::sqrt(x * x + y * y + w * w) * (1 - loose) + loose;
            const double alpha = clamp(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(alive, 0, 0.6);
            if (alpha < 0.12) continue;
            const double bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * light[i] * (1 + glow), D = mode == Mode::depth ? ramp(deep, -0.75, 0.8) : 0;
            double rgb[3];
            for (int j = 0; j < 3; j++) {
                double q = mode == Mode::photo ? std::pow(C[i * 3 + j], 0.96) * 1.12 + 0.035 : mode == Mode::mono ? mono[j] * (0.16 + 1.05 * lum) : (D < 0.5 ? far_[j] + (half[j] - far_[j]) * D * 2 : half[j] + (near_[j] - half[j]) * (D * 2 - 1)) * (0.5 + 0.75 * lum);
                if (dyed != 0) q += (from(12 + j, i, 1) * (0.3 + 0.85 * lum) - q) * dyed;
                rgb[j] = clamp(q * bright, 0, 1);
            }
            found.push_back({(x * close * scale / aspect + 1) * width / 2, (1 - y * close * scale) * height / 2, std::max(1.0, px * close * grow * face->sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive)), rgb[0], rgb[1], rgb[2], alpha});
            depth.push_back(z);
        }
        // From back to front, in one pass over 4096 steps of depth. That is much faster than sorting.
        if (found.empty()) return sorted;
        const auto ends = std::minmax_element(depth.begin(), depth.end());
        const double low = *ends.first, k = 4095 / std::max(1e-9, *ends.second - low);
        std::vector<int> count(4097);
        for (double d : depth) count[int((d - low) * k) + 1]++;
        for (int i = 0; i < 4096; i++) count[i + 1] += count[i];
        sorted.resize(found.size());
        for (size_t i = 0; i < found.size(); i++) sorted[count[int((depth[i] - low) * k)]++] = found[i];
        return sorted;
    }

    /// Draws the face into a picture: 4 bytes per pixel, red, green, blue, opacity, with the colours already multiplied by the opacity.
    void paint(int width, int height, uint8_t* pixels) {
        uint8_t fill[4] = {};
        if (background) { for (int j = 0; j < 3; j++) fill[j] = uint8_t((*background)[j] * 255 + 0.5); fill[3] = 255; }
        for (int i = 0; i < width * height; i++) std::copy(fill, fill + 4, pixels + i * 4);
        for (const Dot& d : dots(width, height)) {
            const double half = d.size / 2, r = d.red * 255, g = d.green * 255, b = d.blue * 255;
            const int x0 = std::max(0, int(std::floor(d.x - half))), x1 = std::min(width - 1, int(std::ceil(d.x + half))), y0 = std::max(0, int(std::floor(d.y - half))), y1 = std::min(height - 1, int(std::ceil(d.y + half)));
            for (int v = y0; v <= y1; v++) for (int u = x0; u <= x1; u++) {
                const double dx = (u + 0.5 - d.x) / half, dy = (v + 0.5 - d.y) / half, q = dx * dx + dy * dy;
                if (q >= 1) continue;
                const double a = q < 0.6084 ? d.opacity : d.opacity * (1 - ramp(std::sqrt(q), 0.78, 1)), rest = 1 - a;
                uint8_t* p = pixels + (size_t(v) * width + u) * 4;
                p[0] = uint8_t(r * a + p[0] * rest + 0.5); p[1] = uint8_t(g * a + p[1] * rest + 0.5); p[2] = uint8_t(b * a + p[2] * rest + 0.5); p[3] = uint8_t(255 * a + p[3] * rest + 0.5);
            }
        }
    }

private:
    using Two = std::array<double, 2>;
    struct Lid { Side side; double hold, at; };
    struct Act { const Move* move; bool exits, enters; double length, t = 0, clock = 0, speed = 1; };
    struct Small { double hold, rise, fall, size; const Nums* pose; double nod, at; };
    static constexpr double lookX = 0.46, lookY = 0.4;

    const int S, N;
    long long seed;
    Nums cur, light0, base, weights, flatU, flatV, own;
    std::vector<uint8_t> part;
    int blinkL, blinkR, lidsUp, lidsDown, mouthClose, jawOpen, lipsShut, lowerLipUp, tongueShow, openWide[2], smile[2], sneer[2], inner[2], outer[2];
    std::array<double, 3> middle{}, head{}, eyes{}, seat{}, at{}, speed{};
    std::array<double, 12> phase{};
    Two swayed{}, glance{};
    double apart = 0, lift = 1, yaw = 0, pitch = 0, clock = 0, since = 0, tourLeft = 0, lineAt = 0, heard = 0, quiet = 0, nextBlink = 1.8, nextGlance = 1.2, aspect = 1, lifeT = 0, lifeNext = 0, lifeShift = 0;
    std::optional<Two> back, lookAt, spot;
    std::optional<Nums> custom, held;
    std::optional<Line> line;
    std::function<double()> sound;
    std::optional<Act> act, waiting;
    bool touched = false, loop = false, hearing = false, gone = false, covered = false;
    std::string expression = "neutral";
    int tour = -1;
    std::vector<Lid> lids;
    std::vector<Small> running;
    std::vector<Nums> lanes;
    std::vector<Dot> found, sorted;
    Nums depth;

    double random() { seed = seed * 48271 % 2147483647; return double(seed) / 2147483647; }
    double between(double a, double b) { return a + random() * (b - a); }
    static void add(Nums& to, const Nums& pairs, double k) { for (size_t i = 0; i < pairs.size(); i += 2) to[size_t(pairs[i])] += pairs[i + 1] * k; }

    void begin(const std::string& name) { expression = name; custom.reset(); since = 0; }
    void speech() { begin("neutral"); line = reader.cues(reader.ipa(face->text, "en"), 1); lineAt = 0; loop = true; }
    void perform() { const auto& t = face->tour[tour]; tourLeft = t.second; hush(); if (t.first == "talk") speech(); else begin(t.first); }
    void talk(const Line& l) {
        if (tour >= 0 || loop) express("neutral");
        hush(); held.reset(); line = l; lineAt = heard = quiet = 0;
    }
    void hush() { line.reset(); sound = nullptr; loop = false; }
    bool leaving() const { return waiting ? waiting->exits : act ? act->exits : gone; }
    void start(const std::string& name, const std::string& way, double seconds) {
        const auto m = face->moves.find(name);
        if (m == face->moves.end()) throw std::invalid_argument("Unknown animation \"" + name + "\"");
        const Act next{&m->second, way == "exit", way == "enter", seconds >= 0 ? seconds : m->second.seconds};
        if (act) { waiting = next; act->speed = std::max(act->speed, (act->length - act->t) / 0.3); } else run(next);
    }
    void run(const Act& a) { act = a; gone = a.exits; }

    int mouthAt(double t, Nums& out) const {   // neighbouring shapes blend, firm ones win
        double total = 0;
        int stress = 0;
        for (const Cue& c : line->list) {
            if (c.to < t - 0.16) continue;
            if (c.from > t + 0.16) break;
            const MouthShape& v = face->visemes[c.id];
            const double d = t < c.from ? c.from - t : t > c.to ? t - c.to : 0, w = v.hold * std::exp(-(d / 0.05) * (d / 0.05)), g = v.to.empty() ? 0 : clamp(((t - c.from) / std::max(1e-9, c.to - c.from) - 0.3) / 0.5, 0, 1);
            add(out, v.pose, (1 - g) * c.strength * w); add(out, v.to, g * c.strength * w);
            total += w;
            if (d == 0 && c.stress > 0) stress = c.stress;
        }
        if (total < 0.02) { std::fill(out.begin(), out.end(), 0.0); out[lipsShut] = 0.4; return 0; }
        for (double& v : out) v /= std::max(total, 0.6);
        return stress;
    }
    double drift(int i) const { return 0.55 * std::sin(lifeT * 0.43 + phase[i]) + 0.3 * std::sin(lifeT * 0.97 + phase[i + 4]) + 0.15 * std::sin(lifeT * 2.2 + phase[i + 8]); }

    // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
    bool living(double dt, double strength, bool quiet, Nums& target, std::array<double, 3>& moved) {
        lifeT += dt; lifeShift -= dt; lifeNext -= dt;
        bool blinked = false;
        double nod = 0;
        if (lifeShift <= 0) {
            std::array<double, 3> to;
            to[0] = between(-0.085, 0.085); to[1] = between(-0.045, 0.05); to[2] = between(-0.06, 0.06);
            blinked = std::abs(to[0] - seat[0]) > 0.07 && random() < 0.6;
            seat = to; lifeShift = between(2.2, 6.5);
        }
        for (int i = 0; i < 3; i++) { speed[i] += ((seat[i] - at[i]) * 14 - speed[i] * 6.4) * dt; at[i] += speed[i] * dt; }
        const double breath = std::sin(lifeT * 1.55 + 0.35 * std::sin(lifeT * 0.31));
        if (lifeNext <= 0) {
            std::vector<const Habit*> able;
            double sum = 0;
            for (const Habit& h : face->habits) if (!(quiet && h.rest)) { able.push_back(&h); sum += h.often; }
            double r = random() * sum;
            const Habit* h = able[0];
            for (const Habit* x : able) if ((r -= x->often) <= 0) { h = x; break; }
            Small s{};
            s.hold = between(h->from, h->to); s.rise = between(0.14, 0.32); s.fall = between(0.3, 0.7); s.size = between(0.65, 1.2);
            s.pose = h->sided && random() >= 0.5 ? &h->right : &h->left; s.nod = between(-0.012, 0.018);
            running.push_back(s);
            lifeNext = between(0.7, 3.4);
            if (random() < 0.2) lifeNext += 2;
        }
        for (int k = 0; k < 2; k++) { target[sneer[k]] += 0.05 * std::max(0.0, breath) * strength; target[inner[k]] += (0.05 + 0.05 * drift(3)) * strength; target[outer[k]] += (0.05 + 0.05 * drift(2)) * strength; }
        for (Small& h : running) {
            h.at += dt;
            const double k = ramp(h.at, 0, h.rise) * (1 - ramp(h.at, h.rise + h.hold, h.rise + h.hold + h.fall)) * h.size;
            add(target, *h.pose, k * strength); nod += h.nod * k;
        }
        running.erase(std::remove_if(running.begin(), running.end(), [](const Small& h) { return h.at >= h.rise + h.hold + h.fall; }), running.end());
        moved = {(at[0] + 0.02 * drift(0)) * strength, (at[1] + 0.012 * drift(1) + 0.007 * breath + nod) * strength, (at[2] + 0.014 * drift(2)) * strength};
        return blinked;
    }

    // How far the line is: by its own time, or as far as its sound.
    void hear(double dt) {
        hearing = true;
        if (!sound) lineAt += dt;
        else {
            const double told = sound(), now = told > 0 ? told : 0;
            if (now != heard) {
                if (now == 0) return hush();   // back at the start: the sound has ended
                heard = lineAt = now; quiet = 0;
            } else if (now > 0 && (quiet += dt) < 0.25) lineAt += dt;   // many players only tell their place now and then
            hearing = now > 0 && quiet < 0.25;   // waiting, paused or over: the mouth rests
            if (now > 0 && !hearing && (line->list.empty() || now > line->list.back().from - 0.3)) return hush();
        }
        if (lineAt >= line->length) { if (loop) lineAt = 0; else hush(); }
    }

    void behave(double dt) {
        since += dt;
        if (tour >= 0 && (tourLeft -= dt) <= 0) { tour = (tour + 1) % int(face->tour.size()); perform(); }
        const Expression& e = face->expressions.at(expression);
        const bool moving = e.moving && !custom;
        Nums target = custom ? *custom : Nums(S);
        std::array<double, 3> turned{}, moved{};
        std::optional<Two> ahead;
        if (!custom) {
            const Nums v = e.run({since});
            const size_t n = e.shapes.size();
            for (size_t i = 0; i < n; i++) target[e.shapes[i]] = v[e.out[i]];
            for (int i = 0; i < 3; i++) if (e.out[n + i] >= 0) turned[i] = v[e.out[n + i]];
            if (e.out[n + 3] >= 0) ahead = Two{v[e.out[n + 3]], v[e.out[n + 4]]};
        }
        if (line) hear(dt);
        const bool talks = line.has_value() && hearing, busy = talks || held || custom || expression != "neutral";
        double quick = moving ? 20 : 9;
        int stress = 0;
        if (talks || held) {
            Nums said = talks ? Nums(S) : *held;
            if (talks) stress = mouthAt(lineAt + 0.02, said);
            for (int i = 0; i < S; i++) target[i] = target[i] * 0.6 + said[i];
            quick = 55;
        }
        if (talks) {
            const double s = lineAt, beat = stress == 2;
            for (int k = 0; k < 2; k++) { target[outer[k]] += 0.05 + 0.25 * beat; target[inner[k]] += 0.05 + 0.18 * beat; }
            turned[0] += 0.05 * std::sin(s * 1.1) + 0.02 * std::sin(s * 2.7); turned[1] += 0.035 * std::sin(s * 2.1) + (stress > 0 ? 0.012 : 0); turned[2] += 0.03 * std::sin(s * 0.8);
        }
        if (idle > 0) {
            const double strength = std::min(2.0, idle) * (talks ? 0.7 : moving ? 0.4 : expression == "neutral" || custom ? 1 : 0.75);
            Nums extra(S);
            const bool now = living(dt, strength, busy, extra, moved);
            const double tone = talks ? 1 : 1 + 0.07 * strength * drift(1);
            for (int i = 0; i < S; i++) target[i] = target[i] * tone + extra[i];
            for (int i = 0; i < 3; i++) turned[i] += moved[i];
            if (now && blinks) { blink(); nextBlink = std::max(nextBlink, 1.2); }
        }
        if (blinks && (nextBlink -= dt) <= 0) { blink(); if (random() < 0.15) nextBlink = 0.35; else nextBlink = 2 + random() * 3.5; }
        double shutL = 0, shutR = 0, squeeze = 0;
        bool left = false;
        std::vector<Lid> open;
        for (Lid l : lids) {
            l.at += dt;
            const double end = 0.075 + l.hold, v = l.at < 0.075 ? l.at / 0.075 : l.at < end ? 1 : 1 - (l.at - end) / 0.15, k = v * v * (3 - 2 * v);
            if (v <= 0 && l.at > end) continue;
            open.push_back(l);
            if (l.side == Side::left) left = true; else shutR = std::max(shutR, k);
            if (l.side != Side::right) shutL = std::max(shutL, k);
            if (l.side != Side::both) squeeze = std::max(squeeze, k);
        }
        lids = open;
        if (glances && (nextGlance -= dt) <= 0) {
            const bool away = random() < (talks ? 0.45 : 0.25);
            const double side = random() < 0.5 ? -1 : 1, x = random(), y = random();
            glance = away ? Two{side * (0.25 + x * 0.3), (y - 0.4) * 0.4} : Two{(x - 0.5) * 0.1, (y - 0.5) * 0.08};
            nextGlance = away ? 0.4 + random() * 0.8 : 0.7 + random() * 2.4;
        }
        if (talks) ahead.reset();
        const Two wander = glances ? glance : Two{};
        const bool rolling = expression == "eyeroll" && ahead && std::hypot((*ahead)[0], (*ahead)[1]) > 0.02, aims = spot && !rolling;
        Two gaze{}, body{};
        double meet = 0;
        if (aims) { eyesTo(*spot, gaze, meet, body); for (int i = 0; i < 2; i++) gaze[i] += wander[i] * 0.06; } else for (int i = 0; i < 2; i++) gaze[i] = lookAt ? (*lookAt)[i] : ahead ? (*ahead)[i] + wander[i] * 0.15 : wander[i];
        for (int i = 0; i < 2; i++) swayed[i] += (moved[i] - swayed[i]) * (1 - std::exp(-dt * 5));
        if (!aims && !lookAt) { gaze[0] -= swayed[0] / lookX; gaze[1] += swayed[1] / lookY; }
        if (aims) { turned[0] += clamp(body[0] * 0.3, -0.4, 0.4); turned[1] -= clamp(body[1] * 0.3, -0.3, 0.3); }
        eyes[2] += (meet - eyes[2]) * (1 - std::exp(-dt * 12));
        const double jump = 1 - std::exp(-dt * (expression == "eyeroll" || expression == "bored" ? 16 : 32));
        for (int i = 0; i < 2; i++) eyes[i] += (gaze[i] - eyes[i]) * jump;
        if (squeeze > 0) target[smile[left ? 0 : 1]] += 0.4 * squeeze;
        target[lidsUp] = std::max(0.0, eyes[1]) * 0.9; target[lidsDown] = std::max(0.0, -eyes[1]) * (aims ? 0.42 : 0.9);
        const double ease = 1 - std::exp(-dt * quick), soft = 1 - std::exp(-dt * 9);
        Nums& w = weights;
        for (int i = 0; i < S; i++) {
            const bool lid = i == blinkL || i == blinkR;
            base[i] += (target[i] - base[i]) * (i == lidsUp || i == lidsDown ? jump : face->mouth[i] == 1 || (lid && moving) ? ease : soft);
            w[i] = lid ? std::max(base[i], i == blinkL ? shutL : shutR) : base[i];
        }
        w[mouthClose] = w[jawOpen] * clamp(std::max(w[lipsShut], w[lowerLipUp]), 0, 1);   // lips that have to meet do so whatever the jaw is doing
        w[openWide[0]] *= 1 - shutL; w[openWide[1]] *= 1 - shutR; w[lidsUp] *= 1 - std::max(shutL, shutR); w[lidsDown] *= 1 - std::max({w[blinkL], w[blinkR], 0.0});
        for (int i = 0; i < 3; i++) head[i] += (turned[i] - head[i]) * (1 - std::exp(-dt * (moving && since > 0.5 ? 14 : 5)));
    }

    void eyesTo(const Two& p, Two& look, double& meet, Two& body) const {
        const double fit = std::min(1.0, aspect / 0.98), s = (5.2 - 1.5) / (5.2 * zoom * 0.76 * fit), goal[3] = {p[0] * aspect * s, p[1] * s, 1.5};
        auto way = [&](const std::array<double, 9>& R) {
            double d[3], v[3];
            for (int i = 0; i < 3; i++) d[i] = goal[i] - (R[i] * middle[0] + R[3 + i] * middle[1] + R[6 + i] * middle[2]);
            for (int i = 0; i < 3; i++) v[i] = R[i * 3] * d[0] + R[i * 3 + 1] * d[1] + R[i * 3 + 2] * d[2];
            const double z = std::max(0.05, v[2]);
            return Two{std::atan2(v[0], z), std::atan2(v[1], std::hypot(v[0], z))};
        };
        auto soft = [](double v, double m) { const double k = std::abs(v / m); return std::copysign(k < 0.7 ? k : 0.7 + 0.4 * std::tanh((k - 0.7) / 0.4), v); };
        const Two now = way(rotation(yaw + head[0], pitch + head[1], head[2]));
        body = way(rotation(yaw, pitch, 0)); look = {soft(now[0], lookX), soft(now[1], lookY)};
        meet = 0.3 * std::atan2(apart, std::hypot(goal[0] - middle[0], goal[1] - middle[1], goal[2] - middle[2])) / lookX;
    }

    // Column by column: tilt, then turn, then nod.
    static std::array<double, 9> rotation(double yaw, double pitch, double roll) {
        const double cy = std::cos(yaw), sy = std::sin(yaw), cp = std::cos(pitch), sp = std::sin(pitch), cr = std::cos(roll), sr = std::sin(roll);
        return {cy * cr, sp * sy * cr + cp * sr, -cp * sy * cr + sp * sr, -cy * sr, -sp * sy * sr + cp * cr, cp * sy * sr + sp * cr, sy, -sp * cy, cp * cy};
    }

    // -- The mesh moves, the dots follow

    Nums lit() const {   // light on each control point
        const Nums& c = cur;
        const Ints& T = face->triangles;
        Nums n(c.size()), out(c.size() / 3);
        for (size_t t = 0; t < T.size(); t += 3) {
            const int a = T[t] * 3, b = T[t + 1] * 3, d = T[t + 2] * 3;
            const double ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2];
            double x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
            if (z < 0) { x = -x; y = -y; z = -z; }
            for (int i : {a, b, d}) { n[i] += x; n[i + 1] += y; n[i + 2] += z; }
        }
        for (size_t i = 0; i < out.size(); i++) { const double x = n[i * 3], y = n[i * 3 + 1], z = n[i * 3 + 2], l = std::sqrt(x * x + y * y + z * z); out[i] = (x * -0.42 + y * 0.5 + z * 0.76) / (l == 0 ? 1 : l); }
        return out;
    }

    void deform(double k) {
        const Nums &rest = face->points, &B = face->bind, &P = face->positions, &w = weights;
        const Ints& T = face->triangles;
        Nums& c = cur;
        c = rest;
        for (int s = 0; s < S; s++) if (std::abs(w[s]) >= 0.002) {
            const Nums& m = face->pull[s];
            const double v = w[s] / 1000;
            for (size_t i = 0; i < m.size(); i += 4) { const int p = int(m[i]) * 3; c[p] += m[i + 1] * v; c[p + 1] += m[i + 2] * v; c[p + 2] += m[i + 3] * v; }
        }
        const Nums now = lit();
        for (int i = 0; i < N; i++) {
            const int t = int(B[i * 3]) * 3, a = T[t], b = T[t + 1], d = T[t + 2];
            const double v = B[i * 3 + 1] / 100, q = B[i * 3 + 2] / 100, u = 1 - v - q;
            for (int j = 0; j < 3; j++) pos[i * 3 + j] = P[i * 3 + j] + u * (c[a * 3 + j] - rest[a * 3 + j]) + v * (c[b * 3 + j] - rest[b * 3 + j]) + q * (c[d * 3 + j] - rest[d * 3 + j]);
            light[i] = clamp(1 + 1.1 * (u * (now[a] - light0[a]) + v * (now[b] - light0[b]) + q * (now[d] - light0[d])), 0.5, 1.35);
        }
        turnEye(0, eyes[0] + eyes[2]); turnEye(1, eyes[0] - eyes[2]);
        for (int s = 0; s < 2; s++) { const Ints& g = face->groups.at(s == 0 ? "lidR" : "lidL"); std::fill_n(visible.begin() + g[0], g[1], clamp((w[s == 0 ? blinkR : blinkL] + 0.7 * w[lidsDown] - 0.15) / 0.5, 0, 1)); }
        // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
        const auto R = turnedBy = rotation(yaw + head[0], pitch + head[1], head[2]);
        const double turned = clamp((std::hypot(eyes[0], eyes[1]) - 0.1) / 0.15, 0, 1);
        auto seen = [&R](const Nums& a, int i) { const double s = 5.2 / (5.2 - (R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2])); return Two{(R[0] * a[i] + R[3] * a[i + 1] + R[6] * a[i + 2]) * s, (R[1] * a[i] + R[4] * a[i + 1] + R[7] * a[i + 2]) * s}; };
        // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
        const Ints &tongue = face->tongue, &skin = face->groups.at("skin"), &lips = face->contours.at("mouth");
        const double out = !tongue.empty() && tongueShow >= 0 && w[tongueShow] > 0.01 ? w[tongueShow] : 0;
        int low = lips[0];
        for (int p : lips) if (c[p * 3 + 1] < c[low * 3 + 1]) low = p;
        const double front = c[low * 3 + 2];
        for (const char* name : {"eyeR", "eyeL", "mouth"}) {
            std::vector<Two> ring;
            for (int i : face->contours.at(name)) ring.push_back(seen(c, i * 3));
            const Ints& g = face->groups.at(name);
            for (int i = g[0]; i < g[0] + g[1]; i++) {
                const Two p = seen(pos, i * 3);
                bool inside = false;
                for (size_t a = 0, b = ring.size() - 1; a < ring.size(); b = a++) if ((ring[a][1] > p[1]) != (ring[b][1] > p[1]) && p[0] < (ring[b][0] - ring[a][0]) * (p[1] - ring[a][1]) / (ring[b][1] - ring[a][1]) + ring[a][0]) inside = !inside;
                double show = inside ? part[i] == 1 ? 1 - turned : part[i] == 2 ? turned : 1 : 0;
                if (!tongue.empty() && B[i * 3] >= tongue[0]) show = inside || pos[i * 3 + 2] > front ? std::min(1.0, out) : 0;
                visible[i] += (show - visible[i]) * k;
            }
        }
        if (out > 0) {   // hide the skin behind the tongue, and a little beyond its edge, which gives it an outline
            auto depth = [&R](const Nums& a, int i) { return R[2] * a[i] + R[5] * a[i + 1] + R[8] * a[i + 2]; };
            std::vector<std::array<double, 13>> parts;   // for each corner x, y, depth, and how far it is in front of the face; then the size
            for (int t = tongue[0]; t < tongue[0] + tongue[1]; t++) {
                std::array<double, 13> q;
                for (int j = 0; j < 3; j++) { const int p = T[t * 3 + j] * 3; const Two at = seen(c, p); q[j * 4] = at[0]; q[j * 4 + 1] = at[1]; q[j * 4 + 2] = depth(c, p); q[j * 4 + 3] = c[p + 2]; }
                q[12] = (q[4] - q[0]) * (q[9] - q[1]) - (q[8] - q[0]) * (q[5] - q[1]);
                if (std::abs(q[12]) > 1e-9) parts.push_back(q);
            }
            for (int i = skin[0]; i < skin[0] + skin[1]; i++) {
                const Two at = seen(pos, i * 3);
                const double z = depth(pos, i * 3);
                double shown = 1;
                for (const auto& q : parts) {
                    const double x = at[0] - q[0], y = at[1] - q[1], v = (x * (q[9] - q[1]) - (q[8] - q[0]) * y) / q[12], u = ((q[4] - q[0]) * y - x * (q[5] - q[1])) / q[12];
                    if (v >= -0.25 && u >= -0.25 && v + u <= 1.25 && z < q[2] + v * (q[6] - q[2]) + u * (q[10] - q[2]) && q[3] + v * (q[7] - q[3]) + u * (q[11] - q[3]) > front) { shown = 0; break; }
                }
                visible[i] += (shown - visible[i]) * k;
            }
        } else if (covered) std::fill_n(visible.begin() + skin[0], skin[1], 1.0);
        covered = out > 0;
    }

    void turnEye(int side, double x0) {   // every eyeball dot sits on a ball that turns behind the lids
        const Ints& g = face->groups.at(side == 0 ? "eyeR" : "eyeL");
        const Nums &ball = face->balls[side], &P = face->positions;
        const double bx = ball[0] / 1000, by = ball[1] / 1000, r = ball[2] / 1000, a = x0 * lookX, b = eyes[1] * lookY, ca = std::cos(a), sa = std::sin(a), cb = std::cos(b), sb = std::sin(b);
        for (int i = g[0] * 3; i < (g[0] + g[1]) * 3; i += 3) {
            const double x = (P[i] - bx) / r, y = (P[i + 1] - by) / r, z = std::sqrt(std::max(0.0, 1 - x * x - y * y)), y1 = y * cb + z * sb, z1 = z * cb - y * sb;
            pos[i] = P[i] + r * (x * ca + z1 * sa - x); pos[i + 1] = P[i + 1] + r * (y1 - y); pos[i + 2] = P[i + 2] + r * (z1 * ca - x * sa - z);
        }
    }

    // For some animations: the face pulled out to a flat square.
    void flatten() {
        const Nums& P = face->positions;
        double lo[48] = {}, hi[48] = {}, low = 1e9, high = -1e9;
        for (int i = 0; i < N; i++) { low = std::min(low, P[i * 3 + 1]); high = std::max(high, P[i * 3 + 1]); }
        for (int i = 0; i < N; i++) { const int r = std::min(47, int((P[i * 3 + 1] - low) / (high - low) * 48)); lo[r] = std::min(lo[r], P[i * 3]); hi[r] = std::max(hi[r], P[i * 3]); }
        for (int i = 0; i < N; i++) {
            const double y = (P[i * 3 + 1] - low) / (high - low), f = clamp(y * 48 - 0.5, 0, 48 - 1.001);
            const int r = int(f);
            const double a = lo[r] + (lo[r + 1] - lo[r]) * (f - r), b = hi[r] + (hi[r + 1] - hi[r]) * (f - r);
            flatU[i] = clamp((P[i * 3] - a) / std::max(0.05, b - a) * 2 - 1, -1, 1); flatV[i] = y * 2 - 1;
        }
    }
};

}  // namespace mascaron
