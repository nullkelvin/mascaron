"""Run with:  uv run --no-project --with-requirements requirements.txt --with pytest --with scipy python -m pytest tests"""

import re
import sys
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from urllib.parse import urlparse
from urllib.request import url2pathname

import numpy as np
import pytest
from PIL import Image, ImageDraw, ImageFilter
from scipy.interpolate import RBFInterpolator, RegularGridInterpolator

import mascaron
from mascaron import PhotoError, cli, make, make_from_pixels, masc, pack

ROOT = Path(__file__).parents[1]
PHOTO = ROOT / "tests" / "head.jpg"  # a computer-made head, nobody's portrait
EXPECTED = (ROOT / "maker" / "test" / "expected.txt").read_text().splitlines()
# Where some landmarks are in that picture
PLACES = {54: (274, 283), 21: (259, 319), 162: (253, 356), 147: (280, 512), 205: (334, 505), 376: (616, 513), 425: (558, 505), 187: (300, 521), 411: (594, 522),
          61: (380, 577), 291: (518, 575), 33: (319, 382), 263: (583, 385)}  # fmt: skip
EYE_R_UP, EYE_R_LOW = [246, 161, 160, 159, 158, 157, 173], [7, 163, 144, 145, 153, 154, 155]
EYE_L_UP, EYE_L_LOW = [466, 388, 387, 386, 385, 384, 398], [249, 390, 373, 374, 380, 381, 382]
LIP_UP, LIP_LOW = [191, 80, 81, 82, 13, 312, 311, 310, 415], [95, 88, 178, 87, 14, 317, 402, 318, 324]


def made(photo, folder=None, **options):
    """The maker's report and the face as numbers. `photo`: a path, or a picture."""
    if isinstance(photo, Image.Image):
        photo.save(folder / "photo.png")
        photo = folder / "photo.png"
    f = make(photo, **{"name": "test", **options})
    return f, masc.read(f.masc)


def rows(values, n=3):
    return np.array(values, float).reshape(-1, n)


@pytest.fixture(scope="module")
def face():
    return made(PHOTO)[1]


def posed(face, **weights):
    p, shapes = rows(face["rig"]["points"]), face["rig"]["shapes"]
    for name, w in weights.items():
        for n in [name] if name in shapes else [name + "L", name + "R"]:
            s = np.array(shapes[n], int).reshape(-1, 4)
            p[s[:, 0]] += s[:, 1:] * w
    return p


def test_the_same_faces_as_every_other_maker():
    same = lambda name, f: f"{name} {sha256(f.masc).hexdigest()}" in EXPECTED
    with ThreadPoolExecutor() as several:  # two at once don't disturb each other
        plain = several.submit(make, PHOTO.read_bytes())
        options = several.submit(make, PHOTO, name="Ana", eyes="green", nose=-3, dots=8000, keep_hair=True, keep_expression=True)
    assert same("plain", make(PHOTO, name="face")) and same("plain", plain.result()) and same("options", options.result())
    pixels = (ROOT / "maker" / "test" / "head.rgba").read_bytes()
    with pytest.raises(PhotoError, match="pixels tall") as e:
        make_from_pixels(pixels, 100, 100)
    assert e.value.can_force
    forced = make_from_pixels(pixels, 100, 100, force=True)
    assert len(forced.notes) == 1 and same("pixels", forced)


def test_png_and_webp_give_the_same_face(tmp_path):
    for name in "a.png", "a.webp":
        Image.open(PHOTO).save(tmp_path / name, lossless=True)
    png, webp = (make(tmp_path / name, name="face").masc for name in ("a.png", "a.webp"))
    assert png == webp


def test_size_and_place_do_not_matter_much(face, tmp_path):
    page = Image.new("RGB", (1400, 1000), (120, 130, 125))
    page.paste(Image.open(PHOTO).resize((800, 800), Image.LANCZOS).rotate(8, Image.BICUBIC, fillcolor=(120, 130, 125)), (500, 150))
    a, b = (rows(f["rig"]["points"])[:468] for f in (face, made(page, tmp_path, force=True)[1]))
    assert np.abs(a - b)[:, :2].mean() < 30  # of 2000


def test_an_iphone_photo(tmp_path):
    import pillow_heif

    pillow_heif.register_heif_opener()
    Image.open(PHOTO).save(tmp_path / "photo.heic", quality=95)
    assert abs(make(tmp_path / "photo.heic").height - make(PHOTO).height) < 3


