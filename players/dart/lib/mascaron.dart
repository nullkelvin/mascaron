/// A living face made of dots for Flutter.
library;

import 'dart:async';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'src/face.dart';
import 'src/player.dart';

export 'player.dart';

/// Loads a .masc file from the assets of the app.
Future<Face> loadFace(String asset) async => Face.read(Uint8List.sublistView(await rootBundle.load(asset)));

/// Loads a .lang file from the assets of the app, for [Player.learn].
Future<Uint8List> loadLanguage(String asset) async => Uint8List.sublistView(await rootBundle.load(asset));

/// Shows a face and keeps it moving. Keep the [player] and tell it what to do.
class MascaronFace extends StatefulWidget {
  const MascaronFace(this.player, {super.key});
  final Player player;

  @override
  State<MascaronFace> createState() => _MascaronFaceState();
}

class _MascaronFaceState extends State<MascaronFace> with SingleTickerProviderStateMixin {
  late final Ticker _ticker = createTicker(_tick);
  Duration _last = Duration.zero;
  Size _size = Size.zero;
  double _scale = 1;
  ui.Image? _image;
  Uint8List? _pixels;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    _ticker.start();
  }

  void _tick(Duration now) {
    widget.player.step(min(0.05, (now - _last).inMicroseconds / 1e6));
    _last = now;
    final w = (_size.width * _scale).round(), h = (_size.height * _scale).round();
    if (_busy || w < 1 || h < 1) return; // the last picture is still on its way to the screen
    _busy = true;
    if (_pixels?.length != w * h * 4) _pixels = Uint8List(w * h * 4);
    ui.decodeImageFromPixels(widget.player.paint(w, h, _pixels), w, h, ui.PixelFormat.rgba8888, (image) {
      _busy = false;
      if (!mounted) return image.dispose();
      setState(() {
        _image?.dispose();
        _image = image;
      });
    });
  }

  @override
  void dispose() {
    _ticker.dispose();
    _image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, box) {
        _size = box.biggest.isFinite ? box.biggest : const Size(320, 320);
        _scale = MediaQuery.devicePixelRatioOf(context);
        return Semantics(label: 'A face made of dots', image: true, child: SizedBox.fromSize(size: _size, child: RawImage(image: _image, fit: BoxFit.fill)));
      });
}
