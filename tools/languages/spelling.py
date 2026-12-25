"""Number words for a language file, from the spelling rules that Unicode publishes for each language (CLDR, RBNF)."""

import re


class Speller:
    """Reads one CLDR rule file, such as es-SpelloutRules.txt, and spells whole numbers with it."""

    def __init__(self, text, start=None):
        self.sets, now = {}, None
        for line in text.splitlines():
            line = line.strip()
            if re.fullmatch(r"%%?[\w-]+:", line):
                now = self.sets.setdefault(line[:-1], {"rules": [], "point": ""})
            elif now is not None and (m := re.match(r"(\d+)(?:/(\d+))?(>*):\s?(.*);$", line)):
                base, radix = int(m[1]), int(m[2] or 10)
                now["rules"].append((base, radix ** max(0, self._power(base, radix) - len(m[3])), m[4].lstrip("'")))
            elif now is not None and (m := re.match(r"[x0][.,]x:\s?(.*);$", line)) and not now["point"]:
                now["point"] = re.sub(r"[<>][^<>]*[<>]|=[^=]*=", "", m[1]).strip(" '")
        self.start = start or next(s for s in ("%spellout-cardinal", "%spellout-cardinal-masculine", "%spellout-cardinal-neuter", "%spellout-cardinal-common", "%spellout-numbering") if s in self.sets)
        self.point = next((s["point"] for s in self.sets.values() if s["point"]), "")

    @staticmethod
    def _power(base, radix):
        p = 0
        while base >= radix ** (p + 1):
            p += 1
        return p

    def spell(self, n, name=None):
        rules = self.sets[name or self.start]["rules"]
        base, unit, text = next(r for r in reversed(rules) if r[0] <= n)
        unit = unit if base else 1
        big, rest = divmod(n, unit) if base else (0, n)
        text = re.sub(r"\[([^\[\]|]*)\|?([^\[\]]*)\]", lambda m: m[1] if rest else m[2], text)
        text = re.sub(r"\$\(cardinal,(.*?)\)\$", lambda m: self._plural(m[1], big), text)
        inner = lambda n, to: self.spell(n, to if to.startswith("%") else name)
        text = re.sub(r"<([^<>]*)<", lambda m: inner(big, m[1]), text)
        text = re.sub(r">([^<>]*)>", lambda m: inner(rest, m[1]), text)
        return re.sub(r"=(%[^=]*)=", lambda m: inner(n, m[1]), text).replace("\u00ad", "").replace("\u200b", "")

    @staticmethod
    def _plural(forms, n):
        f = dict(re.findall(r"(\w+)\{(.*?)\}", forms))
        kind = "other"
        if n % 10 == 1 and n % 100 != 11:
            kind = "one"
        elif 2 <= n % 10 <= 4 and not 12 <= n % 100 <= 14:
            kind = "few"
        return f.get(kind) or f.get("many") or f["other"]


def table(spell, scales, spaced=True):
    """What a player needs to say any whole number: 0-99, the hundreds, and the bigger units as [value, one, two, several].
    In `several`, a star stands for the count. A hundred can have a second form, after a slash, for when more follows."""
    gap = " " if spaced else ""
    small, hundreds = [spell(n) for n in range(100)], []
    joiner = max(("", " ", " and ", " și ", "-", " e ", " y ", " da ", " ve "), key=lambda j: sum(spell(h * 100 + r) == spell(h * 100) + j + small[r] for h in range(2, 9) for r in (1, 7, 21, 55)))
    for h in range(1, 10):
        alone, with_rest = spell(h * 100), spell(h * 100 + 55)
        before = with_rest[: -len(small[55])] if with_rest.endswith(small[55]) else alone + joiner
        before = before[: -len(joiner)] if joiner and before.endswith(joiner) else before
        hundreds.append(alone if before == alone else alone + "/" + before)
    units = []
    for value, above in zip(sorted(scales, reverse=True), [10**12] + sorted(scales, reverse=True)):
        star = lambda n: spell(n * value).replace(spell(n), "*", 1) if spell(n) in spell(n * value) else "*" + gap + spell(value).split(" ")[-1]
        units.append([value, spell(value), spell(2 * value), star(5)] + ([star(30)] if 30 * value < above and star(30) != star(5) else []))   # Romanian: cinci mii, but treizeci de mii
    return {"small": small, "hundreds": hundreds, "joiner": joiner, "units": units}
