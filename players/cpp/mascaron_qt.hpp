// A Qt widget that shows a face and keeps it moving.
//   auto *face = new MascaronWidget(mascaron::Face::load("ana.masc"));
//   face->player.mime("Hello!", "en");
#pragma once

#include <QElapsedTimer>
#include <QImage>
#include <QPainter>
#include <QTimer>
#include <QWidget>

#include "mascaron.hpp"

class MascaronWidget : public QWidget {
public:
    mascaron::Player player;

    explicit MascaronWidget(std::shared_ptr<const mascaron::Face> face, QWidget *parent = nullptr) : QWidget(parent), player(std::move(face)) {
        resize(480, 480);
        QObject::connect(&timer, &QTimer::timeout, this, [this] { player.step(clock.isValid() ? std::min(0.05, clock.nsecsElapsed() / 1e9) : 0.016); clock.start(); update(); });
    }

protected:
    void showEvent(QShowEvent *) override { clock.invalidate(); timer.start(16); }
    void hideEvent(QHideEvent *) override { timer.stop(); }
    void paintEvent(QPaintEvent *) override {
        const QSize s = (QSizeF(size()) * devicePixelRatioF()).toSize();
        if (s.isEmpty()) return;
        if (image.size() != s) image = QImage(s, QImage::Format_RGBA8888_Premultiplied);
        player.paint(s.width(), s.height(), image.bits());
        QPainter(this).drawImage(rect(), image);
    }

private:
    QTimer timer;
    QElapsedTimer clock;
    QImage image;
};
