"""Run with:  ./mascaron --version && .venv/bin/python -m pip install pytest && .venv/bin/python -m pytest"""

import re
import sys
from pathlib import Path

import cv2
import numpy as np
import pytest
from PIL import Image
from scipy.interpolate import RBFInterpolator

from mascaron import PhotoError, masc, pack
from mascaron.build import Options, make
from mascaron.cheeks import find_cheeks
from mascaron.front import face_front
from mascaron.landmarks import EYE_L_LOW, EYE_L_UP, EYE_R_LOW, EYE_R_UP, LIP_LOW, LIP_UP, library
from mascaron.outline import follow_jaw
from mascaron.photo import find_faces, find_landmarks, load, standardise
from mascaron.rig import CAMERA
from mascaron.skin import clean, disc, polygon
from mascaron.surface import Surface

PHOTO = Path(__file__).parent / "head.jpg"  # a computer-made head, nobody's portrait


@pytest.fixture(scope="module")
def face():
    return make(PHOTO, Options(name="test"))[0]


def posed(face, **weights):
    p, shapes = np.array(face["rig"]["points"], float).reshape(-1, 3), face["rig"]["shapes"]
    for name, w in weights.items():
        for n in [name] if name in shapes else [name + "L", name + "R"]:
            s = np.array(shapes[n]).reshape(-1, 4)
            p[s[:, 0]] += s[:, 1:] * w
    return p


def test_same_photo_same_file(face):
    assert pack.javascript(make(PHOTO, Options(name="test"))[0]) == pack.javascript(face)


