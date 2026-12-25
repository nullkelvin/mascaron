"""Boil ICT-FaceKit down to the shapes the maker needs: library.npz, next to this file.

You only need this to change the library itself:
    git clone --depth 1 https://github.com/USC-ICT/ICT-FaceKit.git
    pip install mediapipe==0.10.21 scipy
    python maker/tools/library/extract.py ICT-FaceKit reference-landmarks.npy
    python maker/tools/pack_library.py
    maker/build.sh

The reference landmarks (478 x 3, from MediaPipe, near-neutral front view) are used once, to decide which
library vertices each of the 468 face landmarks corresponds to.

landmark-offsets.npy holds where MediaPipe typically places each landmark relative to that spot. It was measured on
12 rendered library heads with known geometry, and lowers the fitting error on real photos by about a quarter.
"""

import json
import re
import sys
from pathlib import Path

import mediapipe as mp
import numpy as np
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

OUT = Path(__file__).resolve().parent / "library.npz"
FACE = 9409  # the first vertices of the library are the face skin
IDENTITIES = 50
SHAPES = """jawOpen mouthClose mouthFunnel mouthPucker mouthRollLower mouthShrugLower mouthShrugUpper
mouthSmile_L mouthSmile_R mouthUpperUp_L mouthUpperUp_R mouthLowerDown_L mouthLowerDown_R mouthFrown_L mouthFrown_R
mouthStretch_L mouthStretch_R eyeBlink_L eyeBlink_R eyeSquint_L eyeSquint_R cheekSquint_L cheekSquint_R eyeWide_L eyeWide_R
browInnerUp_L browInnerUp_R browOuterUp_L browOuterUp_R browDown_L browDown_R noseSneer_L noseSneer_R
mouthDimple_L mouthDimple_R mouthLeft mouthRight cheekPuff_L cheekPuff_R
eyeLookUp_L eyeLookUp_R eyeLookDown_L eyeLookDown_R""".split()
# The 68 classic landmarks, as MediaPipe indices (jaw, brows, nose, eyes, mouth).
CLASSIC = [162, 234, 93, 58, 172, 136, 149, 148, 152, 377, 378, 365, 397, 288, 323, 454, 389, 71, 63, 105, 66, 107, 336, 296, 334, 293, 301,
           168, 197, 5, 4, 75, 97, 2, 326, 305, 33, 160, 158, 133, 153, 144, 362, 385, 387, 263, 373, 380,
           61, 39, 37, 0, 267, 269, 291, 405, 314, 17, 84, 181, 78, 82, 13, 312, 308, 317, 14, 87]  # fmt: skip
LIP_LOWER = [95, 88, 178, 87, 14, 317, 402, 318, 324, 96, 89, 179, 86, 15, 316, 403, 319, 325, 77, 90, 180, 85, 16, 315, 404, 320, 307, 146, 91, 181, 84, 17, 314, 405, 321, 375]
LIP_UPPER = [191, 80, 81, 82, 13, 312, 311, 310, 415, 183, 42, 41, 38, 12, 268, 271, 272, 407, 184, 74, 73, 72, 11, 302, 303, 304, 408, 185, 40, 39, 37, 0, 267, 269, 270, 409]
LIDS = {"R": ([246, 161, 160, 159, 158, 157, 173], [7, 163, 144, 145, 153, 154, 155]), "L": ([466, 388, 387, 386, 385, 384, 398], [249, 390, 373, 374, 380, 381, 382])}
EYEBALLS = {"R": (23021, 24590), "L": (21451, 23020)}  # the person's right and left
UPPER_TEETH = [(17416, 17606), (17607, 17729), (17730, 17894), (17895, 17990), (17991, 18066), (18067, 18142), (18143, 18218), (18219, 18294), (18295, 18390), (18391, 18555), (18556, 18678), (18679, 18869)]


def vertices(path):
    return np.array([[float(x) for x in line.split()[1:4]] for line in open(path) if line.startswith("v ")])


def _ball(v):
    """Centre and radius of the sphere through a set of points."""
    x = np.linalg.lstsq(np.c_[2 * v, np.ones(len(v))], (v**2).sum(1), rcond=None)[0]
    return [*x[:3], float(np.sqrt(x[3] + (x[:3] ** 2).sum()))]


