"""Downloads pronunciations, word frequencies and test texts, and brings them into one form."""

import json
import random
import re
import unicodedata
import urllib.request
from collections import Counter, defaultdict
from datetime import date
from pathlib import Path

import learn

CACHE = Path(__file__).parent / ".cache"
RAW = "https://raw.githubusercontent.com/"
WIKIPRON, IPADICT, UNILEX = RAW + "CUNY-CL/wikipron/master/data/scrape/tsv/", RAW + "open-dict-data/ipa-dict/master/data/", RAW + "unicode-org/unilex/main/data/frequency/"
CLDR, UD = RAW + "unicode-org/cldr-json/main/cldr-json/cldr-rbnf/rbnf/", RAW + "UniversalDependencies/"


class Data:
    def __init__(self):
        self.answers, self.often, self.cut, self.extra, self.listed, self.texts, self.check, self.found, self.runs, self.swap, self.credits = {}, {}, None, {}, {}, {}, {}, {}, [], {}, ""
        self.parts = {}  # the sounds of every letter, where they are known
        self.equal = {}  # words with several readings, none known to be the usual one
        self.measured = True  # False where the word frequencies are only a stand-in


def get(url, name=None):
    path = CACHE / (name or url.rsplit("/", 1)[1])
    if not path.exists():
        CACHE.mkdir(exist_ok=True)
        with urllib.request.urlopen(url, timeout=300) as r:
            path.write_bytes(r.read())
    return path.read_text(encoding="utf-8")


def remember(name, items, work):
    """work(item) for every item, kept in the cache because it takes long."""
    path = CACHE / (name + ".json")
    done = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    new = {x: work(x) for x in dict.fromkeys(items) if x not in done}
    if new:
        path.write_text(json.dumps(done | new, ensure_ascii=False), encoding="utf-8")
    return done | new


def rbnf(code):
    return get(CLDR + code + "-SpelloutRules.txt")


def dictionary(name, sounds, lower=str.lower):
    """(word, sounds) for every line of a pronunciation dictionary."""
    kind, name = name.split(":")
    if kind == "g":
        for line in get(GOOGLE + name + "/data/lexicon.tsv", "google_" + name + ".tsv").splitlines():
            w, _, ipa = line.partition("\t")
            if ipa and " " not in w and (s := sounds.split("".join(GOOGLE_SOUNDS[name].get(x, x) for x in ipa.replace(".", " ").split()))):
                yield lower(unicodedata.normalize("NFC", w)), s
        return
    text = get(WIKIPRON + name + ".tsv") if kind == "w" else get(IPADICT + name + ".txt", "ipa_" + name + ".txt")
    for line in text.splitlines():
        w, _, ipa = line.partition("\t")
        w = lower(unicodedata.normalize("NFC", w.strip())).replace("\u200c", "").replace("\u200d", "").replace("’", "'")
        for way in ipa.split(", ") if kind == "i" else [ipa]:
            if kind == "i" and " " in w:  # a phrase: every word on its own
                ws, ps = w.split(" "), way.strip("/ ").split(" ")
                if len(ws) == len(ps):
                    yield from ((a, s) for a, p in zip(ws, ps) if (s := sounds.split(p)))
            elif " " not in w and (s := sounds.split(way)):
                yield w, s


def frequency(name):
    kind, code = (name + ":").split(":")[:2]
    if kind == "wf":
        import wordfreq

        return dict(wordfreq.get_frequency_dict(code, "best"))
    if kind == "tnc":
        lines = [x.split("\t") for x in get(RAW + "PyThaiNLP/pythainlp/dev/pythainlp/corpus/tnc_freq.txt").splitlines() if "\t" in x]
    elif kind == "ul":
        lines = [x.split("\t") for x in get(UNILEX + code + ".txt", "freq_" + code + ".txt").splitlines() if "\t" in x][1:]
    out = Counter()
    for w, n in lines:
        out[unicodedata.normalize("NFC", w).lower()] += float(n)
    total = sum(out.values())
    return {w: n / total for w, n in out.items()}


def treebank(name, parts=("train",)):
    """Sentences of a Universal Dependencies treebank as (text, words)."""
    out = []
    for part in parts:
        text, words = "", []
        for line in get(f"{UD}{name}/master/{TREES[name]}-ud-{part}.conllu", f"ud_{TREES[name]}-{part}.conllu").splitlines():
            if line.startswith("# text = "):
                text, words = line[9:], []
            elif re.match(r"\d+\t", line):
                words.append(line.split("\t")[1])
            elif not line and text:
                out.append((text, words))
                text = ""
    return out


GOOGLE = RAW + "google/language-resources/master/"
GOOGLE_SOUNDS = {
    "bn": {"O": "ɔ", "E": "æ", "i^": "ɪ", "u^": "ʊ", "o^": "o", "e^": "e", "N": "ŋ", "kh": "k", "g": "ɡ", "gh": "ɡ", "c": "tʃ", "ch": "tʃ", "j": "dʒ", "jh": "dʒ", "T": "ʈ", "Th": "ʈ", "D": "ɖ", "Dh": "ɖ", "th": "t", "dh": "d", "bh": "b", "sh": "ʃ", "r": "ɾ"},
    "jv": {"ex": "ə", "ox": "ɔ", "ng": "ŋ", "ny": "ɲ", "gl": "ʔ", "th": "ʈ", "dh": "ɖ", "c": "tʃ", "j": "dʒ", "y": "j", "sh": "ʃ", "hx": "h", "g": "ɡ", "ai": "ai", "au": "au", "oi": "oi"},
}
TREES = {"UD_Japanese-GSD": "ja_gsd", "UD_Chinese-GSDSimp": "zh_gsdsimp", "UD_Thai-PUD": "th_pud", "UD_Cantonese-HK": "yue_hk"}
CREDIT = {
    "w": "Wiktionary contributors, collected by WikiPron (CC BY-SA)",
    "i": "ipa-dict (MIT) and the dictionaries it is made from",
    "g": "Google language resources (CC BY 4.0)",
    "wf": "wordfreq by Robyn Speer (word frequencies)",
    "ul": "Unilex, Unicode (word frequencies)",
    "tnc": "PyThaiNLP, from the Thai National Corpus (word frequencies, CC0)",
}


