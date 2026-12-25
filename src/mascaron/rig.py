"""Put a finished face together: dots in space, tied to control points that expressions move."""

from collections import OrderedDict

import numpy as np
from scipy.spatial import cKDTree

from .expression import fit, to_remove
from .eyes import LUMA, ball, complete, whiten
from .landmarks import CHIN, EYE_L, EYE_L_LOW, EYE_L_UP, EYE_R, EYE_R_LOW, EYE_R_UP, LIP_LOW, LIP_RINGS, LIP_UP, MOUTH, TOP, library, smoothstep
from .photo import CAMERA
from .surface import spread_out

# Our name -> the library's. In JavaScript "smile" moves both sides, "smileL" and "smileR" one (the person's own left and right).
SIDED = {
    "smile": ["mouthSmile"], "frown": ["mouthFrown"], "upperUp": ["mouthUpperUp"], "lowerDown": ["mouthLowerDown"], "stretch": ["mouthStretch"], "dimple": ["mouthDimple"],
    "blink": ["eyeBlink"], "squint": ["eyeSquint", "cheekSquint"], "eyeWide": ["eyeWide"],
    "browInner": ["browInnerUp"], "browOuter": ["browOuterUp"], "browDown": ["browDown"], "sneer": ["noseSneer"],
}  # fmt: skip
# Eye colours as (inside of the iris, outer ring), RGB in any brightness: only the tint is used.
EYE_COLOURS = {
    "blue": ((0.44, 1.0, 1.95), (0.36, 0.97, 2.25)), "green": ((0.75, 1.15, 0.6), (0.5, 1.15, 0.75)), "brown": ((1.75, 0.8, 0.35), (1.6, 0.8, 0.45)),
    "hazel": ((1.45, 0.95, 0.4), (0.8, 1.1, 0.6)), "grey": ((0.9, 1.0, 1.15), (0.8, 1.0, 1.3)), "amber": ((1.8, 0.85, 0.15), (1.7, 0.85, 0.25)),
}  # fmt: skip
EYE_COLOURS["gray"] = EYE_COLOURS["grey"]


def eye_colour(text):
    if text in EYE_COLOURS:
        return EYE_COLOURS[text]
    h = text.lstrip("#")
    if len(h) == 6 and all(c in "0123456789abcdefABCDEF" for c in h):
        c = tuple(int(h[i : i + 2], 16) / 255 + 0.02 for i in (0, 2, 4))
        return c, c
    raise ValueError(f"unknown eye colour '{text}': use {', '.join(k for k in EYE_COLOURS if k != 'gray')}, or a colour such as #3a7bd5")


def spread(cage, ids, move, across, along, side):
    """Pass the moves of a row of points (a lid or lip edge) on to the skin next to it, fading with distance."""
    c, out = cage[ids], np.zeros((len(cage), 3))
    g = np.exp(-(((cage[:, None, 0] - c[None, :, 0]) / across) ** 2) * 2)
    g /= g.sum(1, keepdims=True) + 1e-9
    off = (cage[:, 1] - g @ c[:, 1]) * side
    inside = (cage[:, 0] > c[:, 0].min() - across) & (cage[:, 0] < c[:, 0].max() + across) & (off > -6)
    out[inside] = (g @ move)[inside] * np.exp(-((np.clip(off, 0, None) / along) ** 2))[inside, None]
    out[ids] = move
    return out


