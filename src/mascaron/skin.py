"""Keep skin, drop hair: find the hair that falls on the face and paint skin over it.

Nothing here is guessed by a trained model or left to chance, so the same photo always gives the same result.
Hair shows itself in two ways: it is made of thin lines side by side, and its colour starts suddenly, while light
and shade change slowly across skin.
"""

import cv2
import numpy as np
from scipy.sparse import csc_matrix
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree

from .landmarks import BROW_L, BROW_R, EYE_L, EYE_R, LIPS
from .photo import S


def polygon(shape, points, grow=1.0):
    c = points.mean(0)
    m = np.zeros(shape, np.uint8)
    cv2.fillPoly(m, [((c + (points - c) * grow) * S).round().astype(np.int32)], 255)
    return m


def disc(base_px):
    r = max(1, int(round(base_px * S)))
    return cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * r + 1, 2 * r + 1))


def _grown(mask, by):
    return cv2.dilate(mask.astype(np.uint8), np.ones((by, by), np.uint8)) > 0


def _shrunk(mask, by):
    return cv2.erode(mask.astype(np.uint8), np.ones((by, by), np.uint8)) > 0


def _parts(mask, touching, least):
    """The connected parts of a mask that touch something and have at least this many pixels."""
    _, label, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8))
    return np.isin(label, [t for t in np.unique(label[touching & mask]) if t and stats[t, cv2.CC_STAT_AREA] >= least])


def _spread(free, fixed, value, alike, pull, toward):
    """Give each free pixel the mean of its four neighbours, weighed by how alike they are. The fixed pixels keep
    their value, and "pull" draws a free pixel towards a value of its own. Solved exactly, not step by step."""
    n = int(free.sum())
    at = np.full(free.shape, -1, np.int32)
    at[free] = np.arange(n)
    total, right = np.broadcast_to(pull, n).astype(np.float64), toward * np.broadcast_to(pull, n)[:, None]
    rows, cols, vals = [np.arange(n)], [np.arange(n)], []
    before, after, every = slice(None, -1), slice(1, None), slice(None)
    for a, b in (((every, after), (every, before)), ((after, every), (before, every))):
        w = alike(a, b)
        for u, v in ((a, b), (b, a)):
            inner, rim = free[u] & free[v], free[u] & fixed[v]
            rows.append(at[u][inner]), cols.append(at[v][inner]), vals.append(-w[inner])
            total += np.bincount(at[u][inner | rim], w[inner | rim], n)
            for c in range(right.shape[1]):
                right[:, c] += np.bincount(at[u][rim], w[rim] * value[v][rim][:, c], n)
    m = csc_matrix((np.concatenate([total, *vals]), (np.concatenate(rows), np.concatenate(cols))), (n, n))
    return splu(m).solve(right)


def _lines(img, where):
    """-> how strongly each pixel is part of a thin line, dark or light, much longer than a freckle; and how many
    such lines there are around it."""
    grey = cv2.cvtColor(img.astype(np.float32) / 255, cv2.COLOR_BGR2GRAY)
    grey = np.clip(np.log(grey + 0.04) * 60 + 200, 0, 255).astype(np.uint8)  # as clear in the shade as in the light

    def bar(deg, n):
        m, half = np.zeros((n, n), np.uint8), n // 2
        dx, dy = np.cos(np.radians(deg)) * half, np.sin(np.radians(deg)) * half
        return cv2.line(m, (round(half - dx), round(half - dy)), (round(half + dx), round(half + dy)), 1)

    line = np.zeros(grey.shape, np.uint8)
    for deg in range(0, 180, 15):
        for tone in (cv2.MORPH_BLACKHAT, cv2.MORPH_TOPHAT):
            thin = cv2.morphologyEx(grey, tone, bar(deg + 90, 9))
            line = np.maximum(line, cv2.morphologyEx(thin, cv2.MORPH_OPEN, bar(deg, 17)))
    line = np.where(where, np.minimum(line, 20), 0).astype(np.float32)
    share = cv2.GaussianBlur(where.astype(np.float32), (0, 0), 4)
    return line, cv2.GaussianBlur(line, (0, 0), 4) / np.maximum(share, 0.2)


