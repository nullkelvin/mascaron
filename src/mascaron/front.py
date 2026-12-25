"""See a turned head from the front, and complete the side that the camera hardly saw.

When a head turns, its far cheek curves out of sight long before the ear, while the near one is seen in full. So turn
the landmarks to the front and compare each place with its twin on the other side. Where the photo shows the twin much
better, take the shape and the skin from there. The light stays that of the side it goes to."""

import cv2
import numpy as np
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

from .expression import fit
from .landmarks import BROW_L, BROW_R, CHIN, EYE_L, EYE_R, LIP_RINGS, LIPS, TOP, library, smoothstep
from .photo import CAMERA, FACE_H, HEIGHT, WIDTH, S
from .skin import disc, polygon

NOSTRILS = [98, 97, 2, 326, 327, 294, 278, 344, 440, 275, 4, 45, 220, 115, 48, 64]
DEPTH = 28.0  # where the landmarks' depth starts, in base pixels


def twins():
    """For each landmark, the one at the same place on the other side of the face."""
    lib = library()
    head = (lib["neutral"] + lib["offsets"]).astype(float)
    return cKDTree(head).query(head * [-1, 1, 1])[1]


def _seen_from(turn, twin):
    """How squarely each landmark's skin faces the camera, 0 (edge-on or hidden) to 1, on a head turned like this."""
    lib = library()
    head = (lib["neutral"] + lib["offsets"]).astype(float)
    tris = lib["triangles"].astype(int)
    a, b, c = (head[tris[:, i]] for i in range(3))
    flat = np.cross(b - a, c - a)
    outwards = a - [0, head[:, 1].mean(), head[:, 2].min() - np.ptp(head[:, 0]) / 2]
    flat *= np.sign((flat * outwards).sum(1))[:, None]
    n = np.zeros_like(head)
    for i in range(3):
        np.add.at(n, tris[:, i], flat)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
    near = [np.unique(tris[(tris == i).any(1)]) for i in range(len(head))]
    for _ in range(6):  # the broad shape counts, not every fold
        n = np.array([n[k].mean(0) if len(k) else n[i] for i, k in enumerate(near)])
        n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
    n = n + n[twin] * [-1, 1, 1]
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    return np.clip((n @ turn.T)[:, 2], 0, 1)


