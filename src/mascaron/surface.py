"""From landmarks and colours to dots: depth, spacing, and which mesh triangle carries each dot."""

import cv2
import numpy as np
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

from .landmarks import EYE_L, EYE_R, IRIS_L, IRIS_R, LIPS, MOUTH, library, smoothstep
from .photo import HEIGHT, WIDTH, S
from .skin import disc, polygon

SPACING = 1.46  # base pixels between dots on plain skin


def spread_out(points, radius, limit=None):
    """Indices of points that keep their radius from every earlier kept one."""
    kept = np.zeros(0, int)
    for start in range(0, len(points), 6000):
        idx = np.arange(start, min(start + 6000, len(points)))
        if len(kept):
            d, _ = cKDTree(points[kept]).query(points[idx], distance_upper_bound=float(radius.max()))
            idx = idx[d >= radius[idx]]
        if not len(idx):
            continue
        near = cKDTree(points[idx]).query_ball_point(points[idx], radius[idx])
        ok = np.zeros(len(idx), bool)
        for i, others in enumerate(near):
            ok[i] = not any(j < i and ok[j] for j in others)
        kept = np.r_[kept, idx[ok]]
        if limit and len(kept) >= limit:
            return kept[:limit]
    return kept


def depth_sheet(points, use=slice(None)):
    """Depth for every pixel of the canvas: a smooth sheet through the landmarks, looser at the outline where they pile up."""
    gx, gy = np.meshgrid(np.arange(WIDTH, dtype=float), np.arange(HEIGHT, dtype=float))
    d = cKDTree(points[library()["oval"], :2]).query(points[:, :2])[0]
    loose = np.where(d < 9, 900.0, np.where(d < 20, 120.0, 5.0))
    sheet = RBFInterpolator(points[use, :2], points[use, 2], kernel="thin_plate_spline", smoothing=loose[use])(np.c_[gx.ravel(), gy.ravel()])
    return cv2.resize(sheet.reshape(HEIGHT, WIDTH).astype(np.float32), (WIDTH * S, HEIGHT * S), interpolation=cv2.INTER_CUBIC)


