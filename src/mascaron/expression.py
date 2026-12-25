"""Work out which way the face looks and which expression it wears, by fitting the library's head to it."""

from dataclasses import dataclass, field

import numpy as np
from scipy.optimize import lsq_linear

from .landmarks import library, smoothstep

# Shapes the fit may use. Blinking is left out on purpose: narrow eyes are usually just how the eyes are.
FITTED = [n for n in ("jawOpen mouthFunnel mouthPucker mouthSmile_L mouthSmile_R mouthUpperUp_L mouthUpperUp_R mouthLowerDown_L mouthLowerDown_R "
                      "mouthFrown_L mouthFrown_R mouthStretch_L mouthStretch_R eyeSquint_L eyeSquint_R cheekSquint_L cheekSquint_R eyeWide_L eyeWide_R "
                      "browInnerUp_L browInnerUp_R browOuterUp_L browOuterUp_R browDown_L browDown_R noseSneer_L noseSneer_R").split()]  # fmt: skip


@dataclass
class Pose:
    scale: float
    turn: np.ndarray  # 3x3
    weights: dict = field(default_factory=dict)  # shape -> how much of it the photo shows

    @property
    def angles(self):
        """(yaw, pitch, roll) in degrees. Yaw > 0: looks to the right of the picture."""
        r = self.turn
        return tuple(np.degrees([np.arctan2(r[0, 2], r[2, 2]), np.arctan2(-r[1, 2], np.hypot(r[0, 2], r[2, 2])), np.arctan2(r[1, 0], r[1, 1])]))


def fit(points):
    """points: 468 x 3, x right, y up, z toward the viewer, face about 2000 tall."""
    lib = library()
    names = list(lib["shape_names"])
    basis = np.concatenate([lib["identities"], lib["shapes"][[names.index(n) for n in FITTED]]]).astype(float)
    neutral = (lib["neutral"] + lib["offsets"]).astype(float)
    ids = len(lib["identities"])
    # The outline slides over the skin as a head turns, and depth from one photo is rough: trust both less.
    trust = np.ones(468)
    trust[lib["oval"]] = 0.25
    w3 = np.sqrt(trust)[:, None] * [1.0, 1.0, 0.45]
    lam = np.r_[np.full(ids, 0.55), np.full(len(FITTED), 0.45)]
    lo, hi = np.r_[np.full(ids, -3.0), np.zeros(len(FITTED))], np.r_[np.full(ids, 3.0), np.full(len(FITTED), 1.0)]
    x = np.zeros(len(basis))
    tw = trust / trust.sum()
    for _ in range(14):
        model = neutral + np.tensordot(x, basis, 1)
        a, b = tw @ model, tw @ points
        flat = np.array([1, 1, 0.6])  # noisy depth should not tilt the head
        u, d, vt = np.linalg.svd(((points - b) * tw[:, None] * flat).T @ (model - a))
        fix = np.diag([1, 1, np.linalg.det(u @ vt)])
        r = u @ fix @ vt
        turned = (model - a) @ r.T
        s = (tw[:, None] * flat * (points - b) * turned).sum() / (tw[:, None] * flat * turned**2).sum()
        t = b - s * r @ a
        # everything in library units, seen in the photo's frame
        want = ((points - t) / s - neutral @ r.T) * w3
        columns = (basis @ r.T) * w3
        A = np.vstack([columns.reshape(len(basis), -1).T, np.diag(lam)])
        x = lsq_linear(A, np.r_[want.ravel(), np.zeros(len(basis))], (lo, hi), method="bvls" if len(basis) < 40 else "trf", tol=1e-6).x
    return Pose(float(s), r, {n: float(v) for n, v in zip(FITTED, x[ids:])})


def to_remove(pose, mouth_open):
    """What to take away to get a resting face: only what is clearly an expression. Traces are kept, they are the person.

    mouth_open: height of the gap between the lips, for a face 2000 tall."""
    w = pose.weights
    sure = lambda n, start, full: w[n] * float(smoothstep((w[n] - start) / (full - start)))
    out = {"jawOpen": sure("jawOpen", 0.12, 0.3)}
    for side in "LR":
        out["mouthSmile_" + side] = sure("mouthSmile_" + side, 0.24, 0.45)
    smiling = min(1.0, max(out["mouthSmile_L"], out["mouthSmile_R"]) / 0.4)
    gaping = float(smoothstep((mouth_open - 90) / 60))
    # these belong to a smile or an open mouth; alone they are just how the lips and eyes are built
    for n in w:
        if n.startswith(("mouthUpperUp", "mouthLowerDown", "mouthStretch", "mouthFunnel")):
            out[n] = w[n] * max(smiling, gaping)
        elif n.startswith(("eyeSquint", "cheekSquint", "noseSneer")):
            out[n] = w[n] * smiling
    # raised brows only count together with wide eyes and an open mouth: a surprised look
    for n in ("eyeWide", "browInnerUp", "browOuterUp"):
        both = min(w[n + "_L"], w[n + "_R"])
        surprised = gaping * float(smoothstep((min(w["eyeWide_L"], w["eyeWide_R"]) - 0.6) / 0.2))
        out[n + "_L"] = out[n + "_R"] = both * surprised
    return {n: v for n, v in out.items() if v > 0.02}