def _hairiness(img, strands, skin, ring, free):
    """How much each free pixel belongs to the hair, 0 to 1. Skin spreads from the middle of the face and hair from
    outside it. Both pass slow changes, such as shade, much more easily than sudden ones."""
    lab = cv2.cvtColor(cv2.medianBlur(img, 5).astype(np.float32) / 255, cv2.COLOR_BGR2Lab) * np.float32([1.0, 1.6, 1.2])
    rng = np.random.default_rng(11)
    some = lambda m: cKDTree(lab[m][rng.permutation(int(m.sum()))[:6000]])
    away = lambda tree, m: tree.query(lab[m], k=6)[0].mean(1)
    # ears, neck and forehead also lie outside the outline: only what doesn't look like this skin is surely hair
    like_skin = some(skin)
    hair = ring & (strands > 7)
    hair[ring] |= away(like_skin, ring) > 6
    hair = _shrunk(hair, 3)
    out = np.zeros(ring.shape, np.float32)
    if hair.sum() < 300:
        return out
    free = (free | ring) & ~hair & ~skin
    s = strands[free]
    lean = np.clip(away(like_skin, free) - away(some(hair), free), -4, 4) + np.clip((s - 3.5) * 2, -3, 8)
    alike = lambda a, b: np.exp(-(((lab[a] - lab[b]) ** 2).sum(-1) + (strands[a] - strands[b]) ** 2 * 4) / 8).astype(np.float64) + 1e-5
    pull = 0.002 + 0.04 * np.clip((s - 3.5) / 4, 0, 1)
    out[free] = _spread(free, skin | hair, hair[..., None].astype(float), alike, pull, 1 / (1 + np.exp(-lean[:, None])))[:, 0]
    out[hair] = 1
    return out


def _bridge(start, blocked):
    """Hair can cover the end of a brow, where it can't be told apart. Its border runs on there: join it up from both sides."""
    out, n = start.copy(), len(start)
    for i in np.flatnonzero(blocked & ~np.roll(blocked, 1)):
        j = i
        while blocked[j % n] and j - i < n // 6:
            j += 1
        r0, r1 = start[i - 1], start[j % n]
        if not blocked[j % n] and np.isfinite(r0) and np.isfinite(r1):
            for k in range(i, j):
                out[k % n] = min(out[k % n], r0 + (r1 - r0) * (k - i + 1) / (j - i + 1))
    return out


def _smooth_fill(img, known):
    """Fill unknown pixels smoothly from the known ones, coarse to fine."""
    levels, c, w = [], img * known[..., None], known.astype(np.float32)
    while min(w.shape) > 4:
        levels.append((c, w))
        c, w = cv2.pyrDown(c), cv2.pyrDown(w)
    out = c / np.maximum(w, 1e-6)[..., None]
    for c, w in reversed(levels):
        up = cv2.pyrUp(out, dstsize=(c.shape[1], c.shape[0]))
        a = np.clip(w, 0, 1)[..., None]
        out = np.where(a > 1e-3, c / np.maximum(w, 1e-6)[..., None], 0) * a + up * (1 - a)
    return out


def _stretch(img, known, hole):
    """Fill the hole like a skin stretched from its rim, so there is no seam and the shade at the rim carries on.
    -> the filled picture, and how much the known skin varies from pixel to pixel."""
    w = cv2.GaussianBlur(known.astype(np.float32), (0, 0), 3)
    even = cv2.GaussianBlur(img * known[..., None], (0, 0), 3) / np.maximum(w, 1e-4)[..., None]
    out = _smooth_fill(img, known)
    out[hole] = _spread(hole, known, even, lambda a, b: np.ones(hole[a].shape), 1e-6, out[hole].astype(float))
    return out, float(np.median(np.abs(img / np.maximum(even, 1) - 1).mean(-1)[known]))


