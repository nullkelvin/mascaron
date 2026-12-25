"""Join the web player, the speech reader and a face's data: into one JavaScript file, or into the page that --open shows."""

import json
import re
from html import escape
from pathlib import Path

RUNTIME = Path(__file__).parent / "runtime"
ENGLISH = Path(__file__).parent / "data" / "english.json"


def _read(name):
    return (RUNTIME / name).read_text(encoding="utf-8")


def _speech():
    english = json.dumps(json.loads(ENGLISH.read_text(encoding="utf-8")), separators=(",", ":"))  # letters beyond ASCII become \u...
    return f"{_read('speech.js').rstrip()}\n".replace("new Language(ENGLISH)", f"new Language({english})")


def _plain(source):
    """Escape non-ASCII characters in code (not in comments), so the file works on pages without a charset."""
    out, comment = [], False
    for line in source.split("\n"):
        if line.lstrip().startswith("/*"):
            comment = True
        if comment or line.lstrip().startswith("//") or line.isascii():
            comment = comment and "*/" not in line
            out.append(line)
            continue
        cut = line.find(" // ")
        code, note = (line, "") if cut < 0 else (line[:cut], line[cut:])
        plain = "".join(c if ord(c) < 128 else "".join(f"\\u{u:04x}" for u in memoryview(c.encode("utf-16-le")).cast("H")) for c in code)
        if not note and code.lstrip().startswith(("put(", "{ id:")):
            note = "  // " + " ".join(re.findall(r"(?:put\(|ipa: )'([^']*)'", code))
        out.append(plain + note)
    return "\n".join(out)


def _data(value, wide=36):
    if isinstance(value, dict):
        return "{\n" + ",\n".join(f"{json.dumps(k)}: {_data(v)}" for k, v in value.items()) + "\n}"
    if isinstance(value, list):
        return "[" + ",\n".join(",".join(map(str, value[i : i + wide])) for i in range(0, len(value), wide)) + "]"
    return json.dumps(value)


def javascript(data):
    code = _plain(_read("face.template.js").replace("/*SPEECH*/", _speech()))
    return code.replace("/*NAME*/", json.dumps(data["name"])).replace("/*DATA*/", _data(data))


def preview(data, mode):
    """The page that shows a face, on a ground its skin stands out from."""
    r, g, b = (sorted(data["colors"][c::3])[int(data["count"] * 0.7)] for c in range(3))
    ground = "#0f2224" if 0.3 * r + 0.59 * g + 0.11 * b > 95 else "#030708"  # brows and pupils show the ground, so it has to be darker than the skin
    page = _read("preview.html").replace("{{TITLE}}", escape(data["name"]) + " - Mascaron").replace("{{OPTIONS}}", json.dumps({"mode": mode}))
    page = page.replace("{{GROUND}}", ground).replace("{{MODE}}", mode)
    if mode != "mono":
        page = page.replace('data-m="mono" aria-pressed="true"', 'data-m="mono" aria-pressed="false"').replace(f'data-m="{mode}" aria-pressed="false"', f'data-m="{mode}" aria-pressed="true"')
    return page.replace("{{FACE}}", javascript(data).replace("</script", "<\\/script"))