def test_from_the_front_the_face_matches_the_photo(face):
    cam = float(re.search(r"float cam = ([\d.]+)", pack.javascript(face)).group(1)) * 1000
    p = rows(face["rig"]["points"])[list(PLACES)]
    seen, photo = p[:, :2] * (cam / (cam - p[:, 2:])), np.array(list(PLACES.values()), float) * [1, -1]
    seen, photo = seen - seen.mean(0), photo - photo.mean(0)
    seen *= (seen * photo).sum() / (seen**2).sum()
    assert np.linalg.norm(seen - photo, axis=1).max() < 12  # pixels, of a face 471 pixels tall


def test_eyes_close(face):
    p = posed(face, blinkL=1, blinkR=1)
    for up, low in ((EYE_R_UP, EYE_R_LOW), (EYE_L_UP, EYE_L_LOW)):
        assert np.abs(p[up, 1] - p[low, 1]).max() <= 3


@pytest.mark.parametrize("jaw", [0, 0.4, 1])
def test_lips_meet_for_p_b_m(face, jaw):
    p = posed(face, lipsShut=1, jawOpen=jaw, mouthClose=jaw)
    assert np.abs(p[LIP_UP, 1] - p[LIP_LOW, 1]).max() <= 8


def test_hair_on_the_face_becomes_skin(face, tmp_path):
    hairy, rng = Image.open(PHOTO).convert("RGB"), np.random.default_rng(1)
    draw = ImageDraw.Draw(hairy)
    for i in range(92):  # a lock of hair, many strands of brown, over one temple
        x, tone = 199 + i, rng.uniform(0.4, 1.5)
        draw.line([(x + 10, 185), (x + 4, 277), (x, 361), (x - 21, 425)], tuple(int(v * tone) for v in (75, 45, 30)), 2)
    (bare, clean), (_, kept) = made(hairy, tmp_path), made(hairy, tmp_path, keep_hair=True)
    assert any("skin over hair" in c for c in bare.changes)
    # the dots of the skin by their place, to compare the three
    def tones(f):
        n = f["rig"]["groups"]["skin"][1]
        at, colour, grid = rows(f["positions"])[:n, :2], rows(f["colors"])[:n], {}
        for x, y, c in zip(at[:, 0] // 60, at[:, 1] // 60, colour.mean(1)):
            grid.setdefault((x, y), []).append(c)
        return {k: np.mean(v) for k, v in grid.items() if len(v) > 5}

    plain, clean, kept = tones(face), tones(clean), tones(kept)
    both = plain.keys() & clean.keys() & kept.keys()
    lock = [k for k in both if abs(kept[k] - plain[k]) > 25]
    off = lambda f, where: np.mean([abs(f[k] - plain[k]) for k in where])
    assert len(lock) > 10 and off(clean, lock) < 0.35 * off(kept, lock)
    assert off(clean, [k for k in both if k[0] > 2]) < 4  # and hardly anything changed on the other side


def test_cheek_hollows(face, tmp_path):
    def deeper(cheeks, *light):
        shade = Image.new("L", (900, 900))
        for a, b in cheeks:  # a soft band from below the cheekbone towards the mouth
            ImageDraw.Draw(shade).line([PLACES[a], PLACES[b]], 255, 21)
        shade = np.asarray(shade.filter(ImageFilter.GaussianBlur(10)), float)[..., None] / 255
        photo = np.asarray(Image.open(PHOTO).convert("RGB")) * (1 - shade * (1 - np.array(light)))
        p, q = (rows(f["rig"]["points"])[[187, 411], 2] for f in (made(Image.fromarray(photo.astype(np.uint8)), tmp_path)[1], face))
        return q - p

    both, right = [(147, 205), (376, 425)], [(147, 205)]
    assert deeper(both, 0.8, 0.8, 0.8).min() > 12  # darker on both sides: a hollow
    assert np.abs(deeper(right, 0.8, 0.8, 0.8)).max() < 8  # on one side only: a shadow
    assert np.abs(deeper(both, 1.0, 0.75, 0.75)).max() < 8  # redder, not darker: blush


@pytest.mark.parametrize("yaw", [-14, 14])
def test_a_turned_head_is_completed(face, tmp_path, yaw):
    points, a = rows(face["rig"]["points"])[:468], np.radians(yaw)
    p, where = points[list(PLACES), :2], np.array(list(PLACES.values())) * [1, -1]  # from the face to the picture
    k = ((p - p.mean(0)) * (where - where.mean(0))).sum() / ((p - p.mean(0)) ** 2).sum()
    points = np.c_[(points[:, :2] - p.mean(0)) * k + where.mean(0), points[:, 2] * k] * [1, -1, 1]
    mid = [points[:, 0].mean(), 0, 20 * k]
    turned = (points - mid) @ np.array([[np.cos(a), 0, -np.sin(a)], [0, 1, 0], [np.sin(a), 0, np.cos(a)]]).T + mid
    coarse, fine = np.arange(0, 910, 10.0), np.stack(np.meshgrid(np.arange(900.0), np.arange(900.0), indexing="ij"), -1)  # y, x
    back = RBFInterpolator(turned[:, 1::-1], points[:, 1::-1], smoothing=20)(np.stack(np.meshgrid(coarse, coarse, indexing="ij"), -1).reshape(-1, 2)).reshape(91, 91, 2)
    back = RegularGridInterpolator((coarse, coarse), back)(fine).clip(0, 899)
    turned = RegularGridInterpolator((np.arange(900), np.arange(900)), np.asarray(Image.open(PHOTO).convert("RGB"), float))(back)
    done, f = made(Image.fromarray(turned.astype(np.uint8)), tmp_path, force=True)
    assert any("to face forward" in c for c in done.changes)
    p, q = (rows(v["rig"]["points"])[:468] for v in (f, face))
    sides = [np.ptp(p[[4, i], 0]) for i in (234, 454)]  # from the tip of the nose to each ear
    assert min(sides) > 0.93 * max(sides)
    assert np.abs(p - q)[:, :2].mean() < 60  # of 2000: the same person as from the front
    skin = rows(f["colors"])[: f["rig"]["groups"]["skin"][1]]
    assert np.percentile(skin.max(1), 0.5) > 25  # skin all the way round, nothing dark from behind the face


def test_data_fits_together(face):
    rig, n = face["rig"], face["count"]
    assert len(face["positions"]) == len(face["colors"]) == len(face["normals"]) == len(rig["bind"]) == 3 * n == 3 * len(face["sizes"])
    assert sum(size for _, size in rig["groups"].values()) == n
    bind = rows(rig["bind"])
    assert bind[:, 0].max() < len(rig["triangles"]) // 3 and max(rig["triangles"]) < len(rig["points"]) // 3
    assert bind[:, 1:].min() >= -40 and 0 <= min(face["colors"]) and max(face["colors"]) <= 255


def test_options_change_only_what_they_should(face):
    blue = made(PHOTO, eyes="blue")[1]
    assert blue["positions"] == face["positions"]
    luma = lambda f: rows(f["colors"]) @ [0.3, 0.59, 0.11]
    assert np.abs(luma(blue) - luma(face)).max() < 12
    p, q = (rows(f["rig"]["points"]) for f in (face, made(PHOTO, nose=-3)[1]))
    assert np.ptp(q[[98, 327], 0]) < 0.9 * np.ptp(p[[98, 327], 0]) and np.abs(p[[33, 263, 61, 291]] - q[[33, 263, 61, 291]]).max() < 12


def test_one_side_moves_alone(face):
    rest, right = posed(face), 61  # mouth corners: 61 is the person's right, 291 the left
    for shape, (moves, stays) in {"smileR": (right, 291), "smileL": (291, right), "browOuterR": (105, 334), "browOuterL": (334, 105)}.items():
        d = np.linalg.norm(posed(face, **{shape: 1}) - rest, axis=1)
        assert d[moves] > 25 and d[stays] < 0.2 * d[moves], shape


def test_eyeballs(face):
    pos = rows(face["positions"])
    for side in "RL":
        first, n = face["rig"]["groups"]["eye" + side]
        eye = face["rig"]["eyes"][side]
        x, y, r = eye["ball"]
        assert np.linalg.norm(pos[first : first + n, :2] - [x, y], axis=1).max() <= r * 1.03  # every dot sits on the ball
        assert 0 <= eye["under"] < n and all(0 <= i < n for i in eye["shadow"])


def test_the_white_of_the_eye_is_white(tmp_path):
    im = np.asarray(Image.open(PHOTO).convert("RGB")).astype(float)
    f = made(Image.fromarray((im * [0.95, 0.6, 0.25]).astype(np.uint8)), tmp_path)[1]  # the same head by candlelight
    pos, col = rows(f["positions"]), rows(f["colors"])
    skin = col[: f["rig"]["groups"]["skin"][1]]
    assert np.median(skin[:, 2] / skin[:, 0]) < 0.45  # the skin keeps the light
    for side in "RL":
        first, n = f["rig"]["groups"]["eye" + side]
        x, y, r = f["rig"]["eyes"][side]["ball"]
        away = np.linalg.norm(pos[first : first + n, :2] - [x, y], axis=1) / r
        white = col[first : first + n][(away > 0.45) & (away < 0.65)]
        assert np.median(white.max(1)) > 180 and np.median(white.min(1) / white.max(1)) > 0.85


def test_every_expression_uses_real_shapes(face):
    js = pack.javascript(face)
    code = js[js.index("const EXPRESSIONS = {") : js.index("const NAMES =")]
    shapes = set(face["rig"]["shapes"])
    known = shapes | {n[:-1] for n in shapes if n[-1] in "LR"} | {"head", "look"}
    names = set(re.findall(r"\b([a-z][A-Za-z]+): (?!hump|ramp)[-\d(]", code)) | set(re.findall(r"[{,]\s+([a-z][A-Za-z]+):", code))
    expressions = set(re.findall(r"^    (\w+)(?:\(t\)|:) \{", code, re.M)) | {"neutral"}
    assert names - expressions <= known, names - expressions - known
    habits = js[js.index("const HABITS = [") : js.index("function createIdle(random)")]
    names = set(re.findall(r"\b([a-z][A-Za-z]+): [\d.]", habits)) | {n + "L" for n in re.findall(r"\['(\w+)' \+ s\]", habits)} | {"mouthLeft", "mouthRight"}
    assert len(names) > 10 and names <= known, names - known


def test_every_dot_animation_is_drawn(face):
    js = pack.javascript(face)
    listed = re.findall(r"(\w+): \['(enter|exit|fun)', [\d.]+\]", js[js.index("const MOVES = {") : js.index("const MOVE_NAMES =")])
    drawn = re.findall(r"\$\{is\('(\w+)'\)\}", js)
    assert sorted(n for n, _ in listed) == sorted(drawn) and len(set(drawn)) == len(drawn) >= 20


def test_photos_that_do_not_work(tmp_path):
    with pytest.raises(PhotoError, match="No face"):
        made(Image.new("RGB", (400, 400), (90, 120, 90)), tmp_path)
    with pytest.raises(PhotoError, match="not a JPEG"):
        make(b"nothing")
    with pytest.raises(PhotoError, match="no file"):
        make(tmp_path / "nothing.jpg")
    with pytest.raises(PhotoError, match="eye colour"):
        make(PHOTO, eyes="plaid")
    with pytest.raises(ValueError):
        make_from_pixels(b"1234", 2, 2)


def test_the_file_is_plain_ascii_outside_comments(face):
    js = pack.javascript(face)
    code = [line.split("  // ")[0].split("   // ")[0] for line in js[js.index("*/") :].split("\n") if not line.lstrip().startswith("//")]
    assert all(line.isascii() for line in code), [line for line in code if not line.isascii()][:3]


def test_masc_file_in_a_player():
    data = make(PHOTO, name="Ana").masc
    assert masc.read(masc.renew(data)) == masc.read(data) and len(data) < 400_000
    sys.path.insert(0, str(ROOT / "players" / "python"))
    from mascaron_player import Player, read

    f, mine = read(data), masc.read(data)
    assert np.abs(f.positions * 1000 - rows(mine["positions"])).max() < 0.1 and np.abs(f.colors * 255 - rows(mine["colors"])).max() < 0.1
    p = Player(f, seed=1)
    p.express("laugh")
    for _ in range(30):
        p.step(1 / 60)
    assert (p.paint(120, 120)[..., 3] > 0).mean() > 0.3


def test_the_command(tmp_path, capsys, monkeypatch):
    shown = []
    monkeypatch.setattr(cli.webbrowser, "open", shown.append)
    monkeypatch.chdir(tmp_path)
    files = lambda: sorted(p.name for p in tmp_path.iterdir())
    assert cli.main([str(PHOTO)]) == 0 and files() == ["head.masc"] and not shown  # one file, nothing else
    assert "dots from a face 471 pixels tall" in capsys.readouterr().out
    assert masc.read(Path("head.masc").read_bytes())["name"] == "head"

    assert cli.main([str(PHOTO), "-o", "faces/ana", "--mode", "photo", "--open", "--js"]) == 0
    assert files() == ["faces", "head.masc"] and sorted(p.name for p in Path("faces").iterdir()) == ["ana.js", "ana.masc"]
    page = Path(url2pathname(urlparse(shown.pop()).path)).read_text(encoding="utf-8")
    assert "{{" not in page and page.count("</script>") == 2 and pack.javascript(masc.read(Path("faces/ana.masc").read_bytes()))[-200:] in page

    assert cli.main(["head.masc"]) == 0 and len(shown) == 1 and files() == ["faces", "head.masc"]  # a face is shown
    Path("bad.masc").write_bytes(b"nothing")
    assert cli.main(["bad.masc"]) == 1 and "damaged" in capsys.readouterr().err
    Image.open(PHOTO).resize((100, 100)).save("small.png")
    assert cli.main(["small.png"]) == 1 and "--force" in capsys.readouterr().err


def test_the_version():
    assert f'version = "{mascaron.__version__}"' in (ROOT / "pyproject.toml").read_text()
