"""Photo in, face out. The work itself is done by data/mascaron_maker.wasm, which is built from maker/core."""

import io
import os
import struct
import threading
from dataclasses import dataclass, field
from pathlib import Path

WASM = Path(__file__).parent / "data" / "mascaron_maker.wasm"
_lock, _ready = threading.Lock(), []


class PhotoError(Exception):
    """The photo can't be turned into a face; the message says why. `can_force`: whether `force=True` would make one anyway."""

    def __init__(self, message, can_force=False):
        super().__init__(message)
        self.can_force = can_force


@dataclass
class Face:
    """A finished face."""

    masc: bytes = field(repr=False)  #: The .masc file
    dots: int = 0  #: How many dots there are
    height: int = 0  #: Height of the face in the photo, in pixels. 300 or more looks best
    changes: list = field(default_factory=list)  #: What was done to the photo, such as "took out the smile"
    notes: list = field(default_factory=list)  #: What could be better, for whoever chose the photo

    def save(self, path):
        """Write the .masc file."""
        Path(path).write_bytes(self.masc)


def make(photo, *, name=None, face=1, eyes=None, nose=0, dots=14000, keep_hair=False, keep_expression=False, force=False):
    """Turn a photo into a `Face`. Takes a few seconds. The same photo and options always give the same bytes.

    photo            path or bytes of a JPEG, PNG or WebP file, or of an iPhone photo (HEIC)
    name             name of the face; the file's name if there is none
    face             which face, if the photo has several; 1 is the biggest
    eyes             blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5; as in the photo if there is none
    nose             size of the nose in small steps from -6 to 6
    dots             roughly how many visible dots, from 4,000 to 60,000
    keep_hair        don't paint skin over hair that falls on the face
    keep_expression  keep the photo's expression as the resting face
    force            go on even if the photo doesn't look suitable
    """
    if isinstance(photo, (str, os.PathLike)):
        name = name or Path(photo).stem
        try:
            photo = Path(photo).read_bytes()
        except FileNotFoundError:
            raise PhotoError(f"There is no file at {photo}") from None
        except OSError as e:
            raise PhotoError(f"Can't read {photo} ({e.strerror})") from None
    photo = _known(bytes(photo))
    return _run(photo, 0, 0, name=name, face=face, eyes=eyes, nose=nose, dots=dots, keep_hair=keep_hair, keep_expression=keep_expression, force=force)


def make_from_pixels(rgba, width, height, **options):
    """The same for pixels: 4 bytes each (red, green, blue, alpha), row by row, upright and in sRGB. Options as for `make`."""
    return _run(bytes(rgba), int(width), int(height), **options)


def _known(photo):
    """The maker reads JPEG, PNG and WebP. Everything else that Pillow can open becomes a PNG first."""
    if photo[:3] == b"\xff\xd8\xff" or photo[:8] == b"\x89PNG\r\n\x1a\n" or photo[:4] + photo[8:12] == b"RIFFWEBP":
        return photo
    try:
        from PIL import Image, ImageOps

        if photo[4:8] == b"ftyp":
            import pillow_heif

            pillow_heif.register_heif_opener()
        im = ImageOps.exif_transpose(Image.open(io.BytesIO(photo)))
        out = io.BytesIO()
        im.convert("RGBA" if im.mode in ("RGBA", "LA", "PA", "P") else "RGB").save(out, "PNG", compress_level=1, icc_profile=im.info.get("icc_profile"))
        return out.getvalue()
    except Exception:
        return photo  # the maker says what is wrong with it


def _maker():
    """The machine and the translated maker, once per process. wasmtime keeps the translation on disk for the next time."""
    with _lock:
        if not _ready:
            import wasmtime

            config = wasmtime.Config()
            try:
                config.cache = True
            except Exception:
                pass  # no place for it: the next start takes a moment longer
            engine = wasmtime.Engine(config)
            _ready.extend((wasmtime, engine, wasmtime.Module.from_file(engine, str(WASM))))
        return _ready


def _run(photo, width, height, **options):
    if width < 0 or height < 0 or (width == 0) != (height == 0) or width and len(photo) != width * height * 4:
        raise ValueError("Pixels need width x height x 4 bytes")
    lines = {k: int(v) if isinstance(v, bool) else str(v).replace("\r", " ").replace("\n", " ") for k, v in options.items() if v is not None}
    lines = "".join(f"{k}={v}\n" for k, v in lines.items()).encode()
    wasmtime, engine, module = _maker()
    store = wasmtime.Store(engine)
    maker = wasmtime.Instance(store, module, []).exports(store)
    memory = maker["memory"]

    def put(content):
        at = maker["mascaron_room"](store, len(content)) & 0xFFFFFFFF
        memory.write(store, content, at)
        return at

    try:
        answer = maker["mascaron_make"](store, put(photo), len(photo), width, height, put(lines), len(lines)) & 0xFFFFFFFF
    except (wasmtime.Trap, wasmtime.WasmtimeError):
        raise PhotoError("The maker couldn't work with this photo, or ran out of memory.") from None
    get = lambda first, size: bytes(memory.read(store, first, first + size))
    ok, size, text = struct.unpack("<3I", get(answer, 12))
    said = [line.split("=", 1) for line in get(answer + 12 + size, text).decode().splitlines()]
    one = dict(said)
    if not ok:
        raise PhotoError(one.get("trouble", "Something went wrong"), one.get("force") == "1")
    return Face(get(answer + 12, size), int(one["dots"]), int(one["height"]), [v for k, v in said if k == "change"], [v for k, v in said if k == "note"])