def face_front(colours, points, hollow, face):
    """-> colours, landmarks and hollows as if the photo had been taken from the front, how much of the face was completed (0 when
    nothing had to be), and the angles of the head in the photo."""
    k = 2000 / (points[CHIN, 1] - points[TOP, 1])
    middle = np.array([points[:468, 0].mean(), (points[TOP, 1] + points[CHIN, 1]) / 2, DEPTH])
    v = (points - middle) * k * [1, -1, -1]
    pose = fit(v[:468])
    twin = twins()
    seen = _seen_from(pose.turn, twin)
    worse = seen[twin] - seen
    borrow, paint = smoothstep((worse - 0.1) / 0.15), smoothstep((worse - 0.08) / 0.09)  # shape, and colour
    for w in (borrow, paint):
        w[EYE_R + EYE_L + LIP_RINGS] = 0  # eyes and lips are always seen well, and a little uneven in everyone
    if borrow.max() < 0.3:
        return colours, points, hollow, 0.0, pose.angles

    # to the front, along the photo's lines of sight; the nod stays, as one photo doesn't show it reliably
    v = np.c_[v[:, :2] * (1 - v[:, 2:] / CAMERA), v[:, 2]]
    pitch = np.radians(pose.angles[1])
    nod = np.array([[1, 0, 0], [0, np.cos(pitch), -np.sin(pitch)], [0, np.sin(pitch), np.cos(pitch)]])
    v = v @ (nod @ pose.turn.T).T
    # the plane between the two halves: the one that maps the well-seen middle of the face best onto itself
    trust = (np.minimum(seen, seen[twin]) ** 2)[:, None]
    for _ in range(3):
        a, b = v[:468], v[:468][twin] * [-1, 1, 1]
        ca, cb = (trust * a).sum(0) / trust.sum(), (trust * b).sum(0) / trust.sum()
        u, _, w = np.linalg.svd((trust * (a - ca)).T @ (b - cb))
        turn = u @ np.diag([1, 1, np.linalg.det(u @ w)]) @ w  # brings the mirrored face onto the face
        angle = np.arctan2(turn[0, 2], turn[2, 2]) / 2
        back = np.array([[np.cos(angle), 0, -np.sin(angle)], [0, 1, 0], [np.sin(angle), 0, np.cos(angle)]])
        v = v @ back.T
        a = v[:468]
        v[:, 0] -= (trust[:, 0] * (a[:, 0] + a[twin, 0])).sum() / (2 * trust.sum())
    borrow = borrow[:, None]
    v[:468] = v[:468] * (1 - borrow) + v[:468][twin] * [-1, 1, 1] * borrow

    v[:, :2] /= 1 - v[:, 2:] / CAMERA
    new = np.c_[v[:, 0], -v[:, 1], -v[:, 2]] * FACE_H / (v[TOP, 1] - v[CHIN, 1])
    new += [WIDTH / 2 - (new[:468, 0].min() + new[:468, 0].max()) / 2, HEIGHT / 2 - (new[:468, 1].min() + new[:468, 1].max()) / 2, DEPTH]

    # every pixel's place in the photo: its own, and that of its twin
    gy, gx = np.mgrid[0:HEIGHT, 0:WIDTH].astype(float)
    grid, size = np.c_[gx.ravel(), gy.ravel()], (WIDTH * S, HEIGHT * S)
    smooth = lambda values, loose: RBFInterpolator(new[:468, :2], values, kernel="thin_plate_spline", smoothing=loose)(grid).reshape(HEIGHT, WIDTH, -1).astype(np.float32)
    big = lambda m: cv2.warpAffine(m, np.float32([[S, 0, 0], [0, S, 0]]), size, flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
    padded = _pad(colours, face)

    def fetch(places):
        m = big(smooth(places, 2.0)) * S
        take = lambda img, how: cv2.remap(img, m[..., 0], m[..., 1], how, borderMode=cv2.BORDER_REPLICATE).astype(np.float32)
        return take(padded, cv2.INTER_CUBIC), take(hollow, cv2.INTER_LINEAR)

    (own, own_hollow), (other, other_hollow) = fetch(points[:468, :2]), fetch(points[:468][twin, :2])
    share = np.clip(big(smooth(paint[:, None], 5.0)[..., 0]), 0, 1)
    share = cv2.GaussianBlur(share, (0, 0), 2 * S)[..., None]
    front = cv2.erode(polygon(own.shape[:2], new[library()["oval"], :2]), disc(1.0)) > 0
    plain = front.copy()  # eyes, brows, lips and nostrils are dark by themselves, not for lack of light
    for ids, room in ((EYE_R, 6), (EYE_L, 6), (BROW_R, 4), (BROW_L, 4), (LIPS, 4), (NOSTRILS, 2)):
        plain &= cv2.dilate(polygon(front.shape, new[ids, :2]), disc(room)) == 0
    here, there = _light(own, plain, (1 - share[..., 0]) ** 2), _light(other, plain, np.ones(front.shape, np.float32))
    copy = np.minimum(other * np.clip(here / np.maximum(there, 1), 0.3, 3.0), here * 1.2)  # no glints that aren't there
    colours = own * (1 - share) + copy * share
    hollow = own_hollow * (1 - share[..., 0]) + other_hollow * share[..., 0]
    return np.clip(colours, 0, 255).astype(np.uint8), new, hollow, float(share[front].mean()), pose.angles


def _pad(img, face):
    """Carry the colours at the edge of the face on outwards, so that nothing from outside it gets in."""
    core = cv2.erode(face, disc(0.75))
    _, label = cv2.distanceTransformWithLabels((core == 0).astype(np.uint8), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
    ys, xs = np.nonzero(core)
    at = np.zeros(label.max() + 1, np.int64)
    at[label[ys, xs]] = np.arange(len(ys))
    out = img[ys, xs][at[label]]
    soft = cv2.GaussianBlur(out, (0, 0), S)
    return np.where(core[..., None] > 0, img, soft)


def _light(img, where, trust):
    """The broad light and shade of a picture, carried on into where it isn't trusted."""
    w = (where * trust).astype(np.float32)
    small = lambda m: cv2.resize(m, None, fx=0.25, fy=0.25, interpolation=cv2.INTER_AREA)
    a, b = small(img * w[..., None]), small(w)
    num, den = np.zeros_like(a), np.zeros(b.shape, np.float32)
    for sigma, weight in ((13, 1.0), (26, 0.03), (52, 0.002)):  # near light counts most; further away only where there is none nearer
        num += weight * cv2.GaussianBlur(a, (0, 0), sigma)
        den += weight * cv2.GaussianBlur(b, (0, 0), sigma)
    return cv2.resize(num / np.maximum(den, 1e-6)[..., None], img.shape[1::-1], interpolation=cv2.INTER_LINEAR)
