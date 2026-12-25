"""Writes the benchmark table into languages/readme.md, from languages/benchmark.json."""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
from table import LANGUAGES


def main():
    all_, rows = json.loads((ROOT / "languages/benchmark.json").read_text(encoding="utf-8")), []
    show = lambda v: "" if v is None else f"{v:.1f}%"
    for code, info in LANGUAGES.items():
        r = all_[code]
        first = next((h for h in r["history"] if "everyday" in h or "new" in h), {})
        size = "built in" if code == "en" else f"[{r['kb']:.0f} KB]({code}.lang)" if r["kb"] >= 10 else f"[{r['kb']:.1f} KB]({code}.lang)"
        rows.append(f"| {info['name']} | {info['own']} | `{code}` | {size} | {show(r.get('everyday'))} | {show(r.get('new'))} | {show(r.get('other'))} | {show(first.get('everyday', first.get('new')))} |")
    path = ROOT / "languages/readme.md"
    text = path.read_text(encoding="utf-8")
    text = re.sub(r"(<!-- table -->\n).*?(<!-- end -->)", lambda m: m[1] + "\n".join(["| Language | | Code | File | Everyday text | New words | Second opinion | First round |", "|---|---|---|---|---|---|---|---|", *rows]) + "\n" + m[2], text, flags=re.S)
    path.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