def repair(code, w, s):
    """What a dictionary writes in a way that would move the mouth wrongly. None drops the entry."""
    if code == "en":  # which, when
        return s[:n] + s[n + 1 :] if (n := next((n for n in range(len(s) - 1) if s[n : n + 2] == ("h", "w")), None)) is not None else s
    if code == "vi":  # ch and tr, with the lips of an English ch
        return tuple("tɕ" if x == "c" else x for x in s)
    if code == "pl":  # y
        return tuple("ɨ" if x == "ɘ" else x for x in s)
    if code == "pt":  # the r of the countryside
        return tuple("ʁ" if x in ("ɻ", "ɹ") else x for x in s)
    if code == "fa":
        return tuple("ɾ" if x == "ɹ" else x for x in s)
    if code == "pnb" and s[-1:] == ("ə",) and w[-1] not in "اہہے":  # a breath after the last consonant
        return s[:-1]
    if code == "bn" and "".join(s).endswith(("noun", "verb", "adjective")):
        return None
    return s


def load(code, info, sounds):
    d = Data()
    d.often = frequency(info["freq"])
    lower = (lambda w: w.replace("I", "ı").replace("İ", "i").lower()) if code == "tr" else str.lower
    special = {"zh": chinese, "ja": japanese}.get(code)
    if special:
        special(d, sounds)
    else:
        ways, count = defaultdict(list), Counter()
        for n, name in enumerate(info["dic"]):
            had = set(ways)
            for w, s in dictionary(name, sounds, lower):
                s = repair(code, w, s)
                if s and s not in ways[w]:
                    ways[w].append(s)
                    if w not in had and code != "en":  # Wiktionary sorts the ways to say a word by letter, not by how common they are
                        d.equal[w] = len(ways[w])
        for w in ways:
            count.update(set(w))
        latin = any("a" <= c <= "z" for c, _ in count.most_common(5))
        good = {c for c, n in count.items() if n >= (2 if info.get("solid") else max(4, len(ways) * 1e-4)) and (c.isalpha() or unicodedata.category(c) in ("Mn", "Mc") or c == "'" and code == "en") and (latin or not c.isascii())}
        d.answers = {w: v for w, v in ways.items() if w and len(w) <= 24 and set(w) <= good and 0.2 <= len(v[0]) / len(w) <= (8 if info.get("solid") or code in ("ko", "am") else 3)}
        d.often = {w: f for w, f in d.often.items()}
        if code in EXTRA:
            EXTRA[code](d, sounds, info | {"code": code})
        if info.get("open"):  # an apostrophe separates words
            d.swap |= {k: " " for k in ("'", "’", "‘", "ʼ", "`")}
        for w, s in (x.split(":") for x in info.get("say", "").split()):  # everyday words whose usual reading is known
            s = sounds.split(s)
            d.answers[w], d.listed[w] = [s] + [x for x in d.answers.get(w, []) if x != s], s
            d.equal.pop(w, None)
    d.credits = "Made for Mascaron from: " + "; ".join(dict.fromkeys([CREDIT[x.split(":")[0]] for x in info["dic"] + [info["freq"]] if x.split(":")[0] in CREDIT] + SPECIAL.get(code, []) + ["CLDR, Unicode (number words)"])) + (". wordfreq only ranks the words, none of its data is in here. Licence: Apache 2.0, and those of the sources" if code == "en" else ". Licence: CC BY-SA 4.0")
    return d


SPECIAL = {
    "zh": ["pypinyin (MIT)", "wordfreq by Robyn Speer (word frequencies)", "Universal Dependencies, Chinese GSD (test texts)"],
    "ja": ["pyopenjtalk and its dictionary (BSD)", "Universal Dependencies, Japanese GSD (CC BY-SA)", "ROHAN4600 by Masanori Morise (CC0, test texts)", "wordfreq by Robyn Speer (word frequencies)"],
}

# ---- Chinese: every character is one syllable, given by its pinyin

INITIALS = {"b": "p", "p": "p", "m": "m", "f": "f", "d": "t", "t": "t", "n": "n", "l": "l", "g": "k", "k": "k", "h": "x", "j": "tɕ", "q": "tɕ", "x": "ɕ", "zh": "tʂ", "ch": "tʂ", "sh": "ʂ", "r": "ʐ", "z": "ts", "c": "ts", "s": "s", "y": "", "w": ""}
FINALS = {"a": "a", "o": "wo", "e": "ɤ", "i": "i", "u": "u", "ü": "y", "v": "y", "ai": "aɪ", "ei": "eɪ", "ui": "weɪ", "ao": "aʊ", "ou": "oʊ", "iu": "joʊ", "ie": "jɛ", "üe": "ɥɛ", "ue": "ɥɛ", "ve": "ɥɛ", "er": "ɚ", "an": "an", "en": "ən", "in": "in", "un": "wən", "ün": "yn", "vn": "yn", "ang": "aŋ", "eng": "əŋ", "ing": "iŋ", "ong": "ʊŋ", "ia": "ja", "iao": "jaʊ", "ian": "jɛn", "iang": "jaŋ", "iong": "jʊŋ", "ua": "wa", "uo": "wo", "uai": "waɪ", "uan": "wan", "uang": "waŋ", "ueng": "wəŋ", "van": "ɥɛn", "üan": "ɥɛn", "ê": "ɛ"}  # fmt: skip


def syllable(p):
    """Pinyin without its tone to sounds."""
    whole = {"yu": "y", "yue": "ɥɛ", "yuan": "ɥɛn", "yun": "yn", "ye": "jɛ", "yan": "jɛn", "you": "joʊ", "yong": "jʊŋ", "ya": "ja", "yao": "jaʊ", "yang": "jaŋ", "yi": "i", "yin": "in", "ying": "iŋ", "wu": "u", "wa": "wa", "wo": "wo", "wai": "waɪ", "wei": "weɪ", "wan": "wan", "wen": "wən", "wang": "waŋ", "weng": "wəŋ", "yo": "jo", "n": "ən", "ng": "ən", "m": "m", "hm": "m", "hng": "ən"}
    if p in whole:
        return whole[p]
    first = p[:2] if p[:2] in INITIALS else p[:1] if p[:1] in INITIALS else ""
    rest = p[len(first) :]
    if rest == "i" and first in ("zh", "ch", "sh", "r"):
        return INITIALS[first] + "ɨ"
    if rest == "i" and first in ("z", "c", "s"):
        return INITIALS[first] + "ɨ"
    if first in ("j", "q", "x") and rest.startswith("u"):
        rest = {"u": "y", "ue": "ɥɛ", "uan": "ɥɛn", "un": "yn"}[rest]
        return INITIALS[first] + rest
    return INITIALS.get(first, "") + FINALS[rest] if rest in FINALS else None


