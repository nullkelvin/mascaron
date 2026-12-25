"""Landmark numbers (MediaPipe Face Mesh) and the bundled library."""

from functools import lru_cache
from pathlib import Path

import numpy as np

# "R" and "L" are the person's own right and left, so R is on the left of the picture.
EYE_R_UP, EYE_R_LOW = [246, 161, 160, 159, 158, 157, 173], [7, 163, 144, 145, 153, 154, 155]
EYE_L_UP, EYE_L_LOW = [466, 388, 387, 386, 385, 384, 398], [249, 390, 373, 374, 380, 381, 382]
LIP_UP, LIP_LOW = [191, 80, 81, 82, 13, 312, 311, 310, 415], [95, 88, 178, 87, 14, 317, 402, 318, 324]
EYE_R = [33, *EYE_R_UP, 133, *EYE_R_LOW[::-1]]
EYE_L = [263, *EYE_L_UP, 362, *EYE_L_LOW[::-1]]
MOUTH = [78, *LIP_UP, 308, *LIP_LOW[::-1]]
LIPS = [61, 185, 40, 39, 37, 0, 267, 269, 270, 409, 291, 375, 321, 405, 314, 17, 84, 181, 91, 146]
BROW_R, BROW_L = [70, 63, 105, 66, 107, 55, 65, 52, 53, 46], [300, 293, 334, 296, 336, 285, 295, 282, 283, 276]
IRIS_R, IRIS_L = 468, 473
TOP, CHIN = 10, 152
LIP_RINGS = [95, 88, 178, 87, 14, 317, 402, 318, 324, 96, 89, 179, 86, 15, 316, 403, 319, 325, 77, 90, 180, 85, 16, 315, 404, 320, 307,
             146, 91, 181, 84, 17, 314, 405, 321, 375, 191, 80, 81, 82, 13, 312, 311, 310, 415, 183, 42, 41, 38, 12, 268, 271, 272, 407,
             184, 74, 73, 72, 11, 302, 303, 304, 408, 185, 40, 39, 37, 0, 267, 269, 270, 409, 61, 291]  # fmt: skip


def smoothstep(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


@lru_cache
def library():
    with np.load(Path(__file__).parent / "data" / "library.npz") as z:
        return {k: z[k] for k in z.files}