def clean(colours, inside, points, face, keep_hair=False):
    """-> colours with skin in place of hair and of whatever the photo cuts off, and the share of the face that was hair."""
    p, shape = points[:, :2], face.shape
    half = (shape[1] // 2, shape[0] // 2)
    small = lambda m: cv2.resize(m.astype(np.uint8), half, interpolation=cv2.INTER_NEAREST) > 0
    big = lambda m, how: cv2.resize(m.astype(np.float32), (shape[1], shape[0]), interpolation=how)
    tiny = cv2.resize(colours, half, interpolation=cv2.INTER_AREA)
    area = lambda ids, room: small(cv2.dilate(polygon(shape, p[ids]), disc(room)))
    brows = area(BROW_R, 2.4) | area(BROW_L, 2.4)
    features = area(EYE_R, 4) | area(EYE_L, 4) | area(LIPS, 2) | brows
    on_face, inside_s = small(face > 0), small(inside)
    yy, xx = np.mgrid[0 : half[1], 0 : half[0]] / (S / 2)
    from_edge = cv2.distanceTransform(on_face.astype(np.uint8), cv2.DIST_L2, 5) / (S / 2)
    to_edge = cv2.distanceTransform((~on_face).astype(np.uint8), cv2.DIST_L2, 5) / (S / 2)
    eyes_y, mouth_y = p[[33, 263], 1].mean(), p[[61, 291], 1].mean()

    # Hair can only be above the eyes or near the sides, and it always reaches in from the edge.
    zone = (yy < eyes_y - 6) | ((yy < mouth_y) & (from_edge < 24)) | ((yy < mouth_y + 16) & (from_edge < 10))
    zone &= on_face & inside_s
    between = np.hypot(xx - p[9, 0], yy - p[9, 1]) < 7
    sure = on_face & inside_s & ~features & (~zone | between)
    around = inside_s & (to_edge < 24)
    # the folds of the eyelids are thin lines, too
    lids = features.copy()
    for ids in (BROW_R + EYE_R, BROW_L + EYE_L):
        lids |= area(np.array(ids)[cv2.convexHull(p[ids].astype(np.float32), returnPoints=False)[:, 0]], 2)
    line, strands = _lines(tiny, inside_s & ~lids)
    # brows and lashes are as dark as hair: paint them over before comparing colours
    plain = _smooth_fill(tiny.astype(np.float32), on_face & inside_s & ~features)
    work = np.where((features & on_face)[..., None], plain, tiny).clip(0, 255).astype(np.uint8)
    hairy = _hairiness(work, strands, sure, around & (to_edge > 1) & (yy < mouth_y + 12), around & ~sure & (yy < mouth_y + 20)) > 0.5
    hairy &= zone & ~features
    hair = cv2.morphologyEx(hairy.astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)) > 0
    hair = _parts(hair | (hairy & (from_edge < 2.5)), from_edge < 1.5, 15)

    # hair hangs in from outside: whatever lies beyond it, seen from the middle of the face, is hair too
    c = p[[33, 263, 4], :2].mean(0) * S / 2
    dy, dx = np.mgrid[0 : half[1], 0 : half[0]]
    turn = (np.degrees(np.arctan2(dy - c[1], dx - c[0])) % 360 * 2).astype(int) % 720
    away = np.hypot(dx - c[0], dy - c[1])

    def reach(mask, pick, empty):
        r = np.full(720, empty)
        pick.at(r, turn[mask], away[mask])
        return r

    start = reach(hair, np.minimum, np.inf)
    start = np.minimum(start, np.minimum(np.roll(start, 1), np.roll(start, -1)) + 2)
    brow_end = reach(brows & on_face, np.maximum, 0.0)
    start = _bridge(start, (brow_end > 0) & (np.minimum(start, reach(on_face, np.maximum, 0.0)) - brow_end < 5))
    hair |= zone & (~features | brows) & (away >= start[turn])
    hair = _grown(hair, 7) & (~features | (brows & (away >= start[turn] - 2)))
    # and single strands that hang from the hair or from the edge
    hair |= _parts(_grown((line > 8) & zone & ~lids, 3), hair | (from_edge < 2), 60)
    share = float((hair & on_face).sum() / max(1, on_face.sum()))
    if keep_hair:
        hair[:] = False

    missing = ~inside_s
    hole = (hair | missing) & _grown(on_face, 9)
    known = on_face & ~features & ~hair & ~missing
    core = _shrunk(known, 3)
    if core.sum() < 500 or not hole.any():
        return colours, share
    hole |= known & ~core & _grown(hole, 3)
    fill, rough = _stretch(tiny.astype(np.float32), core, hole | (on_face & ~core))
    # skin is never perfectly even: give the new skin as much variation as the rest of this face has
    grain = cv2.GaussianBlur(np.random.default_rng(5).normal(0, 1, shape).astype(np.float32), (0, 0), 2.2)
    fill = big(fill, cv2.INTER_CUBIC) * (1 + (grain / grain.std() * min(0.035, rough * 1.5))[..., None])
    keep = (big(features & ~hair, cv2.INTER_NEAREST) > 0) & inside
    cover = cv2.GaussianBlur(np.where(keep, 0, big(hole, cv2.INTER_LINEAR)).astype(np.float32), (0, 0), 2.5)[..., None]
    return np.clip(colours * (1 - cover) + fill * cover, 0, 255).astype(np.uint8), share