class Rig:
    def __init__(self, surface, options, report):
        self.s, self.o, self.report, self.lib = surface, options, report, library()
        self.rng = np.random.default_rng(7)
        self._frame()
        self._shapes()
        self._skin()
        self._eyes()
        self._lids()
        self._mouth()

    # ---- space: from base pixels to the final frame (face 2000 tall, looking straight ahead, at rest)
    def _frame(self):
        s, lib = self.s, self.lib
        p = s.p
        self.k = 2000 / (p[CHIN, 1] - p[TOP, 1])
        self.middle = np.array([p[:, 0].mean(), (p[TOP, 1] + p[CHIN, 1]) / 2, 28.0])
        seen = self._units(np.c_[p[:, :2], p[:, 2]])
        pose = fit(seen)
        self.report["angles"] = pose.angles
        names = list(lib["shape_names"])
        self.library_shape = lambda n: lib["shapes"][names.index(n)].astype(float)
        away = {} if self.o.keep_expression else to_remove(pose, (seen[LIP_UP] - seen[LIP_LOW])[3:6, 1].mean())
        self.report["expression"] = away
        rest = -pose.scale * sum((w * self.library_shape(n) for n, w in away.items()), np.zeros((468, 3))) @ pose.turn.T
        self.rest = self._calm(rest, 1)

        nx, ny = s.shape_nose(p[:, 0], p[:, 1])
        cage = self._in_sight(np.c_[nx, ny, s.at(s.Z, p[:, 0], p[:, 1])]) + self.rest
        yaw, pitch, _ = np.radians(pose.angles)
        # look straight ahead; the nod stays, since one photo doesn't show it reliably
        nod = np.array([[1, 0, 0], [0, np.cos(pitch), -np.sin(pitch)], [0, np.sin(pitch), np.cos(pitch)]])
        self.straighten = nod @ pose.turn.T if abs(np.degrees(yaw)) > 1.5 else np.eye(3)
        turned = cage @ self.straighten.T
        self.f = 2000 / (turned[TOP, 1] - turned[CHIN, 1])
        self.shift = np.array([turned[:, 0].mean(), (turned[TOP, 1] + turned[CHIN, 1]) / 2, 0])
        self.cage = (turned - self.shift) * self.f
        self.to_face = pose.scale * self.f * self.straighten @ pose.turn  # library -> final frame, directions
        # at rest the lips are closed or slightly parted: undo any crossing, and close what is still wide open
        gap = (self.cage[LIP_UP] - self.cage[LIP_LOW])[:, 1]
        rest_gap = np.clip(gap, 0, None)
        if gap[4] > 80 and not self.o.keep_expression:
            rest_gap = rest_gap * 45 / gap[4]
        self.fix_lips = np.zeros((468, 3))
        if np.abs(gap - rest_gap).max() > 0.5:
            lift = np.zeros((9, 3))
            lift[:, 1] = rest_gap - gap
            up, low = lift * 0.3, lift * -0.7
            self.fix_lips = spread(self.cage, LIP_UP, up, 45, 110, 1) + spread(self.cage, LIP_LOW, low, 45, 260, -1)
            self.fix_lips[LIP_UP], self.fix_lips[LIP_LOW] = up, low
            self.cage = self.cage + self.fix_lips

    def _units(self, v):
        return (v - self.middle) * self.k * [1, -1, -1]

    def _in_sight(self, v):
        v = self._units(v)
        return np.c_[v[:, :2] * (1 - v[:, 2:] / CAMERA), v[:, 2]]

    def _facing(self, xyz, n):
        """Turn surface directions along with _in_sight: what the photo's camera could see, the viewer can see."""
        v = self._units(xyz)
        near = 1 - v[:, 2:] / CAMERA
        m = np.c_[n[:, :2] / near, n[:, 2] + (v[:, :2] * n[:, :2]).sum(1) / (CAMERA * near[:, 0])]
        return m / np.linalg.norm(m, axis=1, keepdims=True)

    def place(self, xyz, tri, w):
        """Base pixels (before the nose change) -> final frame."""
        nx, ny = self.s.shape_nose(xyz[:, 0], xyz[:, 1])
        t = self.s.triangles[tri]
        v = self._in_sight(np.c_[nx, ny, xyz[:, 2]]) + (self.rest[t] * w[..., None]).sum(1)
        return (v @ self.straighten.T - self.shift) * self.f + (self.fix_lips[t] * w[..., None]).sum(1)

    def _calm(self, move, rounds=2):
        """Even out a set of moves between neighbours, away from lids and lips."""
        if not hasattr(self, "_near"):
            near = [set() for _ in range(468)]
            for a, b, c in self.s.triangles.tolist():
                near[a] |= {b, c}
                near[b] |= {a, c}
                near[c] |= {a, b}
            core = set(LIP_RINGS + EYE_R + EYE_L)
            self._near = [(v, sorted(n)) for v, n in enumerate(near) if n and v not in core]
        for _ in range(rounds):
            new = move.copy()
            for v, n in self._near:
                new[v] = 0.5 * move[v] + 0.5 * move[n].mean(0)
            move = new
        return move

    # ---- how each shape moves the control points
    def _shapes(self):
        get = lambda *names: sum(self.library_shape(n) for n in names) @ self.to_face.T
        sh = self.shapes = OrderedDict(
            jawOpen=get("jawOpen"), funnel=get("mouthFunnel"), pucker=get("mouthPucker"), shrug=get("mouthShrugLower") + 0.6 * get("mouthShrugUpper"),
            bite=get("mouthRollLower"), mouthLeft=get("mouthLeft"), mouthRight=get("mouthRight"), puff=get("cheekPuff_L", "cheekPuff_R"),
            lidsUp=get("eyeLookUp_L", "eyeLookUp_R"), lidsDown=get("eyeLookDown_L", "eyeLookDown_R"),
        )  # fmt: skip
        for name, parts in SIDED.items():  # these exist for each side of the face
            for side in "LR":
                sh[name + side] = get(*(f"{p}_{side}" for p in parts))
        for n in sh:
            sh[n] = self._calm(sh[n])
        cage = self.cage
        # a blink has to close this person's eyes exactly
        for n, up, low in (("blinkR", EYE_R_UP, EYE_R_LOW), ("blinkL", EYE_L_UP, EYE_L_LOW)):
            left = (cage[low] + sh[n][low]) - (cage[up] + sh[n][up])
            left[:, 2] = 0
            sh[n] = sh[n] + spread(cage, up, left, 40, 60, 1)
        # lips meet: p b m
        gap = cage[LIP_UP] - cage[LIP_LOW]
        shut = spread(cage, LIP_UP, -0.4 * gap, 45, 110, 1) + spread(cage, LIP_LOW, 0.6 * gap, 45, 130, -1)
        shut[LIP_UP], shut[LIP_LOW] = -0.4 * gap, 0.6 * gap
        sh["lipsShut"] = shut
        # ... also while the jaw is open
        jaw, close = sh["jawOpen"], self._calm(get("mouthClose"))
        left = (jaw[LIP_UP] + close[LIP_UP]) - (jaw[LIP_LOW] + close[LIP_LOW])
        shut = close + spread(cage, LIP_LOW, left, 45, 130, -1)
        shut[LIP_UP] = close[LIP_UP]  # when the lips already touch, the upper one is close enough to be taken along
        sh["mouthClose"] = shut
        # the lower lip meets the upper teeth: f v
        sh["lowerLipUp"] = spread(cage, LIP_LOW, gap * 0.92 + [0, 0, -14], 45, 120, -1)

    # ---- visible skin
    def _skin(self):
        s = self.s
        xy = s.candidates(int(260000 * self.o.density), self.rng)
        tri, w = s.bind(xy)
        z = s.at(s.Z, *xy.T)
        v = self.place(np.c_[xy, z], tri, w)
        keep = spread_out(v, s.at(s.spacing, *xy.T) * self.k / np.sqrt(self.o.density))
        self.px, self.pos, self.tri, self.w = xy[keep], v[keep], tri[keep], w[keep]
        self.size = s.at(s.spacing, *self.px.T) / 1.46 / np.sqrt(self.o.density)
        self.col = s.at(s.colours, *self.px.T)[:, ::-1].astype(float)
        self.nor = self._facing(np.c_[self.px, z[keep]], s.normals(self.px)) @ self.straighten.T
        self.blocks = OrderedDict()

    def _add(self, name, pos, col, nor, size, tri, w):
        self.blocks[name] = (pos, np.clip(col, 0, 255), nor, size, tri, w)

    def _eyes(self):
        s = self.s
        inside = [s.at(m, *self.px.T) > 0 for m in s.eyes]
        skin = ~(inside[0] | inside[1])
        self.eyeballs, self.balls = [], {}
        tint = eye_colour(self.o.eyes) if self.o.eyes else None
        fixed = len(s.triangles) + 1  # a triangle that never moves
        skin_light = float(np.quantile(self.col[skin] @ LUMA, 0.75))
        for which, m in enumerate(inside):
            pos, col, nor = self.pos[m], self.col[m], self.nor[m]
            ring = self.cage[(EYE_R, EYE_L)[which]]
            px, r = s.iris(which)
            xyz = np.r_[px, s.at(s.Z, *px)][None]
            iris, r = self.place(xyz, *s.bind(xyz[:, :2]))[0, :2], r * self.k * self.f * (1 - self._units(xyz)[0, 2] / CAMERA)
            if tint:
                d = np.linalg.norm(pos[:, :2] - iris, axis=1) / r
                amount = (np.clip((1.04 - d) / 0.16, 0, 1) * np.clip((d - 0.2) / 0.16, 0, 1))[:, None]
                t = np.array(tint[0]) + np.clip((d - 0.45) / 0.5, 0, 1)[:, None] * (np.array(tint[1]) - np.array(tint[0]))
                t = t / (t @ LUMA)[:, None]
                lum = (col @ LUMA)[:, None]
                glint = np.clip((lum - 120) / 80, 0, 1)
                col = col * (1 - amount) + (lum * t * (1 - glint) + col * glint) * amount  # tint only: brightness stays
            col = whiten(pos, col, iris, r, skin_light)
            centre = ball(ring, iris, self.lib["eyeballs"][which, 3] * np.linalg.norm(self.to_face[:, 1]))
            p2, c2, n2, under, shadow = complete(pos, col, ring, centre, r, self.rng, 8.5 / np.sqrt(self.o.density))
            self.balls["RL"[which]] = OrderedDict(ball=[round(v) for v in centre], shadow=shadow.tolist(), under=under)
            size = np.r_[self.size[m], np.full(len(p2), 0.52 / np.sqrt(self.o.density))]
            pos, col, nor = np.r_[pos, p2], np.r_[col, c2], np.r_[nor, n2]
            self.eyeballs.append((pos, col, nor, size, np.full(len(pos), fixed), np.tile([1.0, 0, 0], (len(pos), 1))))
        for n in ("px", "pos", "tri", "w", "size", "col", "nor"):
            setattr(self, n, getattr(self, n)[skin])

    def _lids(self):
        """The lash line rides on the lid edge; fresh lid skin appears behind it when the eye closes."""
        s, cage = self.s, self.cage
        T = s.triangles
        edge = np.zeros(468, bool)
        edge[EYE_R_UP + EYE_L_UP] = True
        on = edge[T[self.tri]]
        share = (self.w * on).sum(1)
        new = smoothstep((share - 0.12) / 0.38)[:, None]
        a, b = self.w * on / np.maximum(share, 1e-6)[:, None], self.w * ~on / np.maximum(1 - share, 1e-6)[:, None]
        m = (share > 1e-3) & (share < 0.999)
        self.w[m] = (a * new + b * (1 - new))[m]
        self._add("skin", self.pos, self.col, self.nor, self.size, self.tri, self.w)
        for name, block in zip(("eyeR", "eyeL"), self.eyeballs):
            self._add(name, *block)
        tree = cKDTree(self.pos)
        gap = 15 / np.sqrt(self.o.density)
        for name, shape, up in (("lidR", "blinkR", EYE_R_UP), ("lidL", "blinkL", EYE_L_UP)):
            move = self.shapes[shape]
            tc = np.nonzero(np.linalg.norm(move[T], axis=2).max(1) > 14)[0]
            corners = (cage + move)[T[tc]]
            area = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1)
            c = self.rng.choice(len(tc), 9000, p=area / area.sum())
            uv = self.rng.random((9000, 2))
            flip = uv.sum(1) > 1
            uv[flip] = 1 - uv[flip]
            w = np.c_[1 - uv.sum(1), uv]
            q = (corners[c] * w[..., None]).sum(1)
            closed = self.pos + (move[T[self.tri]] * self.w[..., None]).sum(1)
            free = cKDTree(closed[:, :2]).query(q[:, :2])[0] > gap * 0.87
            q, w, tri = q[free], w[free], tc[c][free]
            keep = spread_out(q[:, :2], np.full(len(q), gap))
            w, tri = w[keep], tri[keep]
            px = (s.p[T[tri], :2] * w[..., None]).sum(1)  # colour comes from the skin just above the lashes
            lash = s.p[up, :2][np.argsort(s.p[up, 0])]
            px[:, 1] = np.minimum(px[:, 1], np.interp(px[:, 0], lash[:, 0], lash[:, 1]) - 5.5)
            pos = (cage[T[tri]] * w[..., None]).sum(1) + [0, 0, 6]
            self._add(name, pos, s.at(s.colours, *px.T)[:, ::-1].astype(float), self.nor[tree.query(pos)[1]], np.full(len(pos), 0.78 / np.sqrt(self.o.density)), tri, w)

    # ---- teeth and tongue
    def _mouth(self):
        lib, cage, s = self.lib, self.cage, self.s
        teeth = lib["teeth"].astype(float)
        wide = abs(cage[291, 0] - cage[61, 0]) / (abs(self.to_face[0, 0]) * float(lib["mouth_width"]))
        wide = float(np.clip(wide, 0.85, 1.2))
        lips = cage[[78, 82, 13, 312, 308]].mean(0)
        put = lambda v: (np.atleast_2d(v) - lib["lip_middle"]) @ self.to_face.T * wide + lips
        unit = np.linalg.norm(self.to_face[:, 1]) * wide
        gap = cage[13, 1] - cage[14, 1]
        edge = cage[13, 1] - float(np.clip(30 + 0.5 * gap, 30, 75))  # the upper teeth end this far below the lip
        shown = self._teeth_in_photo()
        if shown is not None:
            edge = min(edge, max(shown, edge - 60))
        self.report["teeth"] = "seen in the photo" if shown is not None else "placed from the lips"

        upper, gum = teeth[:, 9] > 0, teeth[:, 10] > 0
        p, n = put(teeth[:, :3]), teeth[:, 3:6] @ self.straight_library.T
        front = lambda m: np.median(np.sort(p[m & ~gum & (np.abs(p[:, 0] - lips[0]) < 100), 2])[-40:])
        for m, y, back in ((upper, edge, 2), (~upper, edge - 16, -18)):
            now = put(np.array([0, lib["teeth_edges"][0 if back > 0 else 1], lib["lip_middle"][2]]))[0, 1]
            p[m] += [0, y - now, back]
        ahead = front(upper)
        behind_lips = min(0.0, cage[[13, 14], 2].min() - 8 - ahead)  # never poke through thin lips
        p[:, 2] += behind_lips
        ahead += behind_lips
        bright = np.percentile(self.col @ LUMA, 90) / 185
        light = float(np.clip(bright, 0.6, 1.05))
        shade = np.where(gum, 1.0, np.clip((p[:, 2] - ahead + 546) / 430, 0.35, 1) * (1 - 0.0011 * np.abs(p[:, 0] - lips[0])))
        col = teeth[:, 6:9] * (shade * light)[:, None]

        # tongue: a small control grid, rows from back to tip and underside (depth from the teeth, height from their edge, half width)
        rows = np.array([[-586, 189, 190], [-386, 148, 205], [-246, 52, 178], [-118, -32, 108], [-100, -86, 84.0]]) * [1, 1, wide / 1.08] + [ahead, edge, 0]
        grid = np.array([[lips[0] + c * w, y - (34 if c else 0), z - (18 if c and i > 2 else 0)] for i, (z, y, w) in enumerate(rows) for c in (-1, 0, 1)])

        def tongue(u, v):
            f = lambda c: np.interp(u, np.arange(5), rows[:, c])
            return np.c_[lips[0] + v * f(2) * np.sqrt(1 - 0.12 * (u > 3.4) * (np.abs(v) > 0.8)), f(1) - 38 * v**2 - 9 * np.exp(-((v / 0.16) ** 2)), f(0) - 20 * v**2 * (u > 2)]

        uv = np.c_[self.rng.uniform(0.15, 4, 14000), self.rng.uniform(-1, 1, 14000)]
        uv = uv[spread_out(tongue(*uv.T), np.full(len(uv), 19.5))]
        tp, e = tongue(*uv.T), 1e-2
        tn = np.cross(tongue(np.clip(uv[:, 0] + e, 0, 4), uv[:, 1]) - tongue(np.clip(uv[:, 0] - e, 0, 4), uv[:, 1]), tongue(uv[:, 0], uv[:, 1] + e) - tongue(uv[:, 0], uv[:, 1] - e))
        tn /= np.linalg.norm(tn, axis=1, keepdims=True) + 1e-9
        tn[tn[:, 1] + tn[:, 2] < 0] *= -1
        ts = np.clip(0.5 + 0.4 * tn[:, 2] + 0.25 * tn[:, 1] - 0.18 * np.exp(-((uv[:, 1] / 0.12) ** 2)) + 0.0004 * (tp[:, 2] - ahead + 286), 0.35, 1.1) * self.rng.uniform(0.93, 1.05, len(tp))
        tcol = np.array([200, 96, 98]) * (ts * light)[:, None]

        # three points ride on the jaw and carry the lower teeth; the tongue follows the same swing
        ride = put(lib["jaw_points"])
        swing = lib["jaw_moves"] @ self.to_face.T * wide
        plane = np.c_[ride[:, [0, 2]], np.ones(3)]
        follow = np.c_[grid[:, [0, 2]], np.ones(15)] @ np.linalg.solve(plane, swing)
        n0 = len(cage)  # 468..470 jaw, 471 fixed, 472.. tongue
        self.points = np.r_[cage, ride, put(lib["jaw_points"][2]) + [0, 200, 0], grid]
        for name in self.shapes:
            rest = np.zeros((19, 3))
            if name == "jawOpen":
                rest[:3], rest[4:] = swing, follow
            self.shapes[name] = np.r_[self.shapes[name], rest]
        row = lambda moves: np.r_[np.zeros((n0 + 4, 3)), np.repeat(np.array(moves, float), 3, axis=0)]
        self.shapes["tongueUp"] = row([[0, 0, 0], [0, 18, 0], [0, 74, 0], [0, 142, 14], [0, 74, 18]])  # tip behind the upper teeth: t d n l
        self.shapes["tongueOut"] = row([[0, 0, 15], [0, 10, 45], [0, 36, 88], [0, 62, 146], [0, 70, 132]])  # tip between the teeth: th
        self.shapes["tongueBack"] = row([[0, 65, 0], [0, 112, -12], [0, 55, -45], [0, -6, -70], [0, -6, -70]])  # back to the palate: k g ng
        self.shapes["tongueHigh"] = row([[0, 20, 0], [0, 72, 8], [0, 96, 12], [0, 34, 6], [0, 30, 6]])  # high and forward: ee y

        nT = len(s.triangles)
        at = lambda r, c: n0 + 4 + 3 * r + c
        self.triangles = np.r_[
            s.triangles, [[n0, n0 + 1, n0 + 2], [n0 + 3] * 3],
            [[at(r, c), at(r, c + 1), at(r + 1, c)] for r in range(4) for c in (0, 1)], [[at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)] for r in range(4) for c in (0, 1)],
        ]  # fmt: skip
        a, u, v = ride[0, :2], ride[1, :2] - ride[0, :2], ride[2, :2] - ride[0, :2]
        ab = np.linalg.solve(np.c_[ride[1] - ride[0], ride[2] - ride[0], np.cross(ride[1] - ride[0], ride[2] - ride[0])], (p - ride[0]).T).T[:, :2]
        w = np.where(upper[:, None], [1.0, 0, 0], np.c_[1 - ab.sum(1), ab])
        r = np.minimum(uv[:, 0].astype(int), 3)
        fu, c = uv[:, 0] - r, (uv[:, 1] >= 0).astype(int)
        fv = uv[:, 1] + 1 - c
        first = fu + fv <= 1
        tw = np.where(first[:, None], np.c_[1 - fu - fv, fv, fu], np.c_[1 - fu, 1 - fv, fu + fv - 1])
        self._add("mouth", np.r_[p, tp], np.r_[col, tcol], np.r_[n, tn], np.r_[np.full(len(p), 0.66), np.full(len(tp), 0.85)],
                  np.r_[np.where(upper, nT + 1, nT), nT + 2 + r * 2 + c + np.where(first, 0, 8)], np.r_[w, tw])  # fmt: skip

    @property
    def straight_library(self):
        return self.to_face / np.linalg.norm(self.to_face[:, 1])

    def _teeth_in_photo(self):
        """Height of the upper teeth's edge if the photo shows them, in the final frame."""
        s = self.s
        up, low = s.p[[82, 13, 312], :2], s.p[[87, 14, 317], :2]
        if (low[:, 1] - up[:, 1]).min() < 8:
            return None
        import cv2

        lab = cv2.cvtColor(s.colours.astype(np.float32) / 255, cv2.COLOR_BGR2Lab)
        ends = []
        for (x, y0), (_, y1) in zip(up, low):
            ys = np.arange(y0 + 0.5, y1 - 0.25, 0.25)
            c = np.array([s.at(lab, np.full(5, x) + np.linspace(-1.5, 1.5, 5), np.full(5, y)).mean(0) for y in ys])
            chroma = np.hypot(c[:, 1], c[:, 2])
            tooth = (c[:, 0] > max(45, c[:, 0].max() * 0.72)) & (chroma < 0.62 * np.hypot(*np.median(lab[(s.face > 0) & (s.mouth == 0)][:, 1:], 0)) + 6)
            if tooth.mean() < 0.25:
                continue
            first = int(np.argmax(tooth))
            run = first + int(np.argmin(np.r_[tooth[first:], False]))
            ends.append((x, ys[min(run, len(ys)) - 1]))
        if len(ends) < 2:
            return None
        q = np.median(np.array(ends), 0)
        # teeth do not move with an expression: straighten the point, but don't take the expression out of it
        lip = s.p[13]
        v = self._in_sight(np.array([[q[0], q[1], lip[2]]]))
        return float((((v @ self.straighten.T) - self.shift) * self.f)[0, 1])

    # ---- result
    def data(self):
        I = lambda a: np.round(a).astype(int).ravel().tolist()
        columns = [np.concatenate([b[j] for b in self.blocks.values()]) for j in range(6)]
        groups, n = {}, 0
        for name, b in self.blocks.items():
            groups[name] = [n, len(b[0])]
            n += len(b[0])
        shapes = {}
        for name, move in self.shapes.items():
            q = np.round(move).astype(int)
            used = np.nonzero(np.abs(q).max(1) > 1)[0]
            shapes[name] = np.c_[used, q[used]].ravel().tolist()
        pos, col, nor, size, tri, w = columns
        return OrderedDict(
            name=self.o.name, count=n, units="face height = 2000, x right, y up, z toward viewer",
            positions=I(pos), colors=I(col), normals=I(nor * 100), sizes=I(size * 100),
            rig=OrderedDict(groups=groups, points=I(self.points), triangles=I(self.triangles), bind=I(np.c_[tri, w[:, 1] * 100, w[:, 2] * 100]),
                            contours=dict(eyeR=EYE_R, eyeL=EYE_L, mouth=MOUTH), eyes=self.balls, shapes=shapes),
        )  # fmt: skip
