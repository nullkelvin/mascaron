"""Find the face in a photo and lay it upright on a canvas of standard size."""

import contextlib
import io
import os

import cv2
import numpy as np
import pillow_heif
from PIL import Image, ImageCms, ImageOps

from . import PhotoError
from .landmarks import CHIN, TOP

# All later steps work in "base pixels", in which every face is FACE_H tall. Colours are kept S times finer.
FACE_H, WIDTH, HEIGHT, S = 167.0, 260, 240, 4
# The viewer looks at the face from this far away. The photo was also taken from somewhere: without care the face would get
# two perspectives, one on top of the other, with a bigger nose and a narrower jaw. So every dot is put on the line of
# sight that it has in the photo, and seen from the front the face matches the photo.
CAMERA = 5200.0


@contextlib.contextmanager
def _quiet():
    """MediaPipe writes its start-up notes straight to the terminal; keep them out."""
    keep, null = os.dup(2), os.open(os.devnull, os.O_WRONLY)
    os.dup2(null, 2)
    try:
        yield
    finally:
        os.dup2(keep, 2)
        os.close(keep)
        os.close(null)


def load(path):
    """Read a photo as upright 8-bit BGR in sRGB."""
    pillow_heif.register_heif_opener()  # iPhone photos
    try:
        im = Image.open(path)
        im.load()
    except FileNotFoundError:
        raise PhotoError(f"There is no file at {path}")
    except Exception as e:
        raise PhotoError(f"Can't read {path} as an image ({e})")
    im = ImageOps.exif_transpose(im)
    profile = im.info.get("icc_profile")
    if im.mode in ("RGBA", "LA", "P"):
        im = im.convert("RGBA")
        im = Image.alpha_composite(Image.new("RGBA", im.size, (128, 128, 128, 255)), im)
    elif profile and im.mode == "RGB":
        try:
            im = ImageCms.profileToProfile(im, ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile("sRGB"))
        except Exception:
            pass  # an odd profile: use the colours as they are
    return cv2.cvtColor(np.asarray(im.convert("RGB")), cv2.COLOR_RGB2BGR)


def _shrunk(img, limit):
    f = min(1.0, limit / max(img.shape[:2]))
    return (cv2.resize(img, None, fx=f, fy=f, interpolation=cv2.INTER_AREA) if f < 1 else img), f


@_quiet()
def find_faces(img):
    """Boxes (centre x, centre y, size) in photo pixels, biggest first."""
    import mediapipe as mp

    small, f = _shrunk(img, 1280)
    h, w = small.shape[:2]
    for margin in (0.0, 0.3, 0.6, 1.0):  # tight crops need some room around the face
        m = int(margin * max(h, w))
        padded = cv2.cvtColor(cv2.copyMakeBorder(small, m, m, m, m, cv2.BORDER_REPLICATE), cv2.COLOR_BGR2RGB)
        H, W = padded.shape[:2]
        for model in (1, 0):
            with mp.solutions.face_detection.FaceDetection(model_selection=model, min_detection_confidence=0.5) as finder:
                found = finder.process(padded).detections or []
            boxes = []
            for d in found:
                b = d.location_data.relative_bounding_box
                boxes.append(((b.xmin + b.width / 2) * W - m, (b.ymin + b.height / 2) * H - m, max(b.width * W, b.height * H)))
            if boxes:
                return sorted((tuple(v / f for v in b) for b in boxes), key=lambda b: -b[2])
    return []


def _place(img, matrix, size, border=cv2.BORDER_REPLICATE):
    """Warp with a 2x3 photo->canvas matrix, averaging properly when the photo is larger than the canvas."""
    scale = np.hypot(matrix[0, 0], matrix[1, 0])
    f = min(1.0, scale)
    if f < 1:
        small = cv2.resize(img, None, fx=f, fy=f, interpolation=cv2.INTER_AREA)
        fx, fy = small.shape[1] / img.shape[1], small.shape[0] / img.shape[0]
        # pixel centres: photo = (canvas + .5) / f - .5
        matrix = matrix @ np.array([[1 / fx, 0, 0.5 / fx - 0.5], [0, 1 / fy, 0.5 / fy - 0.5], [0, 0, 1]])
        img = small
    return cv2.warpAffine(img, matrix, size, flags=cv2.INTER_LANCZOS4 if scale > 1 else cv2.INTER_CUBIC, borderMode=border)


