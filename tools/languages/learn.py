"""Learns how a language is read aloud, from a pronunciation dictionary.

The result is a short list of rules per letter: left_right=sounds, tried in order, where left and right are the letters
around it and # is the edge of the word. Words that the rules get wrong go on a list of their own."""

import math
import re
import unicodedata
from collections import Counter, defaultdict

import numpy as np


class Sounds:
    """The phonetic letters that Mascaron knows, and the mouth shape of each."""

    def __init__(self, table):
        self.table = table

    def split(self, ipa):
        s = unicodedata.normalize("NFD", ipa.replace("ç", "\1").replace("g", "ɡ").replace("c\u0327", "\1"))
        s, out, i = "".join(c for c in s if not unicodedata.combining(c)).replace("\1", "ç"), [], 0
        while i < len(s):
            hit = next((s[i : i + n] for n in (3, 2, 1) if s[i : i + n] in self.table), None)
            if hit:
                out.append(hit)
            elif s[i] == "ː" and out and out[-1][-1] != "ː":  # a long sound
                out[-1] += "ː"
            i += len(hit) if hit else 1
        return tuple(out)

    def shapes(self, sounds):
        return tuple(self.table[s.rstrip("ː")][0] for s in sounds)


def distance(a, b):
    """How many mouth shapes must be added, removed or changed to get from a to b."""
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        corner, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            corner, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, corner + (x != y))
    return row[-1]


def align(words, most):
    """Finds which sounds belong to which letter. words: {word: sounds}. Returns {word: [sounds of each letter]}."""
    likely, out = {}, {}
    for turn in range(5):
        seen, total, out = Counter(), Counter(), {}
        for w, p in words.items():
            n, m = len(w), len(p)
            if m > most * n:
                continue
            best, back = {0: 0.0}, []
            for i in range(n):
                now, came = {}, {}
                ideal = m / n
                for j, score in best.items():
                    for k in range(min(most, m - j) + 1):
                        if m - j - k > most * (n - i - 1):
                            continue
                        s = score + (likely.get((w[i], p[j : j + k]), -14.0) if turn else -abs(j + k - (i + 1) * ideal) - 0.6 * abs(k - ideal))
                        if j + k not in now or s > now[j + k]:
                            now[j + k], came[j + k] = s, j
                best = now
                back.append(came)
            if m not in best:
                continue
            j, cut = m, []
            for came in reversed(back):
                cut.append(p[came[j] : j])
                j = came[j]
            cut.reverse()
            out[w] = cut
            for a, c in zip(w, cut):
                seen[a, c] += 1
                total[a] += 1
        likely = {k: math.log(v / total[k[0]]) for k, v in seen.items()}
    return out


def kinds(letters):
    """What kind of letter each one is, as a digit: 1 a vowel or vowel sign, 2 a consonant, 3 the sign for no vowel (India) or a
    vowel written before its consonant (Thai), 4 a vowel that stands alone, 5 the rest. Scripts without such kinds get none."""
    out = {}
    for c in letters:
        name = unicodedata.name(c, "?")
        script, plain = name.split()[0], unicodedata.normalize("NFD", c.lower())[0]
        if script == "LATIN" or script in ("CYRILLIC", "GREEK"):
            out[c] = "1" if plain in "aeiouyæœøıəаеиоуыэюяєіїαεηιουω" else "2"
        elif script == "ARABIC":
            out[c] = "1" if c in "اآأإوىيیے" else "2"
        elif script in ("DEVANAGARI", "BENGALI", "GURMUKHI", "GUJARATI", "TAMIL", "TELUGU", "KANNADA"):
            out[c] = "1" if "VOWEL SIGN" in name else "3" if "VIRAMA" in name else "2" if unicodedata.category(c) == "Lo" and not re.search(r"LETTER (A|AA|I|II|U|UU|E|EE|AI|O|OO|AU|VOCALIC R|SHORT E|SHORT O|CANDRA [EO])$", name) else "4" if unicodedata.category(c) == "Lo" else "5"
        elif script == "THAI":
            out[c] = "3" if c in "เแโใไ" else "1" if 0xE30 <= ord(c) <= 0xE3A or c == "ๅ" else "2" if ord(c) < 0xE2F else "5"
    return out