def chinese(d, sounds):
    from pypinyin import lazy_pinyin

    say = lambda s: [syllable(p) for p in lazy_pinyin(s, v_to_u=True, errors=lambda x: ["?"] * len(x))]
    han = [chr(c) for c in range(0x4E00, 0x9FA6) if chr(c).encode("gb2312", "ignore") or chr(c).encode("big5", "ignore")[:1] and chr(c).encode("big5")[0] < 0xC9]
    d.cut = {}
    for w in han + [w for w in sorted(d.often, key=lambda w: -d.often[w]) if 1 < len(w) <= 8 and all("\u4e00" <= c <= "\u9fff" for c in w)][:50000]:
        ps = say(w)
        if None not in ps and len(ps) == len(w):
            d.cut[w] = [sounds.split(p) for p in ps]
            d.answers[w] = [sum(d.cut[w], ())]
    for text, _ in treebank("UD_Chinese-GSDSimp", ("test", "dev")):
        for run in re.findall("[\u4e00-\u9fa5]{2,}", text):
            ps = say(run)
            if None not in ps and len(ps) == len(run) and len(d.texts) < 4000:
                d.texts[run] = [sum(map(sounds.split, ps), ())]


# ---- Japanese: readings of whole sentences, so that the rules see what comes before and after

KANA = dict(zip("アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲンガギグゲゴザジズゼゾダヂヅデドバビブベボパピプペポヴ", "a i ɯ e o ka ki kɯ ke ko sa ɕi sɯ se so ta tɕi tsɯ te to na ni nɯ ne no ha çi ɸɯ he ho ma mi mɯ me mo ja jɯ jo ɾa ɾi ɾɯ ɾe ɾo wa o n ɡa ɡi ɡɯ ɡe ɡo za dʑi zɯ ze zo da dʑi zɯ de do ba bi bɯ be bo pa pi pɯ pe po vɯ".split()))
SMALL = {"ャ": "ja", "ュ": "jɯ", "ョ": "jo", "ァ": "a", "ィ": "i", "ゥ": "ɯ", "ェ": "e", "ォ": "o", "ヮ": "wa"}


def kana(text):
    """Katakana to sounds."""
    out = []
    double = False
    for c in text.replace("ヅ", "ズ").replace("ヂ", "ジ"):
        if c in SMALL and out:
            last, s = out[-1], SMALL[c]
            if s[0] == "j" and last[:-1] in ("ɕ", "tɕ", "dʑ"):
                s = s[1:]
            elif s[0] != "j" and last[-1:] == "ɯ" and last != "ɯ" and last[:-1] not in ("ɸ", "v", "ts"):
                last = last[:-1] + "wɯ"
            out[-1] = ("w" if last == "ɯ" else last[:-1]) + s
        elif c in KANA:
            s = KANA[c]
            out.append(s[: len(s) - 1] + "ː" + s[-1] if double and len(s) > 1 else s)
            double = False
        elif c == "ッ":
            double = True
        elif c == "ー" and out:
            out[-1] += "ː"
    s = "".join(out)
    return re.sub("ː+", "ː", s.replace("oɯ", "oː").replace("ei", "eː"))


def japanese(d, sounds):
    import pyopenjtalk

    fine = lambda s: re.fullmatch("[\u3041-\u3096\u30a1-\u30fc\u4e00-\u9fff々〆]+", s) is not None
    seen, sentences = defaultdict(Counter), []

    def tokens(text):
        return [(x["string"], sounds.split(kana(x["pron"].replace("’", "")))) for x in pyopenjtalk.run_frontend(text)]

    for text, _ in treebank("UD_Japanese-GSD"):
        run = []
        for w, s in tokens(text) + [("。", ())]:
            if fine(w) and (s or w in "っー"):
                seen[w][s] += 1
                run.append((w, s))
            else:
                if run:
                    sentences.append(run)
                run = []
    for w in [a + b for a in KANA for b in SMALL] + sorted(d.often, key=lambda w: -d.often[w])[:120000]:
        if fine(w):
            t = tokens(w)
            if len(t) == 1 and t[0][0] == w:
                seen[w][t[0][1]] += 1
    d.answers = {w: [s for s, _ in c.most_common()] for w, c in seen.items() if c.most_common(1)[0][0]}
    small = {a + b: [(), s] for a in KANA for b in SMALL if (s := sounds.split(kana(a + b)))}  # グェ is one sound, on its second letter
    d.runs = sentences
    parts = learn.align({w: v[0] for w, v in d.answers.items()}, 6)
    d.cut = parts | small
    for line in get(RAW + "mmorise/rohan4600/main/Rohan4600_transcript_utf8.txt", "ja_Rohan4600_transcript_utf8.txt").splitlines()[:2000]:
        text, reading = line.split(":", 1)[1].split(",")[:2]
        text = re.sub(r"\(.*?\)", "", text)
        for a, b in zip(re.split("[、。！？!?]", text), re.split("[、。！？!?]", reading)):
            if fine(a) and len(a) > 1:
                d.texts[a] = [sounds.split(kana(b))]


