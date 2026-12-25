"""Photo in, face data out."""

from dataclasses import dataclass

import numpy as np

from . import PhotoError
from .cheeks import find_cheeks
from .front import face_front
from .landmarks import EYE_L_LOW, EYE_L_UP, EYE_R_LOW, EYE_R_UP, library
from .outline import follow_jaw
from .photo import FACE_H, S, find_faces, find_landmarks, load, standardise
from .rig import Rig
from .skin import clean, disc, polygon
from .surface import Surface


@dataclass
class Options:
    name: str = "face"
    face: int = 1  # which face, when the photo has several; 1 is the biggest
    eyes: str | None = None
    nose: int = 0
    keep_hair: bool = False
    keep_expression: bool = False
    density: float = 1.0
    force: bool = False


def make(path, options=None):
    """-> (data, report). The same photo and options always give the same data."""
    import cv2

    o = options or Options()
    report = {"warnings": []}
    warn = report["warnings"].append
    img = load(path)
    boxes = find_faces(img)
    if not boxes:
        raise PhotoError("No face found. Use a photo that shows one face from the front.")
    if not 1 <= o.face <= len(boxes):
        raise PhotoError(f"The photo has {len(boxes)} face(s), so there is no face {o.face}.")
    if len(boxes) > 1 and o.face == 1:
        warn(f"{len(boxes)} faces found; using the biggest. Pick another with --face 2.")
    raw = find_landmarks(img, boxes[o.face - 1])
    colours, inside, points, photo_px = standardise(img, raw)
    height = FACE_H * photo_px
    report["face_height"] = height

    def stop(text):
        if not o.force:
            raise PhotoError(text + " Add --force to try anyway.")
        warn(text)

    if height < 70:
        stop(f"The face is only {height:.0f} pixels tall; it needs at least 70, and 300 or more looks best.")
    elif height < 160:
        warn(f"The face is only {height:.0f} pixels tall, so eyes and lips will be soft. 300 or more looks best.")
    open_ = [np.mean(points[low, 1] - points[up, 1]) / np.ptp(points[ends, 0]) for up, low, ends in ((EYE_R_UP, EYE_R_LOW, [33, 133]), (EYE_L_UP, EYE_L_LOW, [263, 362]))]
    if min(open_) < 0.11:
        stop("An eye looks closed. The photo needs both eyes open.")

    points, report["jaw_moved"] = follow_jaw(colours, inside, points)
    outline = library()["oval"]
    face = cv2.erode(polygon(colours.shape[:2], points[outline, :2]), disc(1.5))
    covered = float((inside & (face > 0)).sum() / (face > 0).sum())
    if covered < 0.8:
        stop(f"The photo cuts off {100 - covered * 100:.0f}% of the face.")
    colours, hair = clean(colours, inside, points, face, o.keep_hair)
    report["hair"], report["covered"] = hair, covered
    if hair > 0.3 and not o.keep_hair:
        warn(f"Hair or shadow covers about {hair * 100:.0f}% of the face; that part is painted in and may look plain.")

    hollow, colours = find_cheeks(colours, points, face)  # before the next step makes both cheeks alike
    report["hollow"] = float(hollow.max())
    colours, points, hollow, report["completed"], angles = face_front(colours, points, hollow, face)
    rig = Rig(Surface(colours, points, o.nose, hollow), o, report)
    report["angles"] = angles
    yaw = angles[0]  # looking up or down can't be measured reliably from one photo
    if abs(yaw) > 30:
        stop("The face is turned too far to the side. Use a photo from the front.")
    elif abs(yaw) > 14:
        warn("The face is turned to the side, so the cheek the camera didn't see is a copy of the other one. A photo from the front looks best.")
    return rig.data(), report