def test_size_and_place_do_not_matter_much(face, tmp_path):
    im = Image.open(PHOTO).convert("RGB")
    page = Image.new("RGB", (1400, 1000), (120, 130, 125))
    page.paste(im.resize((800, 800 * im.height // im.width), Image.LANCZOS).rotate(8, Image.BICUBIC, fillcolor=(120, 130, 125)), (500, 150))
    page.save(tmp_path / "moved.png")
    a, b = (np.array(f["rig"]["points"]).reshape(-1, 3)[:468] for f in (face, make(tmp_path / "moved.png", Options(force=True))[0]))
    assert np.abs(a - b)[:, :2].mean() < 30  # of 2000


def test_eyes_close(face):
    p = posed(face, blinkL=1, blinkR=1)
    for up, low in ((EYE_R_UP, EYE_R_LOW), (EYE_L_UP, EYE_L_LOW)):
        assert np.abs(p[up, 1] - p[low, 1]).max() <= 3


@pytest.mark.parametrize("jaw", [0, 0.4, 1])
def test_lips_meet_for_p_b_m(face, jaw):
    p = posed(face, lipsShut=1, jawOpen=jaw, mouthClose=jaw)
    assert np.abs(p[LIP_UP, 1] - p[LIP_LOW, 1]).max() <= 8


def test_hair_on_the_face_becomes_skin():
    img = load(PHOTO)
    colours, inside, points, _ = standardise(img, find_landmarks(img, find_faces(img)[0]))
    mask = cv2.erode(polygon(colours.shape[:2], points[library()["oval"], :2]), disc(1.5))
    bare, share = clean(colours, inside, points, mask)
    assert share < 0.01 and np.abs(bare.astype(int) - colours)[mask > 0].mean() < 1  # this head has none
    # hang a lock of hair, many strands of brown, over one temple
    hairy, rng = colours.copy(), np.random.default_rng(1)
    x, y = points[[54, 21, 162], :2].mean(0) * 4
    for i in range(130):
        at, tone = x - 90 + i, rng.uniform(0.4, 1.5)
        strand = np.array([[at + 14, y - 190], [at + 6, y - 60], [at, y + 60], [at - 30, y + 150]]).round().astype(np.int32)
        cv2.polylines(hairy, [strand], False, tuple(float(v) * tone for v in (30, 45, 75)), 2, cv2.LINE_AA)
    lock = (np.abs(hairy.astype(int) - colours).max(2) > 12) & (mask > 0)
    done, share = clean(hairy, inside, points, mask)
    off = lambda c: np.abs(c.astype(int) - colours).mean(2)
    assert lock.sum() > 5000 and share > 0.02
    assert off(done)[lock].mean() < 0.25 * off(hairy)[lock].mean()
    far = (mask > 0) & (cv2.dilate(lock.astype(np.uint8), disc(12)) == 0)
    assert off(done)[far].mean() < 1  # and nothing else changed
    assert np.array_equal(done, clean(hairy, inside, points, mask)[0])


@pytest.fixture(scope="module")
def canvas():
    img = load(PHOTO)
    return standardise(img, find_landmarks(img, find_faces(img)[0]))[:3]


def test_the_jaw_is_found_again(canvas):
    colours, inside, points = canvas
    oval = library()["oval"]
    cut = colours.copy()  # the same face in front of a plain wall, so that the true jaw line is known
    cut[polygon(cut.shape[:2], points[oval, :2]) == 0] = (150, 120, 90)
    cut = cv2.GaussianBlur(cut, (0, 0), 1.5)
    middle = points[[61, 291], :2].mean(0)
    jaw = [i for i in oval if points[i, 1] > middle[1] - 5]
    for push in (-4.0, 0.0, 1.5):  # a jaw line found too narrow, just right, and too wide
        wrong = points.copy()
        out = wrong[jaw, :2] - middle
        wrong[jaw, :2] += out / np.linalg.norm(out, axis=1, keepdims=True) * push
        again, _ = follow_jaw(cut, inside, wrong)
        off = [abs(cv2.pointPolygonTest(points[oval, :2].astype(np.float32), (float(x), float(y)), True)) for x, y in again[jaw, :2]]
        assert np.mean(off) < 0.5 and max(off) < 1.2, push
        still = LIP_UP + LIP_LOW + EYE_R_UP + EYE_L_UP
        assert np.array_equal(again[still], wrong[still])


def test_from_the_front_the_face_matches_the_photo(canvas, face):
    assert float(re.search(r"float cam = ([\d.]+)", pack.javascript(face)).group(1)) * 1000 == CAMERA
    points, _ = follow_jaw(*canvas)
    p, oval = np.array(face["rig"]["points"], float).reshape(-1, 3)[:468], library()["oval"]
    seen = p[:, :2] * (CAMERA / (CAMERA - p[:, 2:]))
    shape = lambda q: q[oval, :2] / np.ptp(q[oval, 1])
    a, b = shape(seen), shape(points) * [1, -1]
    assert np.linalg.norm((a - a.mean(0)) - (b - b.mean(0)), axis=1).max() < 0.02


def test_cheek_hollows(canvas):
    colours, _, points = canvas
    p = points[:, :2]
    mask = cv2.erode(polygon(colours.shape[:2], points[library()["oval"], :2]), disc(1.5))
    surface = lambda c: Surface(c, points, 0, find_cheeks(c, points, mask)[0])
    plain = surface(colours)

    def painted(cheeks, blue=1.0, green=1.0, red=1.0):
        shade = np.zeros(colours.shape[:2], np.float32)
        for a, b in cheeks:  # a soft band from below the cheekbone towards the mouth
            cv2.line(shade, *[tuple(int(v) for v in q * 4) for q in (p[a], p[b])], 1.0, 30)
        shade = cv2.GaussianBlur(shade, (0, 0), 14)[..., None]
        return surface(np.clip(colours * (1 - shade * (1 - np.float32([blue, green, red]))), 0, 255).astype(np.uint8))

    both, right = [(147, 205), (376, 425)], [(147, 205)]
    deeper = lambda s: [float(s.at(s.Z, *p[i]) - plain.at(plain.Z, *p[i])) for i in (187, 411)]
    assert min(deeper(painted(both, 0.8, 0.8, 0.8))) > 1.5  # darker on both sides: a hollow, 1.5 mm or more
    assert max(np.abs(deeper(painted(right, 0.8, 0.8, 0.8)))) < 0.7  # on one side only: a shadow
    assert max(np.abs(deeper(painted(both, 0.75, 0.75, 1.0)))) < 0.7  # redder, not darker: blush


def test_a_face_from_the_front_stays_as_it_is(canvas):
    colours, _, points = canvas
    none = np.zeros(colours.shape[:2], np.float32)
    same = face_front(colours, points, none, np.full(none.shape, 255, np.uint8))
    assert same[0] is colours and same[1] is points and same[2] is none and same[3] == 0


@pytest.mark.parametrize("yaw", [-14, 14])
def test_a_turned_head_is_completed(canvas, face, tmp_path, yaw):
    colours, _, points = canvas
    a, mid = np.radians(yaw), np.array([points[:468, 0].mean(), 0, 20])
    turned = (points - mid) @ np.array([[np.cos(a), 0, -np.sin(a)], [0, 1, 0], [np.sin(a), 0, np.cos(a)]]).T + mid
    gx, gy = np.meshgrid(np.arange(0, 1040, 8) / 4, np.arange(0, 960, 8) / 4)
    back = RBFInterpolator(turned[:468, :2], points[:468, :2], smoothing=5)(np.c_[gx.ravel(), gy.ravel()]).reshape(*gx.shape, 2).astype(np.float32)
    back = cv2.resize(back, (1040, 960)) * 4
    cv2.imwrite(str(tmp_path / "turned.png"), cv2.remap(colours, back[..., 0], back[..., 1], cv2.INTER_LINEAR))
    done, report = make(tmp_path / "turned.png", Options(name="test", force=True))
    assert np.sign(report["angles"][0]) == np.sign(yaw) and 0.05 < report["completed"] < 0.5
    p, q = (np.array(f["rig"]["points"], float).reshape(-1, 3)[:468] for f in (done, face))
    sides = [np.ptp(p[[4, i], 0]) for i in (234, 454)]  # from the tip of the nose to each ear
    assert min(sides) > 0.93 * max(sides)
    assert np.abs(p - q)[:, :2].mean() < 45  # of 2000: the same person as from the front
    dots, skin = done["rig"]["groups"]["skin"], np.array(done["colors"]).reshape(-1, 3)
    assert np.percentile(skin[: dots[1]].max(1), 0.5) > 25  # skin all the way round, nothing dark from behind the face


def test_data_fits_together(face):
    rig, n = face["rig"], face["count"]
    assert len(face["positions"]) == len(face["colors"]) == len(face["normals"]) == len(rig["bind"]) == 3 * n == 3 * len(face["sizes"])
    assert sum(size for _, size in rig["groups"].values()) == n
    bind = np.array(rig["bind"]).reshape(-1, 3)
    assert bind[:, 0].max() < len(rig["triangles"]) // 3 and max(rig["triangles"]) < len(rig["points"]) // 3
    assert bind[:, 1:].min() >= -40 and 0 <= min(face["colors"]) and max(face["colors"]) <= 255


def test_options_change_only_what_they_should(face):
    blue = make(PHOTO, Options(name="test", eyes="blue"))[0]
    assert blue["positions"] == face["positions"]
    luma = lambda f: np.array(f["colors"]).reshape(-1, 3) @ [0.3, 0.59, 0.11]
    assert np.abs(luma(blue) - luma(face)).max() < 12
    small = make(PHOTO, Options(name="test", nose=-3))[0]
    p, q = (np.array(f["rig"]["points"]).reshape(-1, 3) for f in (face, small))
    assert np.ptp(q[[98, 327], 0]) < 0.9 * np.ptp(p[[98, 327], 0]) and np.abs(p[[33, 263, 61, 291]] - q[[33, 263, 61, 291]]).max() < 12


def test_one_side_moves_alone(face):
    rest, right = posed(face), 61  # mouth corners: 61 is the person's right, 291 the left
    for shape, (moves, stays) in {"smileR": (right, 291), "smileL": (291, right), "browOuterR": (105, 334), "browOuterL": (334, 105)}.items():
        d = np.linalg.norm(posed(face, **{shape: 1}) - rest, axis=1)
        assert d[moves] > 25 and d[stays] < 0.2 * d[moves], shape


def test_eyeballs(face):
    pos = np.array(face["positions"], float).reshape(-1, 3)
    for side in "RL":
        first, n = face["rig"]["groups"]["eye" + side]
        eye = face["rig"]["eyes"][side]
        x, y, r = eye["ball"]
        d = pos[first : first + n, :2] - [x, y]
        assert np.linalg.norm(d, axis=1).max() <= r * 1.03  # every dot sits on the ball
        assert 0 <= eye["under"] < n and all(0 <= i < n for i in eye["shadow"])


def test_the_white_of_the_eye_is_white(tmp_path):
    im = np.asarray(Image.open(PHOTO).convert("RGB")).astype(float)
    Image.fromarray((im * [0.95, 0.6, 0.25]).astype(np.uint8)).save(tmp_path / "candle.png")  # the same head by candlelight
    f = make(tmp_path / "candle.png", Options(name="test"))[0]
    pos, col = (np.array(f[k], float).reshape(-1, 3) for k in ("positions", "colors"))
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


def test_no_face(tmp_path):
    Image.new("RGB", (400, 400), (90, 120, 90)).save(tmp_path / "plain.png")
    with pytest.raises(PhotoError, match="No face"):
        make(tmp_path / "plain.png")


def test_the_file_is_plain_ascii_outside_comments(face):
    js = pack.javascript(face)
    code = [line.split("  // ")[0].split("   // ")[0] for line in js[js.index("*/") :].split("\n") if not line.lstrip().startswith("//")]
    assert all(line.isascii() for line in code), [line for line in code if not line.isascii()][:3]


def test_masc_file_holds_the_same_face(face):
    data = masc.write(face)
    assert data == masc.write(face) == masc.renew(data) and len(data) < 400_000
    sys.path.insert(0, str(Path(__file__).parents[1] / "players" / "python"))
    from mascaron_player import Player, read

    f = read(data)
    rows = lambda v, n: sorted(map(tuple, np.asarray(v).reshape(-1, n).round().astype(int).tolist()))
    assert rows(np.c_[f.positions * 1000, f.colors * 255], 6) == rows(np.c_[np.reshape(face["positions"], (-1, 3)), np.reshape(face["colors"], (-1, 3))], 6)
    p = Player(f, seed=1)
    p.express("laugh")
    for _ in range(30):
        p.step(1 / 60)
    assert (p.paint(120, 120)[..., 3] > 0).mean() > 0.3
