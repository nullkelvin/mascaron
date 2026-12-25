"""Move the found jaw line onto the jaw in the photo.

The landmark finder draws every jaw a little towards an average one. The photo knows better: along the outline from
ear to chin to ear, skin ends where its colour suddenly changes to neck, hair or background."""

import cv2
import numpy as np
from scipy.spatial import cKDTree

from .landmarks import EYE_L, EYE_R, LIPS, library, smoothstep
from .photo import S

STEP, IN, OUT = 0.25, 2.0, 7.0  # base pixels: how finely, how far inwards and how far outwards to look


def follow_jaw(colours, inside, points):
    """-> landmarks with the lower outline on the jaw, and the skin next to it moved along; and the biggest move."""
    p = points[:468, :2]
    oval = library()["oval"].astype(int)
    eyes_y, ring = p[[33, 263], 1].mean(), p[oval]
    # a closed smooth line through the outline points, one sample per base pixel or so
    n = 360
    along = np.r_[0, np.cumsum(np.linalg.norm(np.roll(ring, -1, 0) - ring, axis=1))]
    at = np.linspace(0, along[-1], n, endpoint=False)
    line = np.stack([np.interp(at, along, np.r_[ring[:, c], ring[0, c]]) for c in (0, 1)], 1)
    line = 0.3 * line + 0.7 * _round_blur(line, 2.0)
    tangent = _round_blur(np.roll(line, -2, 0) - np.roll(line, 2, 0), 4.0)
    normal = np.stack([tangent[:, 1], -tangent[:, 0]], 1)
    normal /= np.linalg.norm(normal, axis=1, keepdims=True)
    normal *= np.sign(((line - line.mean(0)) * normal).sum())
    use = np.flatnonzero(line[:, 1] > eyes_y + 18)
    use = np.roll(use, -int(np.argmax(np.diff(np.r_[use, use[0] + n]))) - 1)  # in one piece, from ear to ear

    # colours along each outward line
    off = np.arange(-IN - 1.5, OUT + 1.5 + 1e-6, STEP)
    lab = cv2.cvtColor(cv2.GaussianBlur(colours, (0, 0), 0.35 * S).astype(np.float32) / 255, cv2.COLOR_BGR2Lab) * np.float32([1.0, 1.4, 1.4])
    xy = line[use][:, None] + normal[use][:, None] * off[:, None]
    look = lambda img: cv2.remap(img, (xy[..., 0] * S - 0.5).astype(np.float32), (xy[..., 1] * S - 0.5).astype(np.float32), cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
    rays, there = look(lab), look(inside.astype(np.float32)) > 0.99
    d = int(round(0.75 / STEP))
    change = np.zeros(rays.shape[:2])
    change[:, d:-d] = np.linalg.norm(rays[:, 2 * d :] - rays[:, : -2 * d], axis=2)
    change[~there] = 0
    change = cv2.GaussianBlur(change.astype(np.float32), (1, 5), 0, sigmaY=1.5)

    # the best line through those changes: a clear edge, the first one met on the way out, and no jumps
    first = int(round(1.5 / STEP))
    c = change[:, first:-first]
    o = off[first:-first]
    peak = cv2.dilate(c, np.ones((1, 2 * int(1.5 / STEP) + 1), np.uint8))
    clear = np.clip((c - 5) / 20, 0, 1) * (c / np.maximum(peak, 1e-6)) ** 2  # the middle of an edge, not its start
    far_out = np.clip(np.where(c < peak, 0, c) - 9, 0, None) * 4
    passed = np.cumsum(far_out, 1) - far_out
    cost = -clear + 0.012 * passed + 0.02 * np.abs(o)
    best, back = cost[0].copy(), []
    slope = 0.5 * np.abs(o[:, None] - o[None]) ** 1.5
    for row in cost[1:]:
        ways = best[None] + slope
        back.append(ways.argmin(1))
        best = row + ways.min(1)
    path = [int(best.argmin())]
    for b in reversed(back):
        path.append(int(b[path[-1]]))
    path = np.array(path[::-1])
    sure = clear[np.arange(len(path)), path]
    move = np.zeros(n)
    move[use] = o[path] * smoothstep(sure / 0.35) * smoothstep((line[use][:, 1] - eyes_y - 18) / 14)
    move = _round_blur(move[:, None], 5.0)[:, 0]

    shift = move[:, None] * normal
    far, near = cKDTree(line).query(p)
    fade = smoothstep(1 - far / 24)
    fade[LIPS + EYE_R + EYE_L] = 0
    out = points.copy()
    out[:468, :2] += shift[near] * fade[:, None]
    return out, float(np.abs(move).max())


def _round_blur(v, sigma):
    """Even out values around a closed line."""
    n = len(v)
    k = np.exp(-0.5 * (np.minimum(np.arange(n), n - np.arange(n)) / sigma) ** 2)
    return np.fft.irfft(np.fft.rfft(v, axis=0) * np.fft.rfft(k / k.sum())[:, None], n, axis=0)