def similarity(src, dst):
    a, b = src.mean(0), dst.mean(0)
    u, s, vt = np.linalg.svd((dst - b).T @ (src - a))
    d = np.diag([1, 1, np.linalg.det(u @ vt)])
    r = u @ d @ vt
    scale = (s * np.diag(d)).sum() / ((src - a) ** 2).sum()
    return scale, r, b - scale * r @ a


def main(kit, reference):
    kit = Path(kit)
    model = kit / "FaceXModel"
    neutral = vertices(model / "generic_neutral_mesh.obj")
    quads = [[int(t.split("/")[0]) - 1 for t in line.split()[1:]] for line in open(model / "generic_neutral_mesh.obj") if line.startswith("f ")]
    quads = np.array([q if len(q) == 4 else q + [q[-1]] for q in quads])
    shapes = {n: vertices(model / f"{n}.obj") - neutral for n in SHAPES}
    classic = json.load(open(model / "vertex_indices.json"))["idx_to_landmark_verts"]

    # 1. Which library vertices sit under each landmark?  Lay the library head over the reference face.
    L = np.load(reference).astype(float)
    k = 2000 / (L[152, 1] - L[10, 1])
    cage = np.c_[(L[:468, 0] - L[:468, 0].mean()) * k, -(L[:468, 1] - (L[10, 1] + L[152, 1]) / 2) * k, -(L[:468, 2]) * k]
    src, dst = neutral[classic], cage[CLASSIC]
    inner = np.arange(17, 68)
    s, r, t = similarity(src[inner], dst[inner])
    laid = s * neutral[:FACE] @ r.T + t
    use = np.r_[17:68, 1:16:2]
    lm = s * src @ r.T + t
    laid += RBFInterpolator(lm[use] / 1000, (dst - lm)[use], kernel="linear", smoothing=np.r_[np.full(51, 2e-3), np.full(8, 0.3)])(laid / 1000)
    moved = lambda n: s * shapes[n][:FACE] @ r.T
    near = lambda c, rad: np.linalg.norm((laid - c) * [1, 1, 0.6], axis=1) < rad
    index, weight = np.zeros((468, 5), int), np.zeros((468, 5))

    def pick(ids, allowed):
        cand = np.nonzero(allowed)[0]
        d, i = cKDTree(laid[cand] * [1, 1, 0.7]).query(cage[ids] * [1, 1, 0.7], k=5)
        w = 1 / (d + 4) ** 2
        index[ids], weight[ids] = cand[i], w / w.sum(1, keepdims=True)

    pick(np.arange(468), np.ones(FACE, bool))
    jaw = -moved("jawOpen")[:, 1]  # lips: the lower one follows the jaw, the upper one does not
    mouth = near(cage[[13, 14]].mean(0), 420)
    pick(LIP_LOWER, mouth & (jaw > 0.45 * jaw[mouth].max()))
    pick(LIP_UPPER, mouth & (jaw < 0.2 * jaw[mouth].max()))
    for side, (up, lo) in LIDS.items():  # lids: the upper one does the blinking
        b = -moved(f"eyeBlink_{side}")[:, 1]
        eye = near(cage[up + lo].mean(0), 230)
        pick(up, eye & (b > 0.55 * b[eye].max()))
        pick(lo, eye & (b < 0.12 * b[eye].max()))
    at = lambda v: (v[index] * weight[..., None]).sum(1)

    # 2. Teeth: evenly spread dots on the outer side of each crown, plus a strip of gum.
    table = (kit / "README.md").read_text()
    lower = [(int(a), int(b)) for a, b in re.findall(r"lower (?:left|right)\s*\|\s*\[(\d+):(\d+)\]", table)][3:13]
    unit = 1 / s  # library units per face unit
    middle = neutral[classic][[60, 61, 62, 63, 64]].mean(0)[0]
    rng = np.random.default_rng(3)
    teeth = []
    for upper, groups in ((True, UPPER_TEETH), (False, lower)):
        for lo, hi in groups:
            q = quads[(quads >= lo).all(1) & (quads <= hi).all(1)]
            tri = neutral[np.r_[q[:, [0, 1, 2]], q[:, [0, 2, 3]]]]
            n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
            area = np.linalg.norm(n, axis=1)
            ok = area > 1e-9
            tri, n, area = tri[ok], n[ok] / area[ok, None], area[ok]
            c = rng.choice(len(tri), 2500, p=area / area.sum())
            uv = rng.random((2500, 2))
            flip = uv.sum(1) > 1
            uv[flip] = 1 - uv[flip]
            p = (tri[c] * np.c_[1 - uv.sum(1), uv][..., None]).sum(1)
            n = n[c]
            y = p[:, 1]
            depth = (y - y.min() if upper else y.max() - y) / unit  # from the biting edge
            crown_h, gum_h = (118, 70) if upper else (109, 55)
            outside = (n[:, 2] > 0.15) & (n[:, 0] * (p[:, 0] - middle) + n[:, 2] * (p[:, 2] - 2.5) > 0)
            crown, gum = outside & (depth < crown_h), outside & (depth >= crown_h) & (depth < crown_h + gum_h) & (rng.random(2500) < 0.75)
            mid, half = neutral[lo : hi + 1, 0].mean(), np.ptp(neutral[lo : hi + 1, 0]) / 2
            for mask, is_gum in ((crown, False), (gum, True)):
                kept = []
                for a in np.nonzero(mask)[0]:
                    if not kept or np.min(np.linalg.norm(p[kept] - p[a], axis=1)) > 14 * unit:
                        kept.append(a)
                if not kept:
                    continue
                if is_gum:
                    col = np.array([150, 74, 74]) * np.clip(0.35 + 0.65 * n[kept, 2:], 0.3, 1)
                else:
                    shade = (0.8 + 0.2 * n[kept, 2]) * (1 - 0.35 * np.clip(np.abs(p[kept, 0] - mid) / half, 0, 1) ** 3)
                    col = np.array([236, 234, 226]) * (shade * (1 if upper else 0.84))[:, None]
                teeth.append(np.c_[p[kept], n[kept], col, np.full(len(kept), upper), np.full(len(kept), is_gum)])
    teeth = np.concatenate(teeth).astype(np.float32)
    ends = [lower[0][0], lower[-1][0], lower[len(lower) // 2][0]]

    # 3. The landmark mesh itself.
    fm = mp.solutions.face_mesh
    edges = set(fm.FACEMESH_TESSELATION)
    touch = {}
    for a, b in edges:
        touch.setdefault(a, set()).add(b)
        touch.setdefault(b, set()).add(a)
    tris = sorted({tuple(sorted((a, b, c))) for a, b in edges for c in touch[a] & touch[b]})
    nxt = dict(fm.FACEMESH_FACE_OVAL)
    oval = [10]
    while nxt[oval[-1]] != 10:
        oval.append(nxt[oval[-1]])

    np.savez_compressed(
        OUT,
        neutral=at(neutral).astype(np.float32),
        offsets=np.load(Path(__file__).parent / "landmark-offsets.npy"),
        identities=np.stack([at(vertices(model / f"identity{i:03d}.obj") - neutral) for i in range(IDENTITIES)]).astype(np.float32),
        shape_names=np.array(SHAPES),
        shapes=np.stack([at(shapes[n]) for n in SHAPES]).astype(np.float32),
        teeth=teeth,
        teeth_edges=np.array([teeth[(teeth[:, 9] == 1) & (np.abs(teeth[:, 0]) < 0.8), 1].min(), teeth[(teeth[:, 9] == 0) & (np.abs(teeth[:, 0]) < 0.8), 1].max()]),
        eyeballs=np.array([_ball(neutral[a : b + 1]) for a, b in EYEBALLS.values()]),
        jaw_points=neutral[ends],
        jaw_moves=shapes["jawOpen"][ends],
        lip_middle=neutral[classic][[60, 61, 62, 63, 64]].mean(0),
        mouth_width=np.ptp(neutral[classic][[48, 54], 0]),
        triangles=np.array(tris, np.int16),
        oval=np.array(oval, np.int16),
    )
    print("wrote", OUT, f"{OUT.stat().st_size / 1e6:.2f} MB,", len(teeth), "teeth dots, scale", round(s, 2))


if __name__ == "__main__":
    main(*sys.argv[1:])
