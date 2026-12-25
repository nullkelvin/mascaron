"""Eyeballs that can turn: the part the photo shows, plus the part that is hidden behind the lids."""

import cv2
import numpy as np
from scipy.spatial import cKDTree

from .landmarks import smoothstep
from .surface import spread_out


LUMA = np.array([0.3, 0.59, 0.11])


def ball(ring, iris, library_radius):
    """Centre (x, y) and radius of an eyeball. The eye looks at the camera, so the centre lies right behind the iris."""
    return float(iris[0]), float(iris[1]), float(max(library_radius, 1.15 * np.ptp(ring[:, 0]) / 2))


def whiten(seen, colours, iris, iris_radius, skin_light):
    """Make the white of the eye look white. In a photo it is grey, or as yellow as the light, and we only see it as
    white because we allow for that. Between dots on a dark ground nobody does. Lashes and the lid's shadow stay dark.

    skin_light: how bright the light parts of the skin are, 0 to 255."""
    luma = colours @ LUMA
    away = np.linalg.norm(seen[:, :2] - iris, axis=1) / iris_radius
    outer = away > 1.08
    if outer.sum() < 20:
        return colours
    level = lambda m: float(np.median(luma[m & (luma >= np.quantile(luma[m], 0.6))]))
    white = np.median(colours[outer & (luma >= np.quantile(luma[outer], 0.6))], 0)
    # one side of the iris is often in the shade of the nose or the brow: judge each by its own light
    x = (seen[:, 0] - iris[0]) / iris_radius
    left, right = (max(level(m), 0.3 * level(outer)) if m.sum() > 12 else level(outer) for m in (outer & (x < 0), outer & (x > 0)))
    part = luma / np.maximum(left + (right - left) * smoothstep((x + 0.7) / 1.4), 1.0)
    target = np.clip(1.35 * skin_light, 200, 232)  # brighter than the skin, but no lamp in a dark face
    tone = 0.12 * white / max(float(white @ LUMA), 1.0) + 0.88 * np.array([0.99, 1.0, 1.01])  # a trace of the light's colour
    clean = target * np.clip(part, 0, 1.08)[:, None] ** 0.6 * tone / (tone @ LUMA)
    amount = (smoothstep((away - 1.0) / 0.12) * smoothstep((part - 0.3) / 0.35))[:, None]
    return np.clip(colours * (1 - amount) + clean * amount, 0, 255)


def complete(seen, colours, ring, centre, iris_radius, rng, gap=8.5):
    """Dots for what the photo doesn't show of the ball's front.  seen: dots of the visible part (final frame).

    -> positions, colours, normals of the new dots; how many of them (the last ones) lie under lid shadow; which seen dots
    are that shadow. Shadow belongs to the lids, so the viewer swaps it for clean eyeball as soon as the eye turns."""
    cx, cy, r = centre
    luma = colours @ LUMA
    rest = seen[:, :2] - [cx, cy]
    from_iris = np.linalg.norm(rest, axis=1) / iris_radius
    outer, inner = from_iris > 1.05, (from_iris > 0.4) & (from_iris < 0.85)
    white = colours[outer]
    white = np.median(white[luma[outer] >= np.quantile(luma[outer], 0.65)], 0) if outer.sum() > 20 else np.array([176, 180, 180.0])
    tint = colours[inner].mean(0) if inner.any() else np.array([80, 70, 60.0])
    light = lambda c: float(c @ LUMA)
    outline = ring[:, :2].astype(np.float32)
    side = lambda q: np.array([cv2.pointPolygonTest(outline, (float(x), float(y)), True) for x, y in q])
    shadow = (outer & (luma < 0.6 * light(white))) | (~outer & (side(seen[:, :2]) < 13) & (luma < 0.7 * light(tint)))

    d = rng.normal(size=(110000, 3))
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    d[:, 2] = np.abs(d[:, 2])
    d = d[(d[:, 2] > 0.2) & (np.abs(d[:, 1]) < 0.68)]
    xy = d[:, :2] * r + [cx, cy]
    d = d[cKDTree(seen[~shadow, :2]).query(xy)[0] > gap * 0.8]
    d = d[spread_out(d * r, np.full(len(d), gap))]
    under = side(d[:, :2] * r + [cx, cy]) > 0
    d = np.r_[d[~under], d[under]]
    depth = np.sqrt(np.clip(r**2 - (rest**2).sum(1), 0, None))
    base = np.median((seen[:, 2] - depth)[from_iris < 1.2])
    pos = np.c_[d[:, 0] * r + cx, d[:, 1] * r + cy, d[:, 2] * r + base]
    away = np.linalg.norm(d[:, :2], axis=1) * r / iris_radius
    shade = np.clip(1.0 - 0.36 * d[:, 0] ** 2, 0.4, 1)[:, None]  # darker toward the corners
    col = np.where((away < 1)[:, None], tint * np.where(away < 0.9, 1, 0.55)[:, None], white * shade) * rng.uniform(0.9, 1.08, (len(d), 1))
    normals = d * [0.6, 0.6, 1]
    return pos, np.clip(col, 0, 255), normals / np.linalg.norm(normals, axis=1, keepdims=True), int(under.sum()), np.nonzero(shadow)[0]
