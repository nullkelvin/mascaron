"""Makes language files and scores them.

    python tools/languages/make.py            all languages
    python tools/languages/make.py de fr      only these

Writes languages/<code>.lang and languages/benchmark.json. The dictionaries are downloaded once into .cache."""

import argparse
import json
import math
import random
import re
import struct
import sys
import time
import unicodedata
import zlib
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(Path(__file__).parent), str(ROOT / "players/python")]
import learn
import sources
from mascaron_player import VOWELS, Language
from spelling import Speller, table
from table import LANGUAGES

SOUNDS = learn.Sounds(json.loads((ROOT / "spec/behaviour.json").read_text(encoding="utf-8"))["ipa"])
UNITS = {"west": [10**3, 10**6, 10**9], "india": [10**3, 10**5, 10**7], "east": [10**3, 10**4, 10**8], "thai": [10**3, 10**4, 10**5, 10**6]}
DIGITS = "٠١٢٣٤٥٦٧٨٩ ۰۱۲۳۴۵۶۷۸۹ ०१२३४५६७८९ ০১২৩৪৫৬৭৮৯ ੦੧੨੩੪੫੬੭੮੯ ૦૧૨૩૪૫૬૭૮૯ ௦௧௨௩௪௫௬௭௮௯ ౦౧౨౩౪౫౬౭౮౯ ೦೧೨೩೪೫೬೭೮೯ ๐๑๒๓๔๕๖๗๘๙ ０１２３４５６７８９".split()
SIGNS = {"।": ".", "॥": ".", "؟": "?", "،": ",", "؛": ";", "٪": "%", "٫": ".", "٬": ",", "۔": ".", "。": ".", "、": ",", "，": ",", "！": "!", "？": "?", "：": ":", "；": ";", "％": "%", "．": ".", "።": ".", "፣": ",", "፤": ";", "፥": ",", "፦": ":", "၊": ",", "・": " ", "’": "'", "‘": "'", "ʼ": "'", "`": "'", "\u200c": "", "\u200d": "", "\u00ad": "", "\u200b": "", "\u200e": "", "\u200f": "", "\ufeff": "", "\u00a0": " ", "\u202f": " "}  # fmt: skip


def swaps(letters, info):
    """Everything that turns into something else before reading: capitals, letters written in two parts, digits, signs."""
    out, scripts = dict(SIGNS), {unicodedata.name(c, "?").split()[0] for c in letters}
    if "'" not in letters:
        out |= {k: "" for k in ("'", "’", "‘", "ʼ", "`")}
    out |= info.get("swap", {})
    for zero in DIGITS:
        if scripts & {unicodedata.name(zero[0]).split()[0], "EXTENDED"} or zero[0] == "０" and info.get("solid"):
            out |= {d: str(i) for i, d in enumerate(zero)}
    latin = [chr(c) for c in range(0xC0, 0x250) if chr(c).isalpha()] if "LATIN" in scripts else []
    for c in sorted(set(letters) | set(latin)):
        low, plain = info.get("lower", {}).get(c, c.lower()), "".join(x for x in unicodedata.normalize("NFD", c.lower()) if not unicodedata.combining(x))
        to = low if low in letters else plain if plain and all(x in letters for x in plain) else {"ß": "ss", "æ": "ae", "œ": "oe", "ø": "o", "đ": "d", "ł": "l", "ı": "i"}.get(low)
        if to and to != c and all(x in letters for x in to) and c not in out:
            out[c] = to
    for c in letters:
        big = info.get("upper", {}).get(c, c.upper())
        if len(big) == 1 and big != c and big not in letters:
            out.setdefault(big, c)
        for form in {unicodedata.normalize("NFD", c), unicodedata.normalize("NFD", big)} - {c, big}:
            if 1 < len(form) <= 3:
                out.setdefault(form, c)
    for c in range(0x900, 0xE00) if scripts & {"DEVANAGARI", "BENGALI", "GURMUKHI", "GUJARATI", "TAMIL", "TELUGU", "KANNADA"} else ():
        form = unicodedata.normalize("NFC", chr(c))
        if form != chr(c) and all(x in letters for x in form):
            out[chr(c)] = form
    if "ARABIC" in scripts:  # the small signs for short vowels, where the rules don't know them
        out |= {chr(c): "" for c in [*range(0x64B, 0x653), 0x670, 0x640] if chr(c) not in letters}
    if "LATIN" in scripts:
        out |= {chr(c): "" for c in range(0x300, 0x370) if chr(c) not in out and chr(c) not in letters}
    if info.get("solid"):
        out |= {chr(0xFF21 + i): chr(65 + i) for i in range(26)} | {chr(0xFF41 + i): chr(97 + i) for i in range(26)}
    return {k: v for k, v in sorted(out.items()) if k not in letters or len(k) > 1}


