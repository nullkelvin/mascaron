"""Mascaron: turn a portrait photo into an animated 3D face made of dots.

    import mascaron

    face = mascaron.make("portrait.jpg", eyes="blue")
    face.save("ana.masc")
"""

from .maker import Face, PhotoError, make, make_from_pixels

__version__ = "0.3.0"
__all__ = ["Face", "PhotoError", "make", "make_from_pixels"]