def _matrix(centre, angle, scale, target):
    c, s = np.cos(angle) * scale, np.sin(angle) * scale
    return np.array([[c, -s, target[0] - c * centre[0] + s * centre[1]], [s, c, target[1] - s * centre[0] - c * centre[1]]])


def _mesh(finder, img, centre, angle, scale, side=640):
    m = _matrix(centre, angle, scale, (side / 2, side / 2))
    found = finder.process(cv2.cvtColor(_place(img, m, (side, side)), cv2.COLOR_BGR2RGB)).multi_face_landmarks
    if not found:
        return None
    p = np.array([[q.x * side, q.y * side, q.z * side] for q in found[0].landmark])
    back = np.linalg.inv(np.vstack([m, [0, 0, 1]]))
    return np.c_[np.c_[p[:, :2], np.ones(len(p))] @ back[:2].T, p[:, 2] / scale]


@_quiet()
def find_landmarks(img, box):
    """478 landmarks in photo pixels (z in the same unit). Averages several looks, which steadies the result."""
    import mediapipe as mp

    cx, cy, size = box
    with mp.solutions.face_mesh.FaceMesh(static_image_mode=True, refine_landmarks=True, max_num_faces=1, min_detection_confidence=0.1) as finder:
        for zoom in (300, 220, 380):
            p = _mesh(finder, img, (cx, cy), 0.0, zoom / size)
            if p is not None:
                break
        else:
            raise PhotoError("Found a face, but not its features. Is it turned away or covered?")
        looks = []
        angle, h, mid = _upright(p)
        for turn, zoom, dx, dy in ((0, 340, 0, 0), (0.06, 330, 0.02, 0), (-0.06, 330, -0.02, 0), (0, 370, 0, 0.02), (0, 310, 0, -0.02)):
            q = _mesh(finder, img, (mid[0] + dx * h, mid[1] + dy * h), angle + turn, zoom / h)
            if q is not None:
                looks.append(q)
    return np.mean(looks, 0) if looks else p


def _upright(p):
    """Angle that levels the eyes, face height, and face centre."""
    eyes = p[[263, 362], :2].mean(0) - p[[33, 133], :2].mean(0)
    angle = -np.arctan2(eyes[1], eyes[0])
    return angle, np.linalg.norm(p[CHIN, :2] - p[TOP, :2]), p[:468, :2].mean(0)


def standardise(img, p):
    """-> colours (BGR, S x finer), mask of what the photo really covers, landmarks in base pixels, photo pixels per base pixel."""
    angle, _, _ = _upright(p)
    turn = np.array([[np.cos(angle), -np.sin(angle)], [np.sin(angle), np.cos(angle)]])
    q = p[:, :2] @ turn.T
    height = q[CHIN, 1] - q[TOP, 1]
    if height <= 0:
        raise PhotoError("The face seems to be upside down.")
    lo, hi = p[:468, :2].min(0), p[:468, :2].max(0)
    scale = FACE_H / height
    base = _matrix((lo + hi) / 2, angle, scale, (WIDTH / 2, HEIGHT / 2))
    fine = base * S
    size = (WIDTH * S, HEIGHT * S)
    colours = _place(img, fine, size)
    inside = cv2.warpAffine(np.full(img.shape[:2], 255, np.uint8), fine, size, flags=cv2.INTER_NEAREST, borderValue=0)
    inside = cv2.erode(inside, np.ones((9, 9), np.uint8), borderValue=0) > 0
    points = np.c_[np.c_[p[:, :2], np.ones(len(p))] @ base.T, p[:, 2] * scale]
    colours = cv2.bilateralFilter(colours, 7, 18, 5)
    colours = cv2.addWeighted(colours, 1.45, cv2.GaussianBlur(colours, (0, 0), 1.5 * S), -0.45, 0)
    return colours, inside, points, 1 / scale