def number_words(code, info, tidy, letters):
    if info["num"] in sources.NUMBERS:
        spell, point = sources.NUMBERS[info["num"]]
    else:
        s = Speller(sources.rbnf(info["num"]), info.get("start"))
        spell, point = s.spell, s.point
    t = table(spell, UNITS[info.get("units", "west")], not (info.get("solid") or info.get("glued")))
    clean = lambda s: "".join(c for c in tidy(s.replace("-", " ")) if c in letters or c in " /*")
    t = {"small": [clean(s) for s in t["small"]], "hundreds": [clean(s) for s in t["hundreds"]], "joiner": clean(t["joiner"]), "units": [[u[0], *map(clean, u[1:])] for u in t["units"]]}
    percent = info["percent"] if "*" in info["percent"] else "* " + info["percent"]
    return t | {"point": clean(info.get("point", point)).strip(), "percent": clean(percent), "and": clean(info["also"]), "years": ["oh", "hundred"] if code in ("en", "pcm") else None}


def write(data):
    content = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode()
    c = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return b"MASL" + struct.pack("<BBHI", 1, 0, 0, len(content)) + c.compress(content) + c.flush()


class Quick(Language):
    """The same reader, faster with thousands of rules: it looks up what stands around a letter instead of trying one rule after another."""

    def __init__(self, data):
        super().__init__(data)
        self.table = {c: learn.index(rs) for c, rs in self.rules.items()}

    def _sound(self, s, i):
        return learn.look(self.table.get(s[i]), s, i, self.kinds) or ""


def score(words, answers, says, weight=None):
    """Wrong mouth shapes in per cent."""
    bad = total = 0
    for w in words:
        v = weight(w) if weight else 1
        got = SOUNDS.shapes(SOUNDS.split(says(w)))
        wrong, size = min((learn.distance(got, SOUNDS.shapes(a)), len(a)) for a in answers[w])
        bad, total = bad + v * wrong, total + v * size
    return 100 * bad / max(total, 1e-12)


def settle(d, chosen, info):
    """Of several readings of a word, puts the one first that the spelling suggests."""
    if d.cut or not d.equal:
        return
    sure = learn.align({w: d.answers[w][0] for w in chosen[:20000] if d.equal.get(w, 1) == 1}, info.get("most", 4))
    if len(sure) < 500:
        return
    quick = {c: learn.index(rs) for c, rs in learn.rules(sure, lambda w: 1, SOUNDS.shapes, 2, 3, 5).items()}
    for w in chosen:
        n = d.equal.get(w, 1)
        if n > 1:
            guess, all_ = SOUNDS.shapes(learn.read(quick, w)), d.answers[w]
            d.answers[w] = sorted(all_[:n], key=lambda s: learn.distance(guess, SOUNDS.shapes(s))) + all_[n:]


