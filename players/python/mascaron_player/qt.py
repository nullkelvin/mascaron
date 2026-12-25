"""A Qt widget that shows a face and keeps it moving. Works with PySide6 and PyQt6.

    app = QApplication([])
    face = MascaronWidget(Player(load("ana.masc")))
    face.show(); face.player.mime("Hello!", "en")
    app.exec()
"""

import time

try:
    from PySide6.QtCore import QTimer
    from PySide6.QtGui import QImage, QPainter
    from PySide6.QtWidgets import QWidget
except ImportError:
    from PyQt6.QtCore import QTimer
    from PyQt6.QtGui import QImage, QPainter
    from PyQt6.QtWidgets import QWidget


class MascaronWidget(QWidget):
    """The dots are worked out at `detail` times the size of the widget; less is faster."""

    def __init__(self, player, parent=None, detail=1.0):
        super().__init__(parent)
        self.player, self.detail, self._last = player, detail, None
        self.resize(400, 400)
        self._timer = QTimer(self)
        self._timer.timeout.connect(self._tick)

    def showEvent(self, event):
        self._last = None
        self._timer.start(16)

    def hideEvent(self, event):
        self._timer.stop()

    def _tick(self):
        now = time.monotonic()
        self.player.step(0.016 if self._last is None else min(0.05, now - self._last))
        self._last = now
        self.update()

    def paintEvent(self, event):
        w, h = max(1, round(self.width() * self.detail)), max(1, round(self.height() * self.detail))
        pixels = self.player.paint(w, h)
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        painter.drawImage(self.rect(), QImage(pixels.data, w, h, w * 4, QImage.Format.Format_RGBA8888_Premultiplied))
        painter.end()