def rules(cut, weight, shapes, gain, reach=3, span=5, kind=None):
    """From general to special: a rule is added when it puts right at least `gain` more letters than it spoils.
    What stands around a letter is given as letters, as kinds of letters, or as the nearest letters and the kinds further out."""
    kind, edge, sounds, forms, form_of = kind or {}, "#" * reach, {}, {}, []
    chars, said, heavy = [], [], []
    for w, parts in cut.items() if isinstance(cut, dict) else cut:
        chars.append(edge + w + edge)
        said += [-1] * reach
        for c in parts:
            if c not in sounds:
                sounds[c] = len(sounds)
                form_of.append(forms.setdefault(shapes(c), len(forms)))
            said.append(sounds[c])
        said += [-1] * reach
        heavy += [weight(w)] * (len(w) + 2 * reach)
    names, form_of, everything = list(sounds), np.array(form_of), "".join(chars)
    letters = np.frombuffer(everything.encode("utf-32-le"), np.uint32).astype(np.uint64)
    groups_of = np.frombuffer("".join(kind.get(c, c) for c in everything).encode("utf-32-le"), np.uint32).astype(np.uint64)
    at = np.flatnonzero(np.array(said) >= 0)
    sound, v = np.array(said)[at], np.array(heavy, float)[at]
    shape, now, many, found = form_of[sound], np.full(len(at), -1), len(forms), defaultdict(list)
    mix = np.random.default_rng(1).integers(1, 2**63, 2 * reach + 2, dtype=np.uint64) | np.uint64(1)  # turns what stands around a letter into one number
    sizes = sorted(((l, r) for l in range(reach + 1) for r in range(reach + 1) if l + r <= span), key=lambda s: (sum(s), s[0]))
    views = [lambda d: groups_of, lambda d: letters if abs(d) == 1 else groups_of, lambda d: letters]
    for l, r in sizes:
        for view in views if kind and l + r else views[2:]:
            around = letters[at] * mix[-1]
            for d in [*range(-l, 0), *range(1, r + 1)]:
                x = view(d)[at + d]
                around = around + (x * x + x) * mix[d + reach]
            _, first, group = np.unique(around, return_index=True, return_inverse=True)
            pair, part = np.unique(group * many + shape, return_inverse=True)
            total = np.bincount(part, v)
            best = np.lexsort((pair, -np.round(total, 9), pair // many))
            best = best[np.r_[True, np.diff(pair[best] // many) > 0]]  # the heaviest shape of every group
            right = np.bincount(group, v * (now == shape), len(first))
            good = total[best] - right >= gain if l + r else np.full(len(first), True)
            answer = pair[best] % many
            mine = good[group] & (answer[group] == shape)
            which, part = np.unique(group[mine] * len(names) + sound[mine], return_inverse=True)
            amount = np.zeros(len(first))
            name = np.zeros(len(first), int)
            for k, t in zip(which.tolist(), np.bincount(part, v[mine]).tolist()):
                g, n = divmod(k, len(names))
                if t > amount[g]:
                    amount[g], name[g] = t, n
            now = np.where(good[group], answer[group], now)
            for g in np.flatnonzero(good).tolist():
                i = int(at[first[g]])
                look = lambda d: everything[i + d] if view(d) is letters else kind.get(everything[i + d], everything[i + d])
                found[everything[i]].append(("".join(look(d) for d in range(-l, 0)), "".join(look(d) for d in range(1, r + 1)), names[name[g]]))
    return {letter: _tidy(f[::-1], kind) for letter, f in found.items()}


def _tidy(rs, kind):
    """Drops a rule when the next one that would answer in its place says the same."""
    if len(rs) < 2:
        return rs
    wide, number = max(max(len(left), len(right)) for left, right, _ in rs), {}
    code = lambda c: ord(c) if c else 0
    place = lambda side: np.array([[code(c) for c in x.ljust(wide, "\0")] if wide else [] for x in side], int).reshape(len(rs), wide)
    letters = np.c_[place([left[::-1] for left, _, _ in rs]), place([right for _, right, _ in rs])]
    group = np.vectorize(lambda c: code(kind.get(chr(c))) if c else 0, otypes=[int])(letters) if letters.size else letters
    says, keep = np.array([number.setdefault(s, len(number)) for _, _, s in rs]), []
    for n in range(len(rs)):
        a, ka, b, kb = letters[n], group[n], letters[n + 1 :], group[n + 1 :]
        same, wider = (a == b) | (ka == b), says[n + 1 :] == says[n]
        spare = np.flatnonzero(wider & (same | (b == 0)).all(1))
        clash = np.flatnonzero(~wider & (same | (kb == a) | (a == 0) | (b == 0)).all(1))
        if not len(spare) or len(clash) and clash[0] < spare[0]:
            keep.append(rs[n])
    return keep


def between(w, parts, known, longest):
    """What is left of a phrase when the known words are taken out, with its sounds."""
    i = start = 0
    while i < len(w):
        n = next((n for n in range(min(longest, len(w) - i), 1, -1) if w[i : i + n] in known), 0)
        if n and i > start:
            yield w[start:i], parts[start:i]
        i += n or 1
        start = i if n else start
    if len(w) > start:
        yield w[start:], parts[start:]


def index(rs):
    """The rules of a letter by what must stand around it, and the sizes that occur."""
    table = {}
    for n, (left, right, sounds) in enumerate(rs):
        table.setdefault((left, right), (n, sounds))
    return table, sorted({(len(left), len(right)) for left, right in table})


def look(found, s, i, kind):
    """The first rule that fits the letter at place i."""
    if not found:
        return None
    table, sizes = found
    best = (1 << 60, None)
    for l, r in sizes:
        left, right = s[i - l : i], s[i + 1 : i + 1 + r]
        hits = [table.get((left, right))]
        if kind and l + r:
            kl, kr = "".join(kind.get(c, c) for c in left), "".join(kind.get(c, c) for c in right)
            hits += [table.get((kl, kr)), table.get((kl[:-1] + left[-1:], right[:1] + kr[1:]))]
        for hit in hits:
            if hit and hit[0] < best[0]:
                best = hit
    return best[1]


def read(rs, w, reach=3, kind=None, apart=False):
    """The sounds of a word, or of each letter apart."""
    s, kind = "#" * reach + w + "#" * reach, kind or {}
    out = [look(rs.get(s[i]), s, i, kind) or () for i in range(reach, reach + len(w))]
    return out if apart else sum(out, ())


def text(rs):
    return {a: "|".join(f"{left}_{right}={''.join(sounds)}" for left, right, sounds in found) for a, found in sorted(rs.items())}
