"""Compares the language files with eSpeak NG, a program that has no part in making them.

    pip install phonemizer-fork espeakng-loader
    python tools/languages/second_opinion.py            all languages
    python tools/languages/second_opinion.py -v de fr   only these, with the words that differ most

Both read the Universal Declaration of Human Rights. The score is how much the lips would do something visibly different,
in per cent: closing, touching the teeth, rounding, spreading, opening. It goes into languages/benchmark.json as "other"."""

import argparse
import html
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(Path(__file__).parent), str(ROOT / "players/python")]
import learn
import sources
from mascaron_player import Reader

SOUNDS = learn.Sounds(json.loads((ROOT / "spec/behaviour.json").read_text(encoding="utf-8"))["ipa"])
# language: name of its text, name of its voice. Missing: no voice, or a voice that can't read the usual spelling (ar, ja) or is unusable (th)
VOICES = {"en": ("eng", "en-us"), "zh": ("cmn_hans", "cmn"), "hi": ("hin", "hi"), "es": ("spa", "es-419"), "fr": ("fra", "fr-fr"), "bn": ("ben", "bn"), "pt": ("por_BR", "pt-br"), "id": ("ind", "id"), "ur": ("urd", "ur"), "ru": ("rus", "ru"), "de": ("deu_1996", "de"), "mr": ("mar", "mr"), "vi": ("vie", "vi"), "te": ("tel", "te"), "sw": ("swh", "sw"), "tr": ("tur", "tr"), "ta": ("tam", "ta"), "yue": ("yue", "yue"), "fa": ("pes_1", "fa"), "ko": ("kor", "ko"), "am": ("amh", "am"), "it": ("ita", "it"), "gu": ("guj", "gu"), "kn": ("kan", "kn"), "ro": ("ron_2006", "ro"), "pl": ("pol", "pl"), "uk": ("ukr", "uk"), "nl": ("nld", "nl"), "el": ("ell_monotonic", "el"), "cs": ("ces", "cs"), "hu": ("hun", "hu"), "sv": ("swe", "sv")}  # fmt: skip
# where eSpeak NG writes the same sound with another letter
WRITES = {"fa": {"ɑ": "ɒ", "a": "æ"}, "hu": {"ɑ": "ɒ"}, "pt": {"y": "i"}, "ru": {"y": "ɨ"}, "uk": {"o": "ɔ", "β": "ʋ"}, "vi": {"ɜ": "", "y": "ɯ"}, "ur": {"a(?![ːɪ])": "ə", "ɟ": "dʒ", "c": "tʃ"}, "ko": {"(?<=[ptkʃɕ])h": ""}, "zh": {"ɜ": "", "(?<=[ptksʃɕ])h": ""}, "yue": {"ɜ": "", "(?<=[ptksʃɕ])h": ""}} | {c: {"ɟ": "dʒ", "c": "tʃ", "ɹ": "ɾ"} for c in ("hi", "bn", "mr", "te", "ta", "gu", "kn")}  # fmt: skip
LIPS = {21: "closed", 18: "teeth", 3: "round", 7: "round", 8: "round", 5: "half round", 13: "half round", 16: "forward", 1: "open", 2: "open", 4: "open", 6: "spread", 9: "open round", 10: "round spread", 11: "open spread"}


def lips(ipa):
    """What the lips do, one movement after another. Sounds made inside the mouth don't count."""
    out = []
    for s in SOUNDS.shapes(SOUNDS.split(re.sub("[ .,ˈ]", "", ipa))):
        for move in {9: ("open", "round"), 10: ("round", "spread"), 11: ("open", "spread")}.get(s, (LIPS[s],) if s in LIPS else ()):
            if not out or out[-1] != move:
                out.append(move)
    return tuple(out)


def espeak(voice, lines):
    import espeakng_loader
    from phonemizer.backend import EspeakBackend
    from phonemizer.backend.espeak.wrapper import EspeakWrapper

    EspeakWrapper.set_library(espeakng_loader.get_library_path())
    if hasattr(EspeakWrapper, "set_data_path"):
        EspeakWrapper.set_data_path(espeakng_loader.get_data_path())
    return EspeakBackend(voice, language_switch="remove-flags", with_stress=False, preserve_punctuation=False).phonemize(lines, strip=True)


def compare(code, show=False):
    name, voice = VOICES[code]
    page = sources.get(sources.RAW + f"wooorm/udhr/main/declaration/{name}.html", f"udhr_{name}.html")
    text = [html.unescape(re.sub("<[^>]+>", " ", p)) for p in re.findall(r"<p[^>]*>(.*?)</p>", page, re.S)]
    lines = [s.strip() for p in text for s in re.split(r"[^\w\s\u0300-\u036f\u0900-\u0dff'’‌-]+", p) if len(s.strip()) > 1 and not re.search(r"\d", s)]
    lines = list(dict.fromkeys(re.sub(r"\s+", " ", s) for s in lines))
    reader = Reader({"reading": {"en": json.loads((ROOT / "src/mascaron/data/english.json").read_text(encoding="utf-8"))}})
    if code != "en":
        reader.learn((ROOT / f"languages/{code}.lang").read_bytes())
    bad, total, worst = 0, 0, Counter()
    for line, said in zip(lines, espeak(voice, lines)):
        said = re.sub(r"[0-9.`\"_|-]", "", said)
        for a, b in WRITES.get(code, {}).items():
            said = re.sub(a, b, said)
        ours, theirs = reader.ipa(line, code), lips(said)
        bad, total = bad + learn.distance(lips(ours), theirs), total + len(theirs)
        if show and len(line.split()) == len(said.split()) == len(ours.split()):
            for w, a, b in zip(line.split(), ours.split(), said.split()):
                if lips(a) != lips(b):
                    worst[f"{w}: {a} ≠ {b}"] += 1
    if show:
        print("\n".join(f"  {n} x {w}" for w, n in worst.most_common(25)))
    return round(100 * bad / total, 1)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("codes", nargs="*")
    p.add_argument("-v", action="store_true", help="show words that differ")
    a = p.parse_args()
    path = ROOT / "languages/benchmark.json"
    all_ = json.loads(path.read_text(encoding="utf-8"))
    for code in a.codes or VOICES:
        all_[code]["other"] = all_[code]["history"][-1]["other"] = compare(code, a.v)
        print(code, all_[code]["other"], flush=True)
    path.write_text(json.dumps(all_, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
