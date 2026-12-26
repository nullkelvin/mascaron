"""Mascaron for Python: loads a .masc file and draws the face. Needs numpy.

    from mascaron_player import load, Player
    player = Player(load("ana.masc"))
    player.express("smile"); player.mime("Hello!", "en")
    player.step(1 / 60); rgba = player.paint(600, 600)

Copyright 2026 The Mascaron authors, Apache License 2.0, http://www.apache.org/licenses/LICENSE-2.0
"""

import json
import math
import random
import re
import struct
import unicodedata
import zlib

import numpy as np

CAMERA, LOOK = 5.2, (0.46, 0.4)


def clamp(v, a, b):
    return max(a, min(b, v))


def ramp(t, a, b):
    k = np.clip((t - a) / (b - a), 0, 1) if isinstance(t, np.ndarray) else clamp((t - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


# ---- The file


def load(path):
    """Loads a .masc file."""
    with open(path, "rb") as f:
        return read(f.read())


def unpack(data, sign, kind):
    """The content of a .masc or .lang file."""
    if len(data) < 12 or data[:4] != sign:
        raise ValueError(f"This is not a {kind} file")
    if data[4] != 1:
        raise ValueError(f"This {kind} file has version {data[4]}. This player reads version 1")
    size = struct.unpack_from("<I", data, 8)[0]
    if size > 64_000_000:
        raise ValueError(f"This {kind} file is too large")
    content = zlib.decompressobj(-15).decompress(data[12:], size + 1)
    if len(content) != size:
        raise ValueError(f"This {kind} file is damaged")
    return content


def read(data):
    """Reads the bytes of a .masc file."""
    return Face(unpack(data, b"MASC", ".masc"))


class Face:
    """What a .masc file holds: the dots, the mesh they sit on, and how it moves."""

    def __init__(self, content):
        part, i = {}, 0
        while i < len(content):
            n = struct.unpack_from("<I", content, i + 4)[0]
            part[content[i : i + 4].decode()] = content[i + 8 : i + 8 + n]
            i += 8 + n

        def numbers(name, scale=1):
            p, at = part[name], 5
            n, stride = struct.unpack_from("<IB", p)
            out = np.empty((n, stride))
            for c in range(stride):
                raw = np.frombuffer(p, np.uint8, 2 * n, at + 1).astype(np.int64)
                v = raw[:n] | raw[n:] << 8
                out[:, c] = (np.cumsum(v) if p[at] else v).astype(np.uint16).astype(np.int16)
                at += 1 + 2 * n
            return out / scale

        self.meta = meta = json.loads(part["META"])
        self.name, self.count, self.groups, self.contours, self.eyes, self.shapes = (meta[k] for k in ("name", "count", "groups", "contours", "eyes", "shapes"))
        self.positions, self.colors, self.normals, self.sizes = numbers("DOTP", 1000), numbers("DOTC", 255), numbers("DOTN", 100), numbers("DOTS", 100)[:, 0]
        bind = numbers("BIND")
        self.points, self.triangles = numbers("MESH", 1000), numbers("TRIS").astype(int)
        self.corners, v, w = self.triangles[bind[:, 0].astype(int)], bind[:, 1] / 100, bind[:, 2] / 100
        self.tongue = meta.get("tongue")  # its first triangle and how many it has, None in faces from before 0.2
        self.of_tongue = bind[:, 0] >= (self.tongue[0] if self.tongue else math.inf)
        self.share = np.c_[1 - v - w, v, w]
        counts, moves = numbers("SHPN")[:, 0].astype(int), numbers("SHPS")
        self.pull = np.zeros((len(counts), len(self.points), 3))  # how far each shape moves each control point
        for s, m in enumerate(np.split(moves, np.cumsum(counts)[:-1])):
            np.add.at(self.pull[s], m[:, 0].astype(int), m[:, 1:] / 1000)
        self.behaviour = json.loads(part["MOVE"])


# ---- Small programs for movement, see spec/masc-format.md

ONE = [lambda a, b: a + b, lambda a, b: a - b, lambda a, b: a * b, lambda a, b: a / b, min, max, lambda a, b: abs(a), lambda a, b: math.floor(a), lambda a, b: math.sqrt(a), lambda a, b: math.sin(a), lambda a, b: math.cos(a), lambda a, b: math.exp(a), lambda a, b: math.pow(max(a, 0), b), lambda a, b: float(a < b)]  # fmt: skip
ALL = [np.add, np.subtract, np.multiply, np.divide, np.minimum, np.maximum, lambda a, b: np.abs(a), lambda a, b: np.floor(a), lambda a, b: np.sqrt(a), lambda a, b: np.sin(a), lambda a, b: np.cos(a), lambda a, b: np.exp(a), lambda a, b: np.power(np.maximum(a, 0), b), lambda a, b: np.less(a, b).astype(float)]  # fmt: skip


def once(p, inputs):
    v, o = [*inputs, *p["constants"]], p["once"]
    for i in range(0, len(o), 3):
        v.append(ONE[o[i]](v[o[i + 1]], v[o[i + 2]]))
    return v


def each(p, v, slots):
    o = p["each"]
    for i in range(0, len(o), 4):
        slots[o[i + 1]] = v[o[i + 2]] if o[i] == 14 else ALL[o[i]](slots[o[i + 2]], slots[o[i + 3]])


# ---- Text and sounds


VOWELS = "aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ"


class Language:
    """How a language is read aloud: the content of a .lang file, see spec/lang-format.md."""

    def __init__(self, data):
        self.code, self.name, self.swap, self.solid = data["code"], data["name"], data["swap"], data["solid"]
        self.rules = {k: [(*r.split("=")[0].split("_"), r.split("=")[1]) for r in v.split("|")] for k, v in data["rules"].items()}
        self.kinds = {c: k for k, v in data["kinds"].items() for c in v}
        self.words = dict(x.split(":") for x in data["words"].split(" ") if x)
        self.longest = max(map(len, self.words), default=0)
        self.common, self.accent, self.numbers = set(data["common"].split(" ")), data["accent"], data["numbers"]
        self.gap = "" if self.solid or data["glued"] else " "

    def tidy(self, text):
        """Capitals, marks and signs become the letters that the rules know."""
        out, i = "", 0
        while i < len(text):
            n = next((n for n in (3, 2, 1) if text[i : i + n] in self.swap), 0)
            out += self.swap[text[i : i + n]] if n else text[i]
            i += n or 1
        return out

    def number(self, digits):
        r = self.numbers
        small, n = r["small"], int(digits)
        if len(digits) > 12 or digits[0] == "0" and len(digits) > 1:
            return " ".join(small[int(d)] for d in digits)
        if r["years"] and 1100 <= n < 2100 and n % 1000 >= 100:
            oh, hundred = r["years"]
            return small[n // 100] + " " + (hundred if n % 100 == 0 else oh + " " + small[n % 100] if n % 100 < 10 else small[n % 100])

        def say(n):
            if n < 100:
                return small[n]
            if n < 1000:
                alone, before = (r["hundreds"][n // 100 - 1].split("/") * 2)[:2]
                return before + r["joiner"] + small[n % 100] if n % 100 else alone
            value, one, two, several, *many = next(u for u in r["units"] if n >= u[0])
            c, rest = divmod(n, value)
            head = one if c == 1 else two if c == 2 else (many[0] if many and (c % 100 > 19 or c % 100 == 0) else several).replace("*", say(c))
            return head + (self.gap + say(rest) if rest else "")

        return say(n)

    def plain(self, text):
        """Text with its numbers and signs written out."""
        r = self.numbers
        text = re.sub(r"([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))", r"\1", self.tidy(text))
        text = re.sub(r"([0-9.,]*[0-9]) ?%", lambda m: " " + r["percent"].replace("*", m[1]) + " ", text)
        text = text.replace("%", " " + r["percent"].replace("*", "") + " ").replace("&", " " + r["and"] + " ")
        text = re.sub(r"([0-9])[.,]([0-9]+)", lambda m: f"{m[1]} {r['point']} {' '.join(m[2])}", text)
        return re.sub("[0-9]+", lambda m: f" {self.number(m[0])} ", text)

    def _fits(self, pattern, s, at):
        """Whether a rule's surroundings match. A digit in them stands for a kind of letter."""
        return all(p == c or p == self.kinds.get(c) for p, c in zip(pattern, s[at : at + len(pattern)]))

    def _sound(self, s, i):
        """What the letter at a place of a word sounds like: the first rule that fits."""
        return next((sound for left, right, sound in self.rules.get(s[i], ()) if self._fits(right, s, i + 1) and self._fits(left, s, i - len(left))), "")

    def _read(self, w):
        """The sounds of letters by the rules alone."""
        s = "###" + w + "###"
        return "".join(self._sound(s, i) for i in range(3, len(w) + 3))

    def word(self, w):
        """The sounds of a word, or of a whole phrase in a language without spaces."""
        out = self.words.get(w)
        if out is None and not self.solid:
            out = self._read(w)
        elif out is None:  # known words first, the longest that starts at each place. The rules read what is left in between
            out, i, start = "", 0, 0
            while i < len(w):
                n = next((n for n in range(min(self.longest, len(w) - i), 1, -1) if w[i : i + n] in self.words), 0)
                if n:
                    out, start = out + self._read(w[start:i]) + self.words[w[i : i + n]], i + n
                i += n or 1
            out += self._read(w[start:])
        starts = [i for i, c in enumerate(out) if c in VOWELS and (i == 0 or out[i - 1] not in VOWELS)]
        if not starts or "ˈ" in out:
            return out
        at = starts[0 if self.accent > 0 else max(0, len(starts) + self.accent)]
        return out[:at] + "ˈ" + out[at:]


class Reader:
    """Text to sounds, and sounds to mouth shapes."""

    def __init__(self, behaviour):
        self.b, self.languages = behaviour, {k: Language(v) for k, v in behaviour["reading"].items()}

    def learn(self, data):
        """Adds a language from the bytes of a .lang file."""
        new = Language(json.loads(unpack(data, b"MASL", ".lang")))
        self.languages[new.code] = new
        return new.code

    def language(self, text):
        """The loaded language that fits a text best."""
        best, most = "en", -1
        for code, l in self.languages.items():
            t, score, i = l.tidy(text), 0, 0
            while i < len(t):
                j = i
                while j < len(t) and t[j] in l.rules:
                    score += 1 if t[j] < "\x80" else 4
                    j += 1
                if t[i:j] in l.common:
                    score += 4 * (j - i)
                i = j + 1
            if score > most:
                best, most = code, score
        return best

    def ipa(self, text, lang="auto"):
        """Text to sounds, written in the phonetic alphabet."""
        lang = self.language(text) if lang in (None, "auto") else lang
        if lang not in self.languages:
            raise ValueError(f'The language "{lang}" isn\'t loaded. Load {lang}.lang with learn(), or pass phonetic text with the language "ipa"')
        own, en, out, strange, i = self.languages[lang], self.languages["en"], [], False, 0
        text = own.plain(text)
        while i < len(text):
            j, c = i, text[i]
            while j < len(text) and text[j] in own.rules:
                j += 1
            if j > i:
                out.append(own.word(text[i:j]))
            elif c in ".!?…,;:–—":
                out.append("." if c in ".!?…" else ",")
            elif en.tidy(c) in en.rules:  # a word in Latin letters, in a language that has others
                while j < len(text) and text[j] not in own.rules and en.tidy(text[j]) in en.rules:
                    j += 1
                out.append(en.word(en.tidy(text[i:j])))
            elif "\u0370" <= c < "\u2000" or "\u3040" <= c < "\ud800":
                strange = True
            i = max(j, i + 1)
        if strange and not any(s not in ".," for s in out):
            raise ValueError(f'{own.name} can\'t be read in this alphabet. Choose another language, or pass phonetic text with the language "ipa"')
        return re.sub(" ([.,])", r"\1", " ".join(s for s in out if s))

    def cues(self, ipa, rate=1, before=(False, True)):
        """Sounds to mouth shapes in time: a list of (shape, strength, stress, from, to), its length, and what the next piece has to know."""
        s = re.sub("[\u0361\u035c]", "", unicodedata.normalize("NFD", ipa.translate(KOKORO)).replace("c\u0327", "ç"))
        table, out, t, i = self.b["ipa"], [], 0, 0
        stress, fresh = before

        def add(shape, strength, secs, st=0):
            nonlocal t
            out.append((shape, strength, st, t, t + secs / rate))
            t += secs / rate

        while i < len(s):
            key = next((s[i : i + k] for k in (3, 2) if s[i : i + k] in table), s[i])
            i += len(key)
            if key in table:
                shape, strength, secs = table[key]
                strong = stress and 1 <= shape <= 11 and key not in "jwɥ"
                add(shape, strength * (1.12 if strong else 1), secs * (1.45 if s[i : i + 1] == "ː" else 1) * (1.2 if strong else 1), (2 if fresh else 1) if strong else 0)
                if strong:
                    stress = fresh = False
            elif key in "ˈ'":
                stress = True
            elif key in ".!?…‖" and not (key == "." and s[i : i + 1] in table):  # a dot between letters only parts syllables
                add(0, 1, 0.5)
                fresh = True
            elif key in ",;:|–—":
                add(0, 0.8, 0.26)
                fresh = True
        return out, t + 0.18, (stress, fresh)

    def piece(self, v, before):
        """One sound with a time: the number or the name of a mouth shape, or phonetic text of any length. The list is empty for marks alone, such as a stress."""
        known = self.b["names"].get(v.lower()) if isinstance(v, str) else v
        if known is not None:
            if not 0 <= known < len(self.b["visemes"]):
                raise ValueError(f'Unknown viseme "{v}": use 0 to 21, a name such as "PP" or phonetic text')
            return [(known, 1, 0, 0, 1)], before
        out, _, after = self.cues(v, 1, before)
        if any(c[0] for c in out):
            _trim(out)
        elif out or not v.strip():  # a pause or a space
            out = [(0, 1, 0, 0, 1)]
        return out, after

    def timed(self, sounds, length):
        """Sounds with their times, [(sound, at), ...], to mouth shapes in time."""
        before, items, out = (False, True), [], []
        for v, at in sorted(sounds, key=lambda x: x[1]):
            p, before = self.piece(v, before)
            if p:
                items.append((p, at))
        for i, (p, at) in enumerate(items):
            own, many = p[-1][4], len(p) > 1
            end = items[i + 1][1] if i + 1 < len(items) else max(length, at + (own if many else 0.14))
            if many or p[0][0]:  # a shape never lingers: after a long gap the mouth relaxes
                end = min(end, at + (1.5 * own if many else 0.45))
            out += [(id, strength, st, at + a / own * (end - at), at + b / own * (end - at)) for id, strength, st, a, b in p]
        return out, max(length, (out[-1][4] if out else 0) + 0.18)


KOKORO = str.maketrans({"A": "eɪ", "I": "aɪ", "O": "oʊ", "W": "aʊ", "Y": "ɔɪ", "Q": "əʊ", "ᵊ": "ə", "ᵻ": "ɪ"})  # Kokoro has letters of its own for some sounds


def _trim(cues):  # without the pause at the end
    while cues and not cues[-1][0]:
        cues.pop()


def _fit(line, length):
    """Makes a line last as long as its voice."""
    if not length > 0:
        return line
    cues = line[0]
    _trim(cues)
    k = length / cues[-1][4] if cues else 1
    return [(id, strength, st, a * k, b * k) for id, strength, st, a, b in cues], length + 0.18


# ---- The player


class Player:
    """Moves a face over time. Call step() for every frame, then paint()."""

    def __init__(self, face, seed=None, mode="mono", background=None, sway=True, idle=1.0, blinks=True, glances=True, zoom=1.0, dot_size=1.0, mid=None):
        self.face, self.b, b = face, face.behaviour, face.behaviour
        self.mode, self.background, self.sway, self.idle, self.blinks, self.glances, self.zoom, self.dot_size, self.mid = mode, background, sway, idle, blinks, glances, zoom, dot_size, mid
        self.mono, self.near, self.far, self.aspect = (0.80, 0.93, 0.92), (1, 0.80, 0.62), (0.16, 0.36, 0.44), 1.0
        n, self.S, self.use = face.count, len(b["shapes"]), b["use"]
        self.reader, self.expressions, self.animations = Reader(b), list(b["expressions"]), list(b["moves"])
        self.seed = seed or random.randint(1, 2147483645)
        self.pos, self.visible, self.light = face.positions.copy(), np.ones(n), np.ones(n)
        self.base, self.weights, self.head, self.eyes, self.swayed = np.zeros(self.S), np.zeros(self.S), [0.0] * 3, [0.0] * 3, [0.0] * 2
        self.yaw = self.pitch = self.clock = 0.0
        self.touched, self.back, self.expression, self.custom, self.since, self.tour, self.tour_left = False, None, "neutral", None, 0.0, -1, 0.0
        self.covered = False
        self.held = self.line = None
        self.line_at, self.heard, self.quiet, self.loop, self.hearing, self.sound, self.next_blink, self.lids = 0.0, 0.0, 0.0, False, False, None, 1.8, []
        self.look_at, self.spot, self.glance, self.next_glance, self.act, self.waiting, self.gone = None, None, (0, 0), 1.2, None, None, False
        phase = [self._between(0, 6.28) for _ in range(12)]
        self.life = {"t": 0.0, "phase": phase, "next": self._between(0.8, 1.8), "running": [], "seat": [0.0] * 3, "at": [0.0] * 3, "speed": [0.0] * 3, "shift": self._between(1.5, 3)}
        self.light0, self.R = self._lit(face.points), np.eye(3)
        self.openings = [(slice(face.groups[g][0], sum(face.groups[g])), face.contours[g]) for g in ("eyeR", "eyeL", "mouth")]
        self.part = np.zeros(n, int)  # 1: lid shadow, 2: the clean eyeball under it
        for s in "RL":
            first, m = face.groups["eye" + s]
            self.part[first : first + face.eyes[s]["shadow"]] = 1
            self.part[first + m - face.eyes[s]["under"] : first + m] = 2
        r, l = face.eyes["R"]["ball"], face.eyes["L"]["ball"]
        self.middle, self.apart = np.array([(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35]), (l[0] - r[0]) / 2000
        self.seeds, self.flat = np.outer([0.61803398875, 0.7548776662, 0.5698402910], np.arange(n)) % 1, self._flatten()
        self.own = face.colors @ [0.3, 0.59, 0.11]
        bright = np.sort(self.own[: face.groups["skin"][1] : 7])
        self.lift = clamp(0.66 / max(0.05, bright[int(len(bright) * 0.8)]), 0.85, 2.6)

    def _random(self):
        self.seed = self.seed * 48271 % 2147483647
        return self.seed / 2147483647

    def _between(self, a, b):
        return a + self._random() * (b - a)

    # -- What you can tell it
    def express(self, name):
        """An expression: see player.expressions. It stays until the next one, also while the face talks."""
        if name not in self.expressions:
            raise ValueError(f'Unknown expression "{name}". Try: {", ".join(self.expressions)}')
        if self.tour >= 0 or self.loop:
            self.stop()
        self._begin(name)

    def demo(self, name="auto"):
        """Shows what the face can do: "auto" goes through everything, "talk" repeats a sample speech."""
        if name not in ("auto", "talk"):
            raise ValueError(f'Unknown demo "{name}". Try: auto, talk')
        self.stop()
        if name == "talk":
            self._speech()
        else:
            self.tour = 0
            self._perform()

    def _begin(self, name):
        self.expression, self.custom, self.since = name, None, 0.0

    def _speech(self):
        self._begin("neutral")
        self.line, self.line_at, self.loop = self.reader.cues(self.reader.ipa(self.b["text"], "en"), 1), 0.0, True

    def _perform(self):
        name, self.tour_left = self.b["tour"][self.tour]
        self._hush()
        if name == "talk":
            self._speech()
        else:
            self._begin(name)

    def shape(self, mix):
        """Your own mix of shapes, such as {"smile": 0.6, "browOuterL": 1}."""
        self.express("neutral")
        self.custom = np.zeros(self.S)
        for n, v in mix.items():
            found = [n] if n in self.b["shapes"] else [m for m in (n + "L", n + "R") if m in self.b["shapes"]]
            if not found:
                raise ValueError(f'Unknown shape "{n}"')
            for m in found:
                self.custom[self.b["shapes"].index(m)] += v

    def blink(self):
        self.lids.append([0.0, "both", 0.05])

    def wink(self, side="right"):
        self.lids.append([0.0, side, 0.28])

    def look(self, x=None, y=0):
        """Turns the eyes: right and up, -1 to 1. Without numbers they wander again."""
        self.spot, self.look_at, self.since = None, None if x is None else (clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)), 0.0

    def follow(self, x=None, y=0):
        """Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves."""
        self.look_at, self.spot = None, None if x is None else (x, y)

    def _add(self, to, pairs, k):
        for i in range(0, len(pairs), 2):
            to[pairs[i]] += pairs[i + 1] * k

    def viseme(self, id=None, strength=1):
        """Holds one of the 22 mouth shapes, for live speech. Without a number it lets go."""
        if id is None:
            self.held = None
            return
        v = self.b["visemes"][self._viseme(id)]
        if self.tour >= 0 or self.loop:
            self.express("neutral")
        self._hush()
        self.since, self.held = 0.0, np.zeros(self.S)
        self._add(self.held, v["pose"], strength * (0.5 if v["to"] else 1))
        self._add(self.held, v["to"], strength * 0.5)

    def _viseme(self, v):
        n = self.b["names"].get(v.lower(), self.b["ipa"].get(v, [-1])[0]) if isinstance(v, str) else v
        if not 0 <= n < len(self.b["visemes"]):
            raise ValueError(f'Unknown viseme "{v}": use 0 to 21, a name such as "PP" or a phonetic letter')
        return n

    def speak(self, timed, length=0, clock=None):
        """Moves the lips with a voice: sounds with their times in seconds, as speech synthesizers give them, [(sound, at), ...].

        A sound is a mouth shape, 0 to 21 or a name such as "PP", or phonetic text: one letter, a whole word, or marks and pauses between them.
        With a clock, a function that says how far your sound is in seconds, the lips follow it, wait for it, and pause and end with it."""
        self._talk(self.reader.timed(timed, length))
        self.sound = clock

    def learn(self, file):
        """Adds a language to mime(), from a .lang file or its bytes. Returns its code."""
        if not isinstance(file, (bytes, bytearray)):
            with open(file, "rb") as f:
                file = f.read()
        return self.reader.learn(file)

    @property
    def languages(self):
        """The languages that mime() can read now. English is always there."""
        return list(self.reader.languages)

    def mime(self, text, lang="auto", rate=1, length=0, clock=None):
        """Moves the lips to a text. It makes no sound. The language is "en" or one from learn(), or "ipa" for any language in the phonetic alphabet.

        If your voice doesn't tell the times that speak() needs, the lips can still go along with it: pass its length in seconds, and a clock as for speak()."""
        self._talk(_fit(self.reader.cues(text if lang == "ipa" else self.reader.ipa(text, lang), rate), length))
        self.sound = clock

    def _talk(self, line):
        if self.tour >= 0 or self.loop:
            self.express("neutral")
        self._hush()
        self.held, self.line, self.line_at, self.heard, self.quiet = None, line, 0.0, 0.0, 0.0

    def _hush(self):
        self.line, self.sound, self.loop = None, None, False

    def stop(self):
        """Ends the speech, a held mouth shape or a demo."""
        self._hush()
        self.held, self.tour = None, -1

    @property
    def speaking(self):
        return self.line is not None

    @property
    def mouth_open(self):
        """How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face."""
        return clamp(float(self.weights[self.use["jawOpen"]] - self.weights[self.use["mouthClose"]]), 0, 1)

    def weight(self, name):
        """How strong a shape is now, by the names that shape() takes. Without L or R it is the average of both sides."""
        names = self.b["shapes"]
        both = [name] if name in names else [name + "L", name + "R"]
        if not all(n in names for n in both):
            raise ValueError(f'Unknown shape "{name}"')
        return float(sum(self.weights[names.index(n)] for n in both)) / len(both)

    def turn(self, yaw, pitch=0, smoothly=True):
        """Turns the head: left and right, up and down, in radians."""
        to = (clamp(yaw, -1.15, 1.15), clamp(pitch, -0.7, 0.7))
        self.touched, self.back, self.since = True, to if smoothly else None, 0.0
        if not smoothly:
            self.yaw, self.pitch = to

    def enter(self, name="gather", seconds=None):
        """The dots arrive: see player.animations."""
        self._start(name, "enter", seconds)

    def exit(self, name="burst", seconds=None):
        if not self._leaving():
            self._start(name, "exit", seconds)

    def animate(self, name, seconds=None):
        group = self.b["moves"].get(name, {}).get("group", "fun")
        if group != "enter" and self._leaving():
            self._start("dissolve", "enter", 0.5)
        self._start(name, group, seconds)

    def _leaving(self):
        a = self.waiting or self.act
        return a["way"] == "exit" if a else self.gone

    def _start(self, name, way, seconds):
        if name not in self.b["moves"]:
            raise ValueError(f'Unknown animation "{name}". Try: {", ".join(self.animations)}')
        m = self.b["moves"][name]
        new = {"move": m, "way": way, "t": 0.0, "clock": 0.0, "speed": 1.0, "length": m["seconds"] if seconds is None else seconds}
        if self.act:
            self.waiting, a = new, self.act
            a["speed"] = max(a["speed"], (a["length"] - a["t"]) / 0.3)
        else:
            self.act, self.gone = new, way == "exit"

    # -- One moment further
    def step(self, dt):
        """Moves everything on by some seconds."""
        a = self.act
        if a:
            a["t"] += dt * a["speed"]
            a["clock"] += dt
            if a["t"] >= a["length"]:
                self.act, self.waiting = self.waiting, None
                if self.act:
                    self.gone = self.act["way"] == "exit"
        if self.sway and not self.touched:
            self.clock += dt
            self.yaw += (math.sin(self.clock * 0.55) * 0.5 - self.yaw) * min(1, dt * 3)
            self.pitch += (math.sin(self.clock * 0.37) * 0.1 - self.pitch) * min(1, dt * 3)
        elif self.back:
            k = 1 - math.exp(-dt * 5)
            self.yaw += (self.back[0] - self.yaw) * k
            self.pitch += (self.back[1] - self.pitch) * k
            if abs(self.back[0] - self.yaw) + abs(self.back[1] - self.pitch) < 1e-3:
                self.back = None
        self._behave(dt)
        self._deform(1 - math.exp(-dt * 45))

    def _mouth_at(self, t):  # neighbouring shapes blend, firm ones win
        out, total, stress = np.zeros(self.S), 0.0, 0
        for id, strength, st, a, b in self.line[0]:
            if b < t - 0.16:
                continue
            if a > t + 0.16:
                break
            v, d = self.b["visemes"][id], a - t if t < a else t - b if t > b else 0
            w, g = v["hold"] * math.exp(-((d / 0.05) ** 2)), clamp(((t - a) / max(1e-9, b - a) - 0.3) / 0.5, 0, 1) if v["to"] else 0
            self._add(out, v["pose"], (1 - g) * strength * w)
            self._add(out, v["to"], g * strength * w)
            total += w
            if d == 0 and st:
                stress = st
        if total < 0.02:
            out[:] = 0
            out[self.use["lipsShut"]] = 0.4
            return out, 0
        return out / max(total, 0.6), stress

    def _drift(self, i):
        t, p = self.life["t"], self.life["phase"]
        return 0.55 * math.sin(t * 0.43 + p[i]) + 0.3 * math.sin(t * 0.97 + p[i + 4]) + 0.15 * math.sin(t * 2.2 + p[i + 8])

    def _living(self, dt, strength, quiet, target):  # nobody holds still
        L, use, between, blink, nod = self.life, self.use, self._between, False, 0.0
        L["t"] += dt
        L["shift"] -= dt
        if L["shift"] <= 0:
            to = [between(-0.085, 0.085), between(-0.045, 0.05), between(-0.06, 0.06)]
            blink = abs(to[0] - L["seat"][0]) > 0.07 and self._random() < 0.6
            L["seat"], L["shift"] = to, between(2.2, 6.5)
        for i in range(3):
            L["speed"][i] += ((L["seat"][i] - L["at"][i]) * 14 - L["speed"][i] * 6.4) * dt
            L["at"][i] += L["speed"][i] * dt
        breath = math.sin(L["t"] * 1.55 + 0.35 * math.sin(L["t"] * 0.31))
        L["next"] -= dt
        if L["next"] <= 0:
            able = [h for h in self.b["habits"] if not (quiet and h["rest"])]
            r, h = self._random() * sum(x["often"] for x in able), able[0]
            for x in able:
                r -= x["often"]
                if r <= 0:
                    h = x
                    break
            hold, rise, fall, size = between(h["from"], h["to"]), between(0.14, 0.32), between(0.3, 0.7), between(0.65, 1.2)
            pose = h["right"] if h["sided"] and self._random() >= 0.5 else h["left"]
            L["running"].append([0.0, rise, hold, fall, size, pose, between(-0.012, 0.018)])
            L["next"] = between(0.7, 3.4)
            if self._random() < 0.2:
                L["next"] += 2
        for n, v in (("sneer", 0.05 * max(0, breath)), ("browInner", 0.05 + 0.05 * self._drift(3)), ("browOuter", 0.05 + 0.05 * self._drift(2))):
            target[use[n + "L"]] += v * strength
            target[use[n + "R"]] += v * strength
        for h in L["running"]:
            h[0] += dt
            k = ramp(h[0], 0, h[1]) * (1 - ramp(h[0], h[1] + h[2], h[1] + h[2] + h[3])) * h[4]
            self._add(target, h[5], k * strength)
            nod += h[6] * k
        L["running"] = [h for h in L["running"] if h[0] < h[1] + h[2] + h[3]]
        return blink, [(L["at"][0] + 0.02 * self._drift(0)) * strength, (L["at"][1] + 0.012 * self._drift(1) + 0.007 * breath + nod) * strength, (L["at"][2] + 0.014 * self._drift(2)) * strength]

    def _hear(self, dt):
        """How far the line is: by its own time, or as far as its sound."""
        shapes, length = self.line[:2]
        self.hearing = True
        if self.sound is None:
            self.line_at += dt
        else:
            now = self.sound() or 0
            now = float(now) if now > 0 else 0.0
            if now != self.heard:
                if not now:  # back at the start: the sound has ended
                    return self._hush()
                self.heard, self.line_at, self.quiet = now, now, 0.0
            elif now:
                self.quiet += dt
                if self.quiet < 0.25:  # many players only tell their place now and then
                    self.line_at += dt
            self.hearing = now > 0 and self.quiet < 0.25  # waiting, paused or over: the mouth rests
            if now and not self.hearing and now > (shapes[-1][3] if shapes else 0) - 0.3:
                return self._hush()
        if self.line_at >= length:
            if self.loop:
                self.line_at = 0.0
            else:
                self._hush()

    def _behave(self, dt):
        b, use, sin, exp = self.b, self.use, math.sin, math.exp
        self.since += dt
        if self.tour >= 0:
            self.tour_left -= dt
            if self.tour_left <= 0:
                self.tour = (self.tour + 1) % len(b["tour"])
                self._perform()
        e = b["expressions"][self.expression]
        moving, target, turn, own = e["moving"] and self.custom is None, np.zeros(self.S), [0.0] * 3, None
        if self.custom is not None:
            target += self.custom
        else:
            v, o, n = once(e, [self.since]), e["out"], len(e["shapes"])
            for i, s in enumerate(e["shapes"]):
                target[s] = v[o[i]]
            turn = [0.0 if o[n + i] < 0 else v[o[n + i]] for i in range(3)]
            if o[n + 3] >= 0:
                own = (v[o[n + 3]], v[o[n + 4]])
        if self.line:
            self._hear(dt)
        line = self.line is not None and self.hearing
        busy, quick, said, stress = line or self.held is not None or self.custom is not None or self.expression != "neutral", 20 if moving else 9, self.held, 0
        if line:
            said, stress = self._mouth_at(self.line_at + 0.02)
        if said is not None:
            target, quick = target * 0.6 + said, 55
        if line:
            s, beat = self.line_at, stress == 2
            for n in "LR":
                target[use["browOuter" + n]] += 0.05 + 0.25 * beat
                target[use["browInner" + n]] += 0.05 + 0.18 * beat
            turn = [turn[0] + 0.05 * sin(s * 1.1) + 0.02 * sin(s * 2.7), turn[1] + 0.035 * sin(s * 2.1) + (0.012 if stress else 0), turn[2] + 0.03 * sin(s * 0.8)]
        drift = [0.0] * 3
        if self.idle:
            strength = min(2, self.idle) * (0.7 if line else 0.4 if moving else 1 if self.expression == "neutral" or self.custom is not None else 0.75)
            extra = np.zeros(self.S)
            blink, drift = self._living(dt, strength, busy, extra)
            target = target * (1 if line else 1 + 0.07 * strength * self._drift(1)) + extra
            turn = [a + d for a, d in zip(turn, drift)]
            if blink and self.blinks:
                self.blink()
                self.next_blink = max(self.next_blink, 1.2)
        self.next_blink -= dt if self.blinks else 0
        if self.blinks and self.next_blink <= 0:
            self.blink()
            self.next_blink = 0.35 if self._random() < 0.15 else 2 + self._random() * 3.5
        shut, squeeze, open_ = [0.0, 0.0], 0.0, []  # left, right
        for l in self.lids:
            l[0] += dt
            c, end = 0.075, 0.075 + l[2]
            v = l[0] / c if l[0] < c else 1 if l[0] < end else 1 - (l[0] - end) / 0.15
            if v <= 0 and l[0] > end:
                continue
            open_.append(l)
            k = v * v * (3 - 2 * v)
            if l[1] != "left":
                shut[1] = max(shut[1], k)
            if l[1] != "right":
                shut[0] = max(shut[0], k)
            if l[1] != "both":
                squeeze = max(squeeze, k)
        self.lids = open_
        self.next_glance -= dt if self.glances else 0
        if self.glances and self.next_glance <= 0:
            far, side, x, y = self._random() < (0.45 if line else 0.25), -1 if self._random() < 0.5 else 1, self._random(), self._random()
            self.glance = (side * (0.25 + x * 0.3), (y - 0.4) * 0.4) if far else ((x - 0.5) * 0.1, (y - 0.5) * 0.08)
            self.next_glance = 0.4 + self._random() * 0.8 if far else 0.7 + self._random() * 2.4
        if line:
            own = None
        wander, look = self.glance if self.glances else (0, 0), self.eyes
        rolling = self.expression == "eyeroll" and own and math.hypot(*own) > 0.02
        goal = self._eyes_to(self.spot) if self.spot and not rolling else None
        gaze = [goal[0][i] + wander[i] * 0.06 if goal else self.look_at[i] if self.look_at else own[i] + wander[i] * 0.15 if own else wander[i] for i in range(2)]
        for i in range(2):
            self.swayed[i] += (drift[i] - self.swayed[i]) * (1 - exp(-dt * 5))
        if not goal and not self.look_at:
            gaze = [gaze[0] - self.swayed[0] / LOOK[0], gaze[1] + self.swayed[1] / LOOK[1]]
        if goal:
            turn[0] += clamp(goal[2][0] * 0.3, -0.4, 0.4)
            turn[1] -= clamp(goal[2][1] * 0.3, -0.3, 0.3)
        look[2] += ((goal[1] if goal else 0) - look[2]) * (1 - exp(-dt * 12))
        jump = 1 - exp(-dt * (16 if self.expression in ("eyeroll", "bored") else 32))
        for i in range(2):
            look[i] += (gaze[i] - look[i]) * jump
        if squeeze:
            target[use["smileL" if any(l[1] == "left" for l in self.lids) else "smileR"]] += 0.4 * squeeze
        target[use["lidsUp"]], target[use["lidsDown"]] = max(0, look[1]) * 0.9, max(0, -look[1]) * (0.42 if goal else 0.9)
        ease, soft = 1 - exp(-dt * quick), 1 - exp(-dt * 9)
        rate = np.where(b["mouth"], ease, soft)
        rate[[use["lidsUp"], use["lidsDown"]]] = jump
        if moving:
            rate[[use["blinkL"], use["blinkR"]]] = ease
        self.base += (target - self.base) * rate
        w = self.weights = self.base.copy()
        w[use["blinkL"]], w[use["blinkR"]] = max(w[use["blinkL"]], shut[0]), max(w[use["blinkR"]], shut[1])
        w[use["mouthClose"]] = w[use["jawOpen"]] * clamp(max(w[use["lipsShut"]], w[use["lowerLipUp"]]), 0, 1)  # lips that have to meet do so
        w[use["eyeWideL"]] *= 1 - shut[0]
        w[use["eyeWideR"]] *= 1 - shut[1]
        w[use["lidsUp"]] *= 1 - max(shut)
        w[use["lidsDown"]] *= 1 - max(w[use["blinkL"]], w[use["blinkR"]], 0)
        k = 1 - exp(-dt * (14 if moving and self.since > 0.5 else 5))
        for i in range(3):
            self.head[i] += (turn[i] - self.head[i]) * k

    def _eyes_to(self, spot):
        fit, z, p = min(1, self.aspect / 0.98), 1.5, self.middle
        s = (CAMERA - z) / (CAMERA * self.zoom * 0.76 * fit)
        goal = np.array([spot[0] * self.aspect * s, spot[1] * s, z])

        def way(R):
            v = R.T @ (goal - R @ p)
            return math.atan2(v[0], max(0.05, v[2])), math.atan2(v[1], math.hypot(v[0], max(0.05, v[2])))

        def soft(v, m):
            k = abs(v / m)
            return math.copysign(k if k < 0.7 else 0.7 + 0.4 * math.tanh((k - 0.7) / 0.4), v)

        now, body = way(rotation(self.yaw + self.head[0], self.pitch + self.head[1], self.head[2])), way(rotation(self.yaw, self.pitch, 0))
        return (soft(now[0], LOOK[0]), soft(now[1], LOOK[1])), 0.3 * math.atan2(self.apart, float(np.linalg.norm(goal - p))) / LOOK[0], body

    # -- The mesh moves, the dots follow
    def _lit(self, c):
        a, b, d = (c[self.face.triangles[:, k]] for k in range(3))
        x = np.cross(b - a, d - a)
        x *= np.where(x[:, 2:] < 0, -1, 1)
        n = np.zeros_like(c)
        for k in range(3):
            np.add.at(n, self.face.triangles[:, k], x)
        length = np.linalg.norm(n, axis=1)
        return n @ [-0.42, 0.5, 0.76] / np.where(length == 0, 1, length)

    def _deform(self, k):
        f, w, use, look = self.face, self.weights, self.use, self.eyes
        moved = np.tensordot(np.where(np.abs(w) >= 0.002, w, 0), f.pull, 1)
        c = f.points + moved
        self.pos = f.positions + (f.share[:, :, None] * moved[f.corners]).sum(1)
        self.light = np.clip(1 + 1.1 * (f.share * (self._lit(c) - self.light0)[f.corners]).sum(1), 0.5, 1.35)
        self._turn_eye("R", look[0] + look[2])
        self._turn_eye("L", look[0] - look[2])
        for g, s in (("lidR", "blinkR"), ("lidL", "blinkL")):
            first, n = f.groups[g]
            self.visible[first : first + n] = clamp((w[use[s]] + 0.7 * w[use["lidsDown"]] - 0.15) / 0.5, 0, 1)
        self.R = R = rotation(self.yaw + self.head[0], self.pitch + self.head[1], self.head[2])
        turned = clamp((math.hypot(look[0], look[1]) - 0.1) / 0.15, 0, 1)

        def seen(p):
            q = p @ R.T
            return q[:, :2] * (CAMERA / (CAMERA - q[:, 2:]))

        # The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
        out = w[use["tongueShow"]] if f.tongue and "tongueShow" in use else 0.0
        out, front = (out if out > 0.01 else 0.0), c[min(f.contours["mouth"], key=lambda p: c[p, 1]), 2]
        for where, ring in self.openings:  # eyeballs, teeth and tongue show only inside their opening
            r, q = seen(c[ring]), seen(self.pos[where])
            s, x, y = np.roll(r, 1, 0), q[:, :1], q[:, 1:]
            with np.errstate(divide="ignore", invalid="ignore"):
                hit = ((r[:, 1] > y) != (s[:, 1] > y)) & (x < (s[:, 0] - r[:, 0]) * (y - r[:, 1]) / (s[:, 1] - r[:, 1]) + r[:, 0])
            inside = hit.sum(1) % 2
            show = inside * np.array([1, 1 - turned, turned])[self.part[where]]
            show = np.where(f.of_tongue[where], (inside | (self.pos[where][:, 2] > front)) * min(1, out), show)
            self.visible[where] += (show - self.visible[where]) * k
        first, n = f.groups["skin"]
        if out:  # hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
            skin, shown = self.pos[first : first + n], np.ones(n)
            at, z = seen(skin), skin @ R[2]
            for a, b, d in f.triangles[f.tongue[0] : sum(f.tongue)]:
                (p, q, r), (pz, qz, rz), (pa, qa, ra) = seen(c[[a, b, d]]), c[[a, b, d]] @ R[2], c[[a, b, d], 2]
                size, x, y = (q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1]), at[:, 0] - p[0], at[:, 1] - p[1]
                if abs(size) > 1e-9:
                    v, u = (x * (r[1] - p[1]) - (r[0] - p[0]) * y) / size, ((q[0] - p[0]) * y - x * (q[1] - p[1])) / size
                    shown[(v >= -0.25) & (u >= -0.25) & (v + u <= 1.25) & (z < pz + v * (qz - pz) + u * (rz - pz)) & (pa + v * (qa - pa) + u * (ra - pa) > front)] = 0
            self.visible[first : first + n] += (shown - self.visible[first : first + n]) * k
        elif self.covered:
            self.visible[first : first + n] = 1
        self.covered = bool(out)

    def _turn_eye(self, side, x0):  # every eyeball dot sits on a ball that turns behind the lids
        first, n = self.face.groups["eye" + side]
        ball, P = np.array(self.face.eyes[side]["ball"]) / 1000, self.face.positions[first : first + n]
        a, b, r = x0 * LOOK[0], self.eyes[1] * LOOK[1], ball[2]
        x, y = (P[:, 0] - ball[0]) / r, (P[:, 1] - ball[1]) / r
        z = np.sqrt(np.maximum(0, 1 - x * x - y * y))
        y1, z1 = y * math.cos(b) + z * math.sin(b), z * math.cos(b) - y * math.sin(b)
        self.pos[first : first + n] = P + r * np.c_[x * math.cos(a) + z1 * math.sin(a) - x, y1 - y, z1 * math.cos(a) - x * math.sin(a) - z]

    def _flatten(self):
        x, y, rows = self.face.positions[:, 0], self.face.positions[:, 1], 48
        at = (y - y.min()) / (y.max() - y.min())
        row, lo, hi = np.minimum(rows - 1, (at * rows).astype(int)), np.zeros(rows), np.zeros(rows)
        np.minimum.at(lo, row, x)
        np.maximum.at(hi, row, x)
        f = np.clip(at * rows - 0.5, 0, rows - 1.001)
        r = f.astype(int)
        a, b = (l[r] + (l[r + 1] - l[r]) * (f - r) for l in (lo, hi))
        return np.clip((x - a) / np.maximum(0.05, b - a) * 2 - 1, -1, 1), at * 2 - 1

    # -- The picture
    def dots(self, width, height):
        """The dots as they are now: x, y, size in pixels, then red, green, blue, opacity from 0 to 1. Those at the back come first."""
        f, R, act, i = self.face, self.R, self.act, np.flatnonzero(self.visible >= 0.05)
        self.aspect = width / height
        if self.gone and not act:
            return np.zeros((0, 7))
        fit = min(1, self.aspect / 0.98)
        tall, p, n = 1 / (0.76 * self.zoom * fit), self.pos[i], f.normals[i]
        fade, glow, grow, loose, dyed, even, tint = 1, 0, 1, 0, 0, 0, (1, 1, 1)
        if act:
            m, k = act["move"], min(1, act["t"] / act["length"]) if act["length"] else 1
            v = once(m, [1 - k if act["way"] == "enter" else k, act["clock"], tall * self.aspect, tall])
            if m["view"]:
                p, n = p @ R.T, n @ R.T
            s = [*p.T, *n.T, self.pos[i, 0], self.pos[i, 1], *self.seeds[:, i], self.flat[0][i], self.flat[1][i]] + [None] * m["slots"]
            with np.errstate(all="ignore"):
                each(m, v, s)
            got = lambda j, plain: plain if m["out"][j] < 0 else s[m["out"][j]]
            p, n = (np.column_stack([np.broadcast_to(got(j + c, s[j + c]), len(i)) for c in range(3)]) for j in (0, 3))
            fade, glow, grow, loose, dyed, even = got(6, 1), got(7, 0), got(8, 1), got(9, 0), got(10, 0), got(11, 0)
            tint = [got(12 + c, 1) for c in range(3)]
        if not (act and act["move"]["view"]):
            p, n = p @ R.T, n @ R.T
        x, y, w = p[:, 0], p[:, 1], CAMERA - p[:, 2]
        ok = w >= 0.1
        w = np.where(ok, w, 1)
        near, color = CAMERA / w, f.colors[i]
        lum = np.minimum(1, self.own[i] * self.lift) * (1 - even) + 0.72 * even
        facing = (-n[:, 0] * x - n[:, 1] * y + n[:, 2] * w) / np.sqrt(x * x + y * y + w * w) * (1 - loose) + loose
        alpha = np.clip(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(self.visible[i], 0, 0.6)
        bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * self.light[i] * (1 + glow)
        deep, out = ramp(self.pos[i, 2], -0.75, 0.8), np.empty((len(i), 8))
        mid = self.mid or [(a + b) / 2 for a, b in zip(self.near, self.far)]  # depth mode can go through a third colour
        for c in range(3):
            if self.mode == "photo":
                q = color[:, c] ** 0.96 * 1.12 + 0.035
            elif self.mode == "depth":
                q = np.where(deep < 0.5, self.far[c] + (mid[c] - self.far[c]) * deep * 2, mid[c] + (self.near[c] - mid[c]) * (deep * 2 - 1)) * (0.5 + 0.75 * lum)
            else:
                q = self.mono[c] * (0.16 + 1.05 * lum)
            out[:, 3 + c] = np.clip((q + (np.asarray(tint[c]) * (0.3 + 0.85 * lum) - q) * dyed) * bright, 0, 1)
        out[:, 0] = (x * near * self.zoom * 0.76 * fit / self.aspect + 1) * width / 2
        out[:, 1] = (1 - y * near * self.zoom * 0.76 * fit) * height / 2
        out[:, 2] = np.maximum(1, 0.92 * fit * self.zoom * height * self.dot_size * near * grow * f.sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * self.visible[i]))
        out[:, 6], out[:, 7] = alpha, p[:, 2]
        out = out[ok & (alpha >= 0.12)]
        return out[np.argsort(out[:, 7], kind="stable"), :7]

    def paint(self, width, height):
        """The picture as an array (height, width, 4): red, green, blue, opacity, with the colours already multiplied by the opacity."""
        flat = np.zeros((height * width, 4), np.float32)
        if self.background is not None:
            flat[:] = [*(255 * c for c in self.background), 255]
        d = self.dots(width, height)
        if len(d):  # one pixel offset at a time for all dots together; within one offset, dots at the front are written last
            half = d[:, 2:3] / 2
            reach = int(np.ceil(half.max())) + 1
            x0, y0, color, seen = np.floor(d[:, 0]).astype(int), np.floor(d[:, 1]).astype(int), np.c_[d[:, 3:6] * 255, np.full(len(d), 255.0)].astype(np.float32), np.full(height * width, -1)
            order, where, cover = [], [], []
            for v in range(-reach, reach + 1):
                for u in range(-reach, reach + 1):
                    r = ((x0 + u + 0.5 - d[:, 0]) ** 2 + (y0 + v + 0.5 - d[:, 1]) ** 2) / half[:, 0] ** 2
                    k = np.flatnonzero((r < 1) & (x0 + u >= 0) & (x0 + u < width) & (y0 + v >= 0) & (y0 + v < height))
                    order.append(k)
                    where.append((y0[k] + v) * width + x0[k] + u)
                    cover.append(d[k, 6] * (1 - ramp(np.sqrt(r[k]), 0.78, 1)))
            order, where, cover = np.concatenate(order), np.concatenate(where), np.concatenate(cover).astype(np.float32)
            s = np.lexsort((order, where))
            order, where, cover = order[s], where[s], cover[s]
            first = np.r_[True, where[1:] != where[:-1]]
            rank = np.arange(len(where)) - np.maximum.accumulate(np.where(first, np.arange(len(where)), 0))
            layers = np.argsort(rank, kind="stable")
            for k in np.split(layers, np.cumsum(np.bincount(rank))[:-1]):  # from back to front, every pixel at most once per round
                a = cover[k, None]
                flat[where[k]] = color[order[k]] * a + flat[where[k]] * (1 - a)
        return flat.reshape(height, width, 4).round().astype(np.uint8)


def rotation(yaw, pitch, roll):
    cy, sy, cp, sp, cr, sr = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch), math.cos(roll), math.sin(roll)
    return np.array([[cy * cr, -cy * sr, sy], [sp * sy * cr + cp * sr, -sp * sy * sr + cp * cr, -sp * cy], [-cp * sy * cr + sp * sr, cp * sy * sr + sp * cr, cp * cy]])