def one(w, s):
    """A rare reading of a word: its sounds, spread evenly over its characters."""
    n = len(w)
    return [tuple(s[len(s) * i // n : len(s) * (i + 1) // n]) for i in range(n)]


# ---- Languages with small dictionaries: more is known about their spelling


def egyptian(d, sounds, info):
    """The dictionary is small. Everyday words come from a list of our own, the rest from Standard Arabic with Egyptian sounds."""
    swap, words, often = {"dʒ": "ɡ", "q": "ʔ", "θ": "t", "ð": "d"}, {}, frequency("wf:ar")
    dark = lambda w, s: tuple(("ɑ" if re.search("[صضطظقرخغ]", w) else "æ") + x[1:] if x[0] in "aæ" and x[1:] in ("", "ː") else x for x in s)
    for w, s in dictionary("w:ara_arab_broad", sounds):
        if w not in d.answers and w not in words and often.get(w, 0) > 1e-7 and re.fullmatch("[\u0621-\u064a]+", w):
            words[w] = dark(w, (swap.get(x, x) for x in s))
    d.extra = words
    d.often = {w: 1e-5 for w in d.answers}
    for n, x in enumerate(EGYPTIAN.split()):
        w, s = x.split(":")
        d.listed[w] = dark(w, sounds.split(s))
        d.often[w] = 1e-2 / (n + 1)
    d.measured = False


EGYPTIAN = """من:mɪn في:fi فى:fi على:ʕala ده:da دي:di دى:di اللي:ɪlli مش:meʃ انا:ana أنا:ana انت:ɪnta إنت:ɪnta أنت:ɪnta ايه:eh إيه:eh و:wɪ يا:ja كل:koll ما:ma لا:la لأ:laʔ
كان:kan كانت:kanɪt مع:maʕa عن:ʕan لو:law بس:bass كده:keda كدا:keda هو:howwa هي:hejja هى:hejja هم:homma هما:homma احنا:ɛħna إحنا:ɛħna انتي:ɪnti إنتي:ɪnti انتو:ɪntu دول:dol ليه:leh ازاي:ɪzzaj إزاي:ɪzzaj فين:fen امتى:ɪmta إمتى:ɪmta مين:min كام:kam
علشان:ʕalaʃan عشان:ʕaʃan برضه:bardo برضو:bardo دلوقتي:dɪlwaʔti النهارده:ɪnnaharda النهاردة:ɪnnaharda امبارح:ɪmbarɛħ بكرة:bokra بكره:bokra كمان:kaman اوي:ʔawi أوي:ʔawi قوي:ʔawi شوية:ʃwajja كتير:kɪtir كويس:kwajjɪs كويسة:kwajjɪsa حاجة:ħaɡa حاجه:ħaɡa فيه:fi مفيش:mafiʃ مافيش:mafiʃ بتاع:bɪtaʕ بتاعت:bɪtaʕɪt بتاعي:bɪtaʕi زي:zajj زى:zajj يعني:jaʕni لسه:lɪssa لسة:lɪssa خالص:xalɪs طب:tab طيب:tajjɪb ماشي:maʃi ايوه:ajwa أيوه:ajwa أيوة:ajwa ايوة:ajwa بقى:baʔa بقي:baʔa اهو:aho أهو:aho جدا:ɡɪddan يلا:jalla يالا:jalla حد:ħadd
عايز:ʕajɪz عايزة:ʕajza عاوز:ʕawɪz عاوزة:ʕawza عندي:ʕandi عندك:ʕandak عنده:ʕando معايا:maʕaja معاك:maʕak ليا:lejja ليك:lik بيك:bik فيها:fiha منه:mɪnno منها:mɪnha راجل:raɡɪl ست:sɪtt ولد:walad بنت:bɪnt بيت:bet شغل:ʃoɣl يوم:jom سنة:sana ساعة:saʕa الساعة:ɪssaʕa فلوس:fɪlus عربية:ʕarabejja اكل:akl أكل:akl مية:majja قهوة:ʔahwa شاي:ʃaj عيش:ʕeʃ مصر:masr القاهرة:ɪlqahera صاحبي:saħbi صباح:sabaħ الخير:ɪlxer مساء:masaʔ شكرا:ʃokran عفوا:ʕafwan اهلا:ahlan أهلا:ahlan وسهلا:wasahlan سلام:salam ازيك:ɪzzajjak إزيك:ɪzzajjak الحمد:ɪlħamdu لله:lɪllah ان:ɪn شاء:ʃaʔ الله:allɑh والله:wallɑhi
قال:ʔal قالت:ʔalɪt قلت:ʔolt بقول:baʔul عارف:ʕarɪf عارفة:ʕarfa شايف:ʃajɪf رايح:rajɪħ جاي:ɡaj راح:raħ جه:ɡɪh عمل:ʕamal بعمل:baʕmɪl بيعمل:bɪjɪʕmɪl هعمل:haʕmɪl هروح:haruħ ممكن:momkɪn لازم:lazɪm نفسي:nɪfsi تعالى:taʕala خلاص:xalas بعد:baʕd قبل:ʔabl جوه:ɡowwa بره:barra فوق:foʔ تحت:taħt جنب:ɡamb قدام:ʔoddam ورا:wara كبير:kɪbir صغير:soɣajjar جديد:ɡɪdid حلو:ħɪlw حلوة:ħɪlwa وحش:wɪħɪʃ واحد:waħɪd واحدة:waħda اتنين:ɪtnen تلاتة:talata اربعة:arbaʕa خمسة:xamsa ستة:sɪtta سبعة:sabʕa تمانية:tamanja تسعة:tɪsʕa عشرة:ʕaʃara مية:mɪjja الف:alf"""


def hindi(d, sounds, info):
    """A dot below a letter stands for a sound from Persian or English. Where the dictionary has both, the dotted one comes first."""
    dotted = {"ज़": "z", "फ़": "f", "ख़": "x", "ग़": "ɣ", "क़": "q"}
    for w, v in d.answers.items():
        want = [s for a, s in dotted.items() if a in w]
        if want:
            v.sort(key=lambda s: -sum(x in s for x in want))
            d.equal[w] = max(1, sum(all(x in s for x in want) for s in v))


def bengali(d, sounds, info):
    """The larger dictionary wavers between s and ʃ. Where Wiktionary knows the word, it decides."""
    for w, v in d.answers.items():
        better = [s for s in v if "ʃ" in s and tuple("s" if x == "ʃ" else x for x in s) in [tuple("s" if x == "ʃ" else x for x in t) for t in v if "s" in t]]
        if better:
            v.sort(key=lambda s: s not in better)


def korean(d, sounds, info):
    """Every sign is a syllable made of two or three letters, so those that the dictionaries lack can be put together."""
    first = "k k n t t ɾ m p p s s  tɕ tɕ tɕ k t p h".split(" ")
    middle = "a ɛ ja jɛ ʌ e jʌ je o wa wɛ ø jo u wʌ we y ju ɯ ɰi i".split(" ")
    last = " k k k n n n t ɭ k m ɭ ɭ ɭ p ɭ m p p t t ŋ t t k t p t".split(" ")
    known = {c for w in d.answers for c in w}
    for c in dict.fromkeys(c for w in sorted(d.often, key=lambda w: -d.often[w]) for c in w):
        n = ord(c) - 0xAC00
        if 0 <= n < 11172 and c not in known:
            d.extra[c] = sounds.split(first[n // 588] + middle[n // 28 % 21] + last[n % 28])


def ukrainian(d, sounds, info):
    """An apostrophe before я, ю, є, ї keeps their y."""
    d.swap |= {a + b: "й" + b.lower() for a in "'’ʼ`" for b in "яюєїЯЮЄЇ"}


# ---- Urdu, Punjabi: the script leaves out short vowels. Hindi and the Gurmukhi script write them

URDU_KEY = dict(zip("اآعیےئوهہحۂۃھصسثزذضظژطتقکكغگخفپبمنںرڑلدڈٹجچش", "AAAYYYWhhhhhhssszzzzzttkkkggxfpbmnnrRldDTJCS"))


def key(w):
    """What an Urdu spelling says without its vowels, to compare words across scripts."""
    k = "".join(URDU_KEY.get(c, "") for c in w)
    k = re.sub("(?<=.)h$", "A", k) if w[-1:] in "ہۃ" else re.sub("Y$", "I" if w[-1:] == "ی" else "E", k)
    return re.sub(r"(.)\1+", r"\1", k)


def sound_key(raw):
    """The same key from the sounds of a Hindi or Punjabi word."""
    long = {"ɑː": "A", "aː": "A", "äː": "A", "iː": "Y", "eː": "Y", "ɛː": "Y", "æː": "Y", "uː": "W", "oː": "W", "ɔː": "W", "ʋ": "W", "w": "W", "v": "W", "j": "Y"}
    other = {"p": "p", "b": "b", "t": "t", "d": "d", "ʈ": "T", "ɖ": "D", "k": "k", "q": "k", "ɡ": "g", "ɣ": "g", "x": "x", "tʃ": "C", "dʒ": "J", "tɕ": "C", "dʑ": "J", "s": "s", "z": "z", "ʃ": "S", "ʂ": "S", "f": "f", "h": "h", "ɦ": "h", "m": "m", "n": "n", "ɳ": "n", "ŋ": "n", "ɲ": "n", "l": "l", "ɭ": "l", "r": "r", "ɾ": "r", "ɽ": "R"}
    out = ""
    for n, p in enumerate(raw):
        plain = "".join(c for c in unicodedata.normalize("NFD", p) if not unicodedata.combining(c))
        spoken = "h" if "ʰ" in p or "ʱ" in p else ""
        plain = plain.replace("ʰ", "").replace("ʱ", "")
        if plain in long or plain in ("ə", "ɪ", "ʊ", "ɐ"):
            sign = long.get(plain, "")
            out += ("A" if n == 0 and plain not in ("ʋ", "w", "v", "j") and sign != "A" else "") + sign + ("n" if "\u0303" in unicodedata.normalize("NFD", p) else "")
        else:
            out += other.get(plain, "") + spoken
    if out[-1:] == "Y":
        out = out[:-1] + ("I" if raw[-1].startswith("i") else "E")
    return re.sub(r"(.)\1+", r"\1", out)


def urdu(d, sounds, info):
    hindi, often = {}, frequency("wf:hi")
    for line in get(WIKIPRON + "hin_deva_broad.tsv").splitlines():
        w, _, ipa = line.partition("\t")
        k, f = sound_key(ipa.split()), often.get(w, 0)
        if k and (k not in hindi or f > hindi[k][0]):
            hindi[k] = (f, sounds.split(ipa.replace(" ", "")))
    found = {w: hindi[key(w)][1] for w in sorted(d.often, key=lambda w: -d.often[w])[:30000] if w not in d.answers and re.fullmatch("[\u0621-\u06d3]{2,}", w) and hindi.get(key(w), (0,))[0] > 0}
    d.check = {w: hindi[key(w)][1] for w in d.answers if key(w) in hindi}
    d.extra = found
    d.listed = d.found = {w: s for w, s in found.items() if d.often[w] > 5e-6}


GURMUKHI = dict(zip("ਸਹਕਖਗਘਙਚਛਜਝਞਟਠਡਢਣਤਥਦਧਨਪਫਬਭਮਯਰਲਵੜ", "s h k k ɡ k n tʃ tʃ dʒ tʃ n ʈ ʈ ɖ ʈ ɳ t t d t n p p b p m j r l ʋ ɽ".split()))
SHAHMUKHI = dict(zip("ਸਹਕਖਗਘਙਚਛਜਝਞਟਠਡਢਣਤਥਦਧਨਪਫਬਭਮਯਰਲਵੜ", "س ہ ک کھ گ گھ ن چ چھ ج جھ ن ٹ ٹھ ڈ ڈھ ن ت تھ د دھ ن پ پھ ب بھ م ی ر ل و ڑ".split()))
DOTTED = {"ਸ": ("ʃ", "ش"), "ਖ": ("x", "خ"), "ਗ": ("ɣ", "غ"), "ਜ": ("z", "ز"), "ਫ": ("f", "ف"), "ਲ": ("l", "ل")}
SIGNS_PA = {"ਾ": ("ɑ", "ا", "ا"), "ਿ": ("ɪ", "", ""), "ੀ": ("i", "ی", "ی"), "ੁ": ("ʊ", "", ""), "ੂ": ("u", "و", "و"), "ੇ": ("e", "ی", "ے"), "ੈ": ("ɛ", "ی", "ے"), "ੋ": ("o", "و", "و"), "ੌ": ("ɔ", "و", "و")}
ALONE_PA = {"ਅ": ("ə", "ا"), "ਆ": ("ɑ", "آ"), "ਇ": ("ɪ", "ا"), "ਈ": ("i", "ای"), "ਉ": ("ʊ", "ا"), "ਊ": ("u", "او"), "ਏ": ("e", "ای"), "ਐ": ("ɛ", "ای"), "ਓ": ("o", "او"), "ਔ": ("ɔ", "او")}


def gurmukhi(w):
    """A Punjabi word from the script of India: its sounds, and its spelling in the script of Pakistan."""
    said, spelled, i, n = [], "", 0, len(w)
    while i < n:
        c = w[i]
        i += 1
        if c in GURMUKHI:
            s, u = GURMUKHI[c], SHAHMUKHI[c]
            if said and said[-1] == "n" and i > 1 and w[i - 2] in "ਂੰ":
                said[-1] = {"k": "ŋ", "ɡ": "ŋ", "p": "m", "b": "m"}.get(s, "n")
            if i < n and w[i] == "਼":
                s, u = DOTTED.get(c, (s, u))
                i += 1
            if s in ("k", "tʃ", "ʈ", "t", "p") and c in "ਘਝਢਧਭ" and said:
                s = {"k": "ɡ", "tʃ": "dʒ", "ʈ": "ɖ", "t": "d", "p": "b"}[s]
            said.append(s)
            spelled += u
            if i < n and w[i] in SIGNS_PA:
                v, mid, end = SIGNS_PA[w[i]]
                i += 1
                said.append(v)
                spelled += end if i >= n or w[i] in "ਂੰ" and i == n - 1 and end != "ے" else mid
            elif i < n and w[i] == "੍":
                i += 1
            elif i < n:
                said.append("ə")
        elif c in ALONE_PA:
            v, u = ALONE_PA[c]
            said.append(v)
            spelled += u if i == 1 or c == "ਆ" else "ئ" + u[1:]
            if c in "ਏਐ" and i == n:
                spelled = spelled[:-1] + "ے"
        elif c in "ਂੰ":
            said += ["n"] if i < n and w[i] not in "ਸਹਵਰਲ" else []
            spelled += "ں" if i == n else "ن"
        elif c == "ੱ" and i < n and w[i] in GURMUKHI:
            said.append(GURMUKHI[w[i]])
        elif c not in "਼ੑੵ":
            return None
    out = []
    for k, s in enumerate(said):  # a weak vowel between two single consonants, after another vowel, is silent
        vowel = lambda x: x in ("ə", "ɑ", "ɪ", "i", "ʊ", "u", "e", "ɛ", "o", "ɔ")
        if s == "ə" and 1 < k < len(said) - 2 and vowel(said[k + 2]) and not vowel(said[k + 1]) and len(out) > 1 and (vowel(out[-2]) or out[-1] == out[-2] and said[k + 1] in ("ɳ", "n", "d")):
            continue
        out.append(s)
    return "".join(out), spelled


def western_punjabi(d, sounds, info):
    """The small dictionary, common words of Punjabi written in India, and Urdu words that share the letters."""
    words, often = {}, Counter()
    for w, f in sorted(frequency("ul:pa").items(), key=lambda x: -x[1])[:25000]:
        if re.fullmatch("[\u0a01-\u0a75]+", w) and (g := gurmukhi(w)) and g[1]:
            often[g[1]] += f
            words.setdefault(g[1], sounds.split(g[0]))
    d.often = dict(often)
    d.check = {w: words[w] for w in d.answers if w in words}
    more = {w: s for w, s in reversed(list(dictionary("w:urd_arab_broad", sounds))) if w not in d.answers and w not in words and re.fullmatch("[\u0621-\u06d3]+", w)}
    d.extra = {w: s for w, s in (more | words).items() if w not in d.answers and s}
    d.listed = d.found = {w: s for w, s in words.items() if often[w] > 3e-5 and w not in d.answers and s}


def persian(d, sounds, info):
    """The dictionaries mix the speech of Iran, Afghanistan and older times. Only Iran's writes the two a-sounds as æ and ɒ."""
    iran = lambda s: sum(x[0] in "æɒ" for x in s) - 2 * sum(x[0] in "aɑ" for x in s) - sum(x[0] in "ʊɪ" for x in s)
    d.answers = {w: sorted(v, key=lambda s: -iran(s)) for w, v in d.answers.items()}
    d.answers = {w: [s for s in v if iran(s) == iran(v[0])] for w, v in d.answers.items() if iran(v[0]) >= 0}
    d.answers = {w: [s for s in v if s[-1] != "e" or s[:-1] not in v] for w, v in d.answers.items()}  # without the ending that links two words
    d.equal = {w: len(v) for w, v in d.answers.items() if len(v) > 1}


def thai(d, sounds, info):
    """Words that the dictionary lacks are read with tltk, and so are the test texts."""
    import tltk

    def tell(text):
        try:
            return tltk.nlp.th2ipa(text)
        except (KeyError, IndexError):  # a letter that is no longer in use
            return ""

    fine = re.compile("[\u0e01-\u0e4e]+")
    words = [w for w in sorted(d.often, key=lambda w: -d.often[w])[:25000] if fine.fullmatch(w) and len(w) <= 16]
    runs = [run for text, _ in treebank("UD_Thai-PUD", ("test",)) for run in fine.findall(text) if len(run) > 3]
    said = remember("th_tltk", words + runs, tell)
    say = lambda t: sounds.split(re.sub(r"<.*?>|[0-9.~ ]", "", said[t]).replace("ᴐ", "ɔ").replace("c", "tɕ"))
    for w in words:
        if w not in d.answers and (s := say(w)):
            d.answers[w] = [s]
    d.texts = {run: [s] for run in runs if (s := say(run))}
    d.runs = mixed(d, 15000)


# ---- Scripts of India: a consonant carries a vowel of its own, unless a sign says otherwise

OFFSETS = {"ta": 0xB80, "gu": 0xA80, "kn": 0xC80, "te": 0xC00, "mr": 0x900}
LETTERS = dict(zip(range(0x15, 0x3A), "k k ɡ ɡ ŋ tʃ tʃ dʒ dʒ ɲ ʈ ʈ ɖ ɖ ɳ t t d d n n p p b b m j ɾ r l ɭ ɭ ʋ ʃ ʂ s ɦ".split()))
OPEN = {5: "ə", 6: "a", 7: "i", 8: "i", 9: "u", 10: "u", 11: "ru", 13: "e", 14: "e", 15: "e", 16: "ai", 17: "o", 18: "o", 19: "o", 20: "au"}
# the vowel that every consonant carries, whether it can be silent, a nasal sign at the end, whether double letters count, whether two consonants keep a last vowel
INDIAN = {"ta": ("ɐ", False, "", False, False), "gu": ("ə", True, "", True, True), "mr": ("ə", True, "", True, True), "kn": ("ɐ", False, "m", True, False), "te": ("a", False, "m", False, False)}


def indian(w, code):
    """The sounds of every letter by the spelling alone, or None."""
    own, silent, last, double, cluster = INDIAN[code]
    said = []  # consonant, vowel, whether the vowel is the consonant's own, and the places of both letters
    for i, c in enumerate(w):
        o = ord(c) - OFFSETS[code]
        if o in LETTERS:
            said.append(["ɻ" if code == "ta" and o == 0x34 else LETTERS[o], own, True, i, i])
        elif o in OPEN:
            said.append(["", own if o == 5 else OPEN[o], False, i, i])
        elif 0x3E <= o <= 0x4C and said:
            said[-1][1:] = [OPEN.get(o - 0x38, "e"), False, said[-1][3], i]
        elif o == 0x4D and said:
            said[-1][1:3] = ["", False]
        elif o in (1, 2) and said:
            said.append(["~", "", False, i, i])
        elif o == 3 and said:
            said.append(["ɦ", own, True, i, i])
        elif o != 0x3C:
            return None
    if silent and len(said) > 1:
        if said[-1][2] and (said[-2][1] or said[-2][0] == "~" and code != "mr" or not cluster):
            said[-1][1] = ""
        for k in range(len(said) - 2, 0, -1):
            if said[k][2] and said[k][1] and said[k - 1][1] and said[k + 1][1] and said[k + 1][0]:
                said[k][1] = ""
    out = []  # sound, place
    for k, (a, b, _, i, j) in enumerate(said):
        if a == "~":  # a nasal takes the place of the sound that follows
            after = said[k + 1][0] if k + 1 < len(said) else ""
            a = "ŋ" if after in ("k", "ɡ") else "m" if after in ("p", "b") else "ɲ" if after in ("tʃ", "dʒ") and code != "mr" else "n" if after in ("t", "d", "ʈ", "ɖ", "tʃ", "dʒ") else last if not after else ""
        if a and not double and k and not said[k - 1][1] and out and out[-1][0] == a:
            out[-1][0] += "ː"  # a double letter is one long sound
        elif a:
            out.append([a, i])
        out += [[x, j] for x in {"ai": {"mr": ["ə", "i"], "ta": ["ɐ", "ɪ"]}.get(code, ["a", "i"]), "au": ["ə", "u"] if code == "mr" else ["a", "u"], "ru": ["r", "u"]}.get(b, [b] if b else [])]
    for n in range(len(out)):  # what the letters do together
        x, after, before = out[n][0], out[n + 1][0] if n + 1 < len(out) else "", out[n - 1][0] if n else ""
        if x == "dʒ" and after == "ɲ":
            out[n][0], out[n + 1][0] = ("d" if code == "mr" else "ɡ"), ("n" if code in ("gu", "mr") else "ɲ")
        elif code == "mr" and x in ("tʃ", "dʒ") and after not in ("i", "e"):
            out[n][0] = "ts" if x == "tʃ" else "dz"
        elif code == "ta" and x[:2] == "tʃ":  # one letter for three sounds
            out[n][0] = "tɕː" if x[2:] else "tɕ" if before == "ɲ" else "s"
    if code == "ta" and w[-1] == "\u0bc1" and sum(x in "aeiouɐ" for x, _ in out) > 1:
        out[-1][0] = "ɯ"  # a last u is said without rounding the lips
    parts, before = [()] * len(w), ""
    for x, i in out:
        parts[i] += {"rː": ("t", "r"), "lː": ("l", "l")}.get(x, ("d", "r") if x == "r" and before == "n" else (x,)) if code == "ta" else (x,)
        before = x
    return parts


def of_india(d, sounds, info):
    code = info["code"]
    d.parts = {w: p for w in [*d.answers, *sorted(d.often, key=lambda w: -d.often[w])[:20000]] if (p := indian(w, code)) and any(p)}
    d.check = {w: sum(d.parts[w], ()) for w in d.answers if w in d.parts}
    d.extra = {w: sum(p, ()) for w, p in d.parts.items() if w not in d.answers}


def mixed(d, number=12000, size=6):
    """Words in a row, as often as they are used, for languages that write without spaces."""
    pick = random.Random(4)
    words = [w for w in d.answers if d.often.get(w)] or list(d.answers)
    weights = [d.often.get(w) or 1 for w in words]
    return [[(w, d.answers[w][0]) for w in pick.choices(words, weights, k=size)] for _ in range(number)]


def cantonese(d, sounds, info):
    """How often words are used comes from a small treebank, and its sentences are the test."""
    count, sentences = Counter(), treebank("UD_Cantonese-HK", ("test",))
    for _, words in sentences:
        count.update(words)
    d.often = {w: (count[w] + 0.05) / sum(count.values()) for w in d.answers}
    for _, words in sentences:
        if len(words) > 2:
            run = []
            for w in words + ["。"]:
                if w in d.answers:
                    run.append(w)
                else:
                    if len(run) > 1:
                        d.texts["".join(run)] = [sum((d.answers[x][0] for x in run), ())]
                    run = []
    d.runs = mixed(d)
    simplified(d)


def simplified(d):
    """The dictionary has the traditional characters. The short ones of mainland China are read like them."""
    single = {w for w in d.answers if len(w) == 1}
    for line in get(RAW + "BYVoid/OpenCC/master/data/dictionary/STCharacters.txt").splitlines():
        short, _, full = line.partition("\t")
        hit = next((x for x in full.split() if x in single), None)
        if hit and short not in single:
            d.swap[short] = hit


def shanghainese(d, sounds, info):
    d.runs = mixed(d, 6000)
    simplified(d)


def amharic(d, sounds, info):
    """The script names its syllables, so every sign is known."""
    first = {"S": "s", "SZ": "s", "SH": "ʃ", "Q": "k", "QW": "kw", "CH": "tʃ", "NY": "ɲ", "KX": "h", "ZH": "ʒ", "J": "dʒ", "TH": "t", "PH": "p", "TS": "ts", "TZ": "ts", "H": "h", "HH": "h", "X": "h", "XW": "hw", "KW": "kw", "GW": "ɡw", "Y": "j", "C": "tʃ", "G": "ɡ", "GLOTTAL ": "", "PHARYNGEAL ": ""}
    vowels = {"A": "ə", "U": "u", "I": "i", "AA": "a", "EE": "e", "E": "ɨ", "O": "o", "WA": "wa", "WAA": "wa"}
    signs = {}
    for c in map(chr, range(0x1200, 0x1358)):
        name = unicodedata.name(c, "").replace("ETHIOPIC SYLLABLE ", "")
        plain = name in ("WA", "WAA")  # the letter w itself, not a w after another consonant
        if m := re.fullmatch(r"(GLOTTAL |PHARYNGEAL |[^AEIOU]*?)(WAA|WA|AA|EE|A|U|I|E|O)", name[1:] if plain else name):
            open_ = m[1] in ("H", "HH", "X", "GLOTTAL ", "PHARYNGEAL ") and m[2] == "A"
            signs[c] = (sounds.split("w" if plain else first.get(m[1], m[1].lower())), sounds.split("a" if open_ else vowels[m[2]]))

    strength = lambda a: next((n for n, group in enumerate(("mnɲ", "lɾr", "jw"), 2) if a[-1][0] in group), 1)

    def say(w):
        """The script doesn't show where the weak vowel is silent. It is said where consonants would pile up otherwise."""
        parts = [list(signs[c]) for c in w]
        weak = [v == ("ɨ",) and bool(a) for a, v in parts]
        end = len(w)
        while end:
            if not weak[end - 1]:
                end -= 1
                continue
            start = end
            while start and weak[start - 1]:
                start -= 1
            row, last, bare = list(range(start, end)), end == len(w), start == 0 or not parts[start - 1][1]
            silent, loud = set(), lambda k: strength(parts[row[k]][0])
            open_ = False
            while row:  # from the right. What closes a syllable is silent, what opens one keeps its vowel
                if open_:
                    row.pop()
                    open_ = False
                    continue
                close = len(row) > bare if last else len(row) % 2 == (0 if bare else 1) or len(row) == 2 and not bare and loud(1) > loud(0)
                if last and len(row) > 1 + bare and loud(-2) >= loud(-1) and not loud(-2) == loud(-1) == 2:
                    silent.add(row.pop())  # two can close the end of a word, as in rd or st
                if close:
                    silent.add(row.pop())
                    open_ = True
                else:
                    row.pop()
                last = False
            for i in silent:
                parts[i][1] = ()
            end = start
        return [a + v for a, v in parts]

    fine = lambda w: w and set(w) <= set(signs)
    d.check = {w: sum(say(w), ()) for w in d.answers if fine(w)}
    d.extra = {w: sum(say(w), ()) for w in [w for w in sorted(d.often, key=lambda w: -d.often[w]) if fine(w)][:15000] + list(signs) if w not in d.answers}


PIDGIN = """abeg:abɛɡ abi:abi am:am at:at au:aʊ awa:awa belle:bɛlɛ beta:bɛta bin:bin body:bɔdi chop:tʃɔp comot:kɔmɔt con:kɔn dat:dat de:de dem:dɛm den:dɛn dey:de di:di dia:dia dis:dis don:dɔn e:i enta:ɛnta eva:ɛva everi:ɛvri evribodi:ɛvribɔdi fit:fit fo:fɔ for:fɔ get:ɡɛt go:ɡo gofment:ɡɔfmɛnt gud:ɡud haus:haʊs hin:hin im:im inside:insaɪd join:dʒɔɪn kontri:kɔntri kpele:pɛlɛ law:lɔ like:laɪk ma:ma make:mek mata:mata mek:mek moni:mɔni na:na naija:naɪdʒa no:no nobodi:nobɔdi oda:ɔda odas:ɔdas ogbonge:ɔɡbɔŋɡe oga:ɔɡa one:wɔn oyinbo:ojinbo palava:palava person:pɛsin pesin:pɛsin pikin:pikin pipol:pipɔl rait:raɪt sabi:sabi say:se sef:sɛf seh:se sey:se sha:ʃa shebi:ʃebi shey:ʃe sidon:sidɔn sote:sote sotey:sote tey:te tin:tin tins:tins todey:tude tok:tɔk una:una unda:ɔnda vex:vɛks wahala:wahala waka:waka wan:wɔn wen:wɛn wetin:wɛtin wey:we wia:wia with:wit wit:wit wok:wɔk wuman:wuman yan:jan yarn:jan yanga:janɡa"""


def pidgin(d, sounds, info):
    """There is no dictionary of Nigerian Pidgin. Words from English are read as in English, its own words are on this list."""
    d.listed = {w: sounds.split(s) for w, s in (x.split(":") for x in PIDGIN.split())}
    d.answers |= {w: [s] for w, s in d.listed.items()}
    d.measured = False


EXTRA = {"hi": hindi, "bn": bengali, "uk": ukrainian, "ko": korean, "ta": of_india, "arz": egyptian, "ur": urdu, "pnb": western_punjabi, "fa": persian, "am": amharic, "pcm": pidgin, "th": thai, "gu": of_india, "kn": of_india, "te": of_india, "mr": of_india, "yue": cantonese, "wuu": shanghainese}

# ---- Number words for languages that CLDR doesn't cover


def hausa(n):
    small = "sifili ɗaya biyu uku huɗu biyar shida bakwai takwas tara goma".split()
    tens = "ashirin talatin arba'in hamsin sittin saba'in tamanin casa'in".split()
    if n <= 10:
        return small[n]
    if n < 20:
        return "goma sha " + small[n - 10]
    if n < 100:
        return tens[n // 10 - 2] + (" da " + small[n % 10] if n % 10 else "")
    for value, word in ((10**9, "biliyan"), (10**6, "miliyan"), (1000, "dubu"), (100, "ɗari")):
        if n >= value:
            c, r = divmod(n, value)
            return word + (" " + hausa(c) if c > 1 else "") + (" da " + hausa(r) if r else "")


def javanese_number(n):
    small = "nol siji loro telu papat lima enem pitu wolu sanga sepuluh sewelas rolas telulas patbelas limalas nembelas pitulas wolulas sangalas".split()
    head = {1: "se", 2: "rong ", 3: "telung ", 4: "patang ", 5: "limang ", 6: "nem ", 7: "pitung ", 8: "wolung ", 9: "sangang "}
    if n < 20:
        return small[n]
    if n < 30:
        return "rong puluh" if n == 20 else "selawe" if n == 25 else ["", "se", "ro", "telu", "pat", "", "nem", "pitu", "wolu", "sanga"][n - 20] + "likur"
    if n < 100:
        t = {5: "seket", 6: "sewidak"}.get(n // 10, head[n // 10] + "puluh")
        return t + (" " + small[n % 10] if n % 10 else "")
    for value, word in ((10**9, "milyar"), (10**6, "yuta"), (1000, "ewu"), (100, "atus")):
        if n >= value:
            c, r = divmod(n, value)
            front = ("s" + word if word in ("ewu", "atus") else "sak " + word) if c == 1 else (head[c] if c in head else javanese_number(c) + " ") + word
            return front + (" " + javanese_number(r) if r else "")


NUMBERS = {"ha": (hausa, "digo"), "jv": (javanese_number, "koma")}


def keep(path, result, note):
    """Adds a result to benchmark.json, with the earlier ones as its history."""
    all_ = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    before = all_.get(result["code"], {})
    history = before.get("history", [])
    history.append({k: result[k] for k in ("everyday", "new", "kb") if k in result} | {"date": str(date.today())} | ({"note": note} if note else {}))
    all_[result["code"]] = {k: v for k, v in result.items() if k != "seconds"} | {"history": history}
    path.write_text(json.dumps(all_, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
