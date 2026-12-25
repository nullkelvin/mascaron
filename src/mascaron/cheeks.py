"""Hollows under the cheekbones, and the cheekbones themselves.

Landmarks don't describe them, so the depth surface has smooth cheeks. The photo shows them only as soft shading, and
that also comes from the light. So first work out the light: the one that best explains how bright a smooth face like
this one is, all over. What is darker than that on both cheeks is a hollow. One-sided shadows don't count."""

import cv2
import numpy as np
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

from .landmarks import BROW_L, BROW_R, EYE_L, EYE_R, LIPS, library, smoothstep
from .photo import HEIGHT, WIDTH
from .skin import disc, polygon
from .surface import depth_sheet

DEEPEST = 5.0  # base pixels, about 5 mm on a real face
FULL = 0.032  # how much darker than explained a hollow has to be for that
TRACE = 0.006  # less than this is not a hollow, just uneven skin
DARKER, LIGHTER = 17.0, 2.5  # soft shading drowns between dots, so make it this much stronger
PLAIN = 0.05  # a face with hollows darker than this shows them by itself: leave its shading as it is


def _small(img):
    return cv2.resize(img.astype(np.float32), (WIDTH, HEIGHT), interpolation=cv2.INTER_AREA)


def _slope(z):
    z = cv2.GaussianBlur(z, (0, 0), 3)
    n = np.stack([cv2.Sobel(z, cv2.CV_32F, 1, 0) / 8, -cv2.Sobel(z, cv2.CV_32F, 0, 1) / 8, np.ones_like(z)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def _unexplained(bright, z, skin):
    """How much lighter (+) or darker (-) the skin is than a smooth face of this shape would be in the light of this photo."""
    x, y, w = np.moveaxis(_slope(z), -1, 0)
    # any soft light on a matt surface is close to a sum of these nine
    light = np.stack([np.ones_like(x), x, y, w, x * y, x * w, y * w, x * x - y * y, 3 * w * w - 1], -1)
    a, seen = light[skin], np.clip(bright[skin], 0.02, 1) ** 2.2
    trust = np.ones(len(seen))
    for _ in range(12):  # shadows, freckles and shine count less in each round
        k = np.linalg.solve((a * trust[:, None]).T @ a + np.eye(9) * 1e-4 * len(seen), (a * trust[:, None]).T @ seen)
        model = np.maximum(a @ k, 0.02)
        trust = 1 / (1 + (np.log(seen / model) / 0.25) ** 2) / np.maximum(model, 0.05) ** 2
    return (np.log(np.clip(bright, 0.02, 1)) - np.log(np.maximum(light @ k, 0.02)) / 2.2) * skin


def find_cheeks(colours, points, face):
    """-> depth to add (base pixels, canvas size) and the colours with that shade made stronger."""
    p, lib, shape = points[:468, :2], library(), face.shape
    marks = np.zeros(shape, np.uint8)
    for ids, room in ((EYE_R, 5), (EYE_L, 5), (BROW_R, 3), (BROW_L, 3), (LIPS, 3)):
        marks |= cv2.dilate(polygon(shape, p[ids]), disc(room))
    on_face = _small(face > 0) > 0.99
    skin = on_face & (_small(marks > 0) < 0.01)
    # in red light blush and freckles nearly disappear, but shade doesn't
    rest = _unexplained(_small(colours[..., 2]) / 255, _small(depth_sheet(points)), skin)
    part = skin.astype(np.float32)
    rest = cv2.GaussianBlur(rest.astype(np.float32), (0, 0), 4) / np.maximum(cv2.GaussianBlur(part, (0, 0), 4), 0.05) * on_face

    # the same place on the other side of the face
    head = (lib["neutral"] + lib["offsets"]).astype(float)
    twin = cKDTree(head).query(head * [-1, 1, 1])[1]
    gy, gx = np.mgrid[0:HEIGHT, 0:WIDTH].astype(float)
    there = RBFInterpolator(p, p[twin], smoothing=20.0, neighbors=60)(np.c_[gx.ravel(), gy.ravel()]).reshape(HEIGHT, WIDTH, 2).astype(np.float32)
    other = cv2.remap(rest, there[..., 0], there[..., 1], cv2.INTER_LINEAR)
    both = np.where(rest * other > 0, np.sign(rest) * np.minimum(np.abs(rest), np.abs(other)), 0).astype(np.float32)

    # cheeks: below the eyes, well beside the mouth, and not lower than it
    eyes_y, mouth_y = p[[145, 374], 1].mean(), p[[61, 291], 1].mean()
    middle = np.interp(gy, [p[6, 1], p[2, 1], p[152, 1]], [p[6, 0], p[2, 0], p[152, 0]])
    wide = np.where(gx < middle, p[4, 0] - p[61, 0], p[291, 0] - p[4, 0])
    beside = smoothstep((np.abs(gx - middle) / np.maximum(wide, 1) - 1.0) / 0.5)
    zone = smoothstep((gy - eyes_y - 10) / 14) * smoothstep((mouth_y + 12 - gy) / 14) * beside
    both = cv2.GaussianBlur((both * zone).astype(np.float32), (0, 0), 4)
    both = np.sign(both) * np.clip(np.abs(both) - TRACE, 0, None)
    big = lambda m: cv2.resize(m.astype(np.float32), shape[::-1], interpolation=cv2.INTER_CUBIC)
    depth = DEEPEST * np.tanh(np.clip(-both, 0, None) / FULL * 1.2)
    tone = np.exp(np.where(both < 0, DARKER, LIGHTER) * np.clip(both, -0.03, 0.03) * np.exp(-((both.min() / PLAIN) ** 4)))
    tone = big(cv2.GaussianBlur(tone.astype(np.float32), (0, 0), 1.5))[..., None]
    return big(depth), np.clip(colours * tone, 0, 255).astype(np.uint8)