def make(code, info):
    began = time.time()
    d = sources.load(code, info, SOUNDS)  # words with their sounds, how often each is used, texts to test with
    often, answers = d.often, d.answers
    zipf = lambda w: max(0.0, math.log10(often.get(w, 0) * 1e9 + 1))
    order = sorted(answers, key=lambda w: (-often.get(w, 0), w))
    limit = info.get("words", 40000)
    top = min(limit, max(limit // 2, sum(w in often for w in order)))
    rest = order[top:]
    random.Random(1).shuffle(rest)
    chosen = order[:top] + rest[: limit - top]
    held = {w for w in chosen if zlib.crc32(w.encode()) % 10 == 0 and (len(w) > 1 or not info.get("solid"))}
    settle(d, chosen, info)
    cut = d.cut or learn.align({w: answers[w][0] for w in chosen if w not in d.parts} | {w: s for w, s in d.extra.items() if w not in answers and w not in d.parts}, info.get("most", 4)) | d.parts
    cut = {w: c for w, c in cut.items() if len(c) == len(w)}
    letters = sorted({c for w in cut for c in w} | {c for run in d.runs for w, _ in run for c in w})
    if any("a" <= c <= "z" for c in letters):
        for c in "abcdefghijklmnopqrstuvwxyz":
            if c not in letters:
                cut[c], letters = [SOUNDS.split({"c": "k", "q": "k", "x": "ks", "y": "i", "w": "w", "v": "v", "j": "ʒ"}.get(c, c))], letters + [c]
    weight = lambda w: info.get("faint", 0.3) if w in d.extra and w not in answers else 1 + max(0.0, zipf(w) - 2)
    gain, reach, span = info.get("gain", 3), info.get("reach", 3), info.get("span", 5)

    def teach(words, known=()):
        """Rules from words and, in a language without spaces, from phrases. Words that will be on the list are taken out."""
        words, longest = set(words), max(map(len, known), default=0)
        all_ = [(w, cut[w]) for w in cut if w in words and w not in known]
        for run in d.runs:
            if all(w in words or w not in cut for w, _ in run):
                parts = [cut[w] if w in cut and w in answers and answers[w][0] == s else sources.one(w, s) for w, s in run]
                all_ += learn.between("".join(w for w, _ in run), sum(parts, []), known, longest)
        return learn.rules(all_, weight, SOUNDS.shapes, gain, reach, span, kind)

    kind = {} if info.get("plain") else learn.kinds(letters)
    swap = swaps(letters, info | {"swap": info.get("swap", {}) | d.swap})
    data = dict(code=code, name=info["name"], own=info["own"], swap=swap, kinds={}, rules={}, words="", common="", solid=bool(info.get("solid")), glued=bool(info.get("glued")), accent=info.get("accent", 1), numbers={}, credits=d.credits)
    tidy = lambda s: Language.tidy(type("", (), {"swap": swap}), s)
    data["numbers"] = number_words(code, info, tidy, set(letters))
    data["common"] = info.get("common") or " ".join([w for w in sorted(often, key=lambda w: -often[w]) if all(c in letters for c in w)][:50])

    def finish(found, listed):
        text = learn.text(found)
        for mark in info.get("marks", ""):  # a written accent shows the stressed syllable
            if mark in text:
                text[mark] = "|".join(re.sub(f"=([^{VOWELS}]*)([{VOWELS}])", r"=\1ˈ\2", r) for r in text[mark].split("|"))
        used = set("12345") & set("".join(v.split("=")[0] for t in text.values() for v in t.split("|")))
        return data | {"kinds": {k: "".join(c for c in letters if kind.get(c) == k) for k in sorted(used)}, "rules": text, "words": " ".join(f"{w}:{''.join(s)}" for w, s in sorted(listed.items()))}

    def exceptions(found, known):
        """Words that the rules get wrong, the ones that matter most first."""
        l, worth = Quick(finish(found, {})), []
        if d.runs:
            wrong, seen, wanted, quick = Counter(), Counter(), set(known), {c: learn.index(rs) for c, rs in found.items()}
            for run in d.runs:
                parts, i = learn.read(quick, "".join(w for w, _ in run), reach, kind, True), 0
                for w, s in run:
                    seen[w] += 1
                    wrong[w] += learn.distance(SOUNDS.shapes(sum(parts[i : i + len(w)], ())), SOUNDS.shapes(s)) if w in wanted else 0
                    i += len(w)
            for w, n in wrong.items():
                if n / seen[w] > 0.3 and w in answers and len(w) > 1:
                    worth.append((n / (len(w) + len(answers[w][0]) + 2), w))
            worth.sort(reverse=True)
            return {w: answers[w][0] for _, w in worth[: info.get("listed", 2500)]}
        usual = set(order[:500])  # everyday words must get their usual reading, for others any will do
        for w in known:
            wrong = min(learn.distance(SOUNDS.shapes(SOUNDS.split(l.word(w))), SOUNDS.shapes(a)) for a in answers[w][: 1 if w in usual else None])
            if wrong and " " not in w and len(w) <= 20:
                worth.append((often.get(w, 0) * wrong / (len(w) + len(answers[w][0]) + 2), w))
        worth.sort(reverse=True)
        return {w: answers[w][0] for v, w in worth[: info.get("listed", 2500)] if v > info.get("least", 2e-8)}

    def both(words):
        """Rules, and the list of words that they get wrong."""
        lexicon = {w: answers[w][0] for w in [w for w in order if w in words and len(w) > 1][: info.get("lexicon", 0)]} | {w: v for w, v in d.listed.items() if w in words or w not in cut}
        found = teach(words, lexicon)
        if info.get("lexicon"):
            return found, lexicon
        listed = exceptions(found, [w for w in chosen if w in words]) | lexicon
        return teach(words, listed) if info.get("solid") else found, listed

    blind = Quick(finish(*both({w for w in cut if w not in held})))  # learned without a tenth of the words, to see how it does on new ones
    found, listed = both(set(cut))
    data = finish(found, listed)
    full = Quick(data)
    result = {"code": code, "name": info["name"], "own": info["own"], "words": len(answers), "kb": round(len(write(data)) / 1000, 1)}
    if d.check:
        print(code, "words found another way are off by", round(score(sorted(d.check), answers, lambda w: "".join(d.check[w])), 1), "% on", len(d.check), "known ones", file=sys.stderr)
    if held:
        result["new"] = round(score(sorted(held), answers, blind.word), 1)
    if d.texts:  # running text with a known reading
        result["everyday"] = round(score(list(d.texts), d.texts, lambda t: "".join(full.word(x) for x in re.findall("[" + re.escape("".join(letters)) + "]+", tidy(t)))), 1)
    elif often and d.measured:
        used = {w: f for w, f in often.items() if w and all(c in letters for c in w)}
        known = [w for w in answers if used.get(w)]
        cover = sum(used[w] for w in known) / sum(used.values())
        known = sorted(known, key=lambda w: (-used[w], w))[:40000]  # the rest hardly weighs anything
        off = cover * score(known, answers, full.word, lambda w: used[w]) + (1 - cover) * result["new"]
        if d.found and d.check:  # words that a related language helped with do better than new ones
            more = sum(used.get(w, 0) for w in d.found if w not in answers) / sum(used.values())
            off -= more * (result["new"] - score(sorted(d.check), answers, lambda w: "".join(d.check[w])))
            cover += more
        result["everyday"] = round(off, 1)
        result["known"] = round(100 * cover)
    (ROOT / "languages").mkdir(exist_ok=True)
    if code == "en":  # built into every face
        (ROOT / "src/mascaron/data/english.json").write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    else:
        (ROOT / f"languages/{code}.lang").write_bytes(write(data))
    result |= {"rules": sum(map(len, found.values())), "listed": len(listed), "seconds": round(time.time() - began)}
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("codes", nargs="*", help="languages to make (default: all)")
    p.add_argument("--note", default="", help="what changed, for the history in benchmark.json")
    a = p.parse_args()
    path = ROOT / "languages/benchmark.json"
    for code in a.codes or LANGUAGES:
        r = make(code, LANGUAGES[code])
        print(json.dumps(r, ensure_ascii=False), flush=True)
        sources.keep(path, r, a.note)


if __name__ == "__main__":
    main()
