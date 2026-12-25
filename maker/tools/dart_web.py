"""Write the maker for Dart on the web: the JavaScript maker and its WebAssembly file as one Dart file.

    python maker/tools/dart_web.py"""

import struct
import zlib
from pathlib import Path

HERE = Path(__file__).parents[1]
code = (HERE / "js" / "mascaron-maker.js").read_text(encoding="utf-8")
assert "'''" not in code
pack = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
packed = pack.compress((HERE.parent / "src" / "mascaron" / "data" / "mascaron_maker.wasm").read_bytes()) + pack.flush()
letters = "".join(chr(c) for c in range(35, 127) if chr(c) not in "\\?")[:85]
text = "".join("".join(letters[v // 85**k % 85] for k in range(5)) for v in struct.unpack(f"<{(len(packed) + 3) // 4}I", packed + bytes(-len(packed) % 4)))
parts = "".join(f'  r"{text[i : i + 15000]}",\n' for i in range(0, len(text), 15000))
out = HERE / "dart" / "lib" / "src" / "web_maker.dart"
out.write_text(f"// Made by maker/tools/dart_web.py from the JavaScript maker: don't change it here.\n// dart format off\n\nconst code = r'''\n{code}''';\n\nconst size = {len(packed)};\n\nconst parts = [\n{parts}];\n", encoding="utf-8")
print(f"dart: {out.relative_to(HERE)}, {out.stat().st_size} bytes")