class Surface:
    def __init__(self, colours, points, nose=0, hollow=0):
        self.colours, self.points, self.lib = colours, points, library()
        lum = cv2.cvtColor(colours, cv2.COLOR_BGR2GRAY).astype(np.float32) / 255
        self.shape = colours.shape[:2]
        p = self.p = points[:468]
        self.face = cv2.erode(polygon(self.shape, points[self.lib["oval"], :2]), disc(1.5))
        self.eyes = [polygon(self.shape, points[e, :2]) for e in (EYE_R, EYE_L)]
        self.mouth = polygon(self.shape, points[MOUTH, :2])

        z = depth_sheet(points) + hollow
        self.Y, self.X = np.mgrid[0 : self.shape[0], 0 : self.shape[1]].astype(np.float32) / S
        self._nose_setup(nose)
        if nose:
            far = self.nose_weight(points[:, 0], points[:, 1])[1] < 0.15
            z += (self.kz * self.nose_weight(self.X, self.Y)[1] * np.clip(depth_sheet(points, far) - z, 0, None)).astype(np.float32)
        for m, ids in zip(self.eyes, (EYE_R, EYE_L)):  # eyeballs
            inside = cv2.distanceTransform(polygon(self.shape, points[ids, :2], 1.05), cv2.DIST_L2, 5) / S
            z -= 2.6 * np.sqrt(np.clip(inside / max(inside.max(), 1e-6), 0, 1))
        # a little relief from the shading, for lashes, brows and lip lines
        eye_area = np.maximum(*[polygon(self.shape, points[e, :2], 1.1) for e in (EYE_R, EYE_L)]).astype(np.float32) / 255
        soft_eyes = cv2.GaussianBlur(eye_area, (0, 0), 3)
        fine = cv2.GaussianBlur(lum, (0, 0), 0.8 * S) - cv2.GaussianBlur(lum, (0, 0), 5 * S)
        self.Z = z - np.clip(fine, -0.18, 0.18) * 5 * (self.face > 0) * (1 - soft_eyes)
        smooth = cv2.GaussianBlur(self.Z, (0, 0), S * 0.6)
        self.zx = cv2.Sobel(smooth, cv2.CV_32F, 1, 0, ksize=3) / 8 * S
        self.zy = cv2.Sobel(smooth, cv2.CV_32F, 0, 1, ksize=3) / 8 * S

        # spacing: finer on eyes, brows, lips and edges
        detail = np.maximum(*[polygon(self.shape, points[e, :2], 1.45) for e in (EYE_R, EYE_L)]).astype(np.float32) / 255
        detail = np.maximum(detail, polygon(self.shape, points[LIPS, :2], 1.08) / 255 * 0.75)
        edge = cv2.GaussianBlur(np.hypot(cv2.Sobel(lum, cv2.CV_32F, 1, 0), cv2.Sobel(lum, cv2.CV_32F, 0, 1)), (0, 0), 3)
        edge = np.clip(edge / max(np.percentile(edge[self.face > 0], 97), 1e-6), 0, 1)
        detail = cv2.GaussianBlur(np.maximum(detail, edge * 0.7).astype(np.float32), (0, 0), S)
        self.spacing = SPACING - 0.6 * detail - 0.36 * soft_eyes
        self._map_triangles()

    # ---- nose size: positive steps make it bigger, negative smaller. Fades out before the eyes and lips.
    def _nose_setup(self, steps):
        p = self.p
        self.kx, self.kz, self.ky = 1 - 0.94**-steps, 1 - 0.92**-steps, 1 - 0.97**-steps
        self.bridge, self.base, self.lip = p[6], p[2], p[0]
        self.wing = (p[327, 0] - p[98, 0]) / 2 * 1.25

    def nose_weight(self, x, y):
        yb, ys = self.bridge[1], self.base[1]
        xc = self.bridge[0] + (self.base[0] - self.bridge[0]) * np.clip((y - yb) / (ys - yb), 0, 1.2)
        return xc, smoothstep(2.2 - 1.2 * np.abs(x - xc) / self.wing) * smoothstep((y - yb) / (0.45 * (ys - yb))) * smoothstep(1 - (y - ys - 1) / (0.55 * (self.lip[1] - ys)))

    def shape_nose(self, x, y):
        xc, w = self.nose_weight(x, y)
        return x - (x - xc) * self.kx * w, y - (y - self.bridge[1]) * self.ky * w

    def at(self, image, x, y):
        return image[np.clip((np.asarray(y) * S).astype(int), 0, self.shape[0] - 1), np.clip((np.asarray(x) * S).astype(int), 0, self.shape[1] - 1)]

    # ---- the landmark mesh, drawn into a map so that any point finds its triangle at once
    def _map_triangles(self):
        tris = self.lib["triangles"].astype(int)
        holes = [set(EYE_R), set(EYE_L), set(MOUTH)]
        self.triangles = tris[[not any(set(t) <= h for h in holes) for t in tris.tolist()]]
        corners = self.p[self.triangles, :2]
        self.map = np.zeros(self.shape, np.int32)
        for t in np.argsort(-self.p[self.triangles, 2].mean(1), kind="stable"):  # nearest triangle last, on top
            cv2.fillConvexPoly(self.map, (corners[t] * S * 16).round().astype(np.int32), int(t) + 1, shift=4)
        a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
        self._bary = a, b - a, c - a
        self._centres = cKDTree(corners.mean(1))

    def weights(self, tri, xy):
        a, u, v = (q[tri] for q in self._bary)
        d = xy - a
        det = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
        det = np.where(np.abs(det) < 1e-6, 1e-6, det)
        s, t = (d[:, 0] * v[:, 1] - d[:, 1] * v[:, 0]) / det, (u[:, 0] * d[:, 1] - u[:, 1] * d[:, 0]) / det
        return np.c_[1 - s - t, s, t]

    def bind(self, xy):
        """Triangle and barycentric weights for every point."""
        tri = self.at(self.map, xy[:, 0], xy[:, 1]) - 1
        lost = np.nonzero(tri < 0)[0]
        if len(lost):  # in a hole or outside: take the closest fitting triangle
            cand = self._centres.query(xy[lost], k=16)[1]
            miss = np.stack([-self.weights(cand[:, j], xy[lost]).min(1) for j in range(16)], 1)
            tri[lost] = cand[np.arange(len(lost)), miss.argmin(1)]
        w = np.clip(self.weights(tri, xy), 0, 1)
        return tri, w / w.sum(1, keepdims=True)

    # ---- dots
    def candidates(self, count, rng):
        """Random points on the face, denser where the dots will be; as x, y in base pixels."""
        area = np.clip(np.sqrt(1 + self.zx**2 + self.zy**2), 1, 3.2)
        p = (area * ((self.face > 0) & (self.mouth == 0)) / self.spacing**2).ravel().astype(float)
        i = rng.choice(p.size, count, p=p / p.sum())
        y, x = np.unravel_index(i, self.shape)
        return np.c_[(x + rng.random(count)) / S, (y + rng.random(count)) / S]

    def normals(self, xy):
        n = np.stack([self.at(self.zx, *xy.T), -self.at(self.zy, *xy.T), np.ones(len(xy))], 1)
        return n / np.linalg.norm(n, axis=1, keepdims=True)

    def iris(self, which):
        i = (IRIS_R, IRIS_L)[which]
        return self.points[i, :2], np.linalg.norm(self.points[i + 1 : i + 5, :2] - self.points[i, :2], axis=1).mean()
