// The shared check, see maker/test/expected.txt:   maker/check.sh dart
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:mascaron_maker/mascaron_maker.dart';

void main(List<String> args) async {
  final home = args[0], expected = File('$home/maker/test/expected.txt').readAsLinesSync();
  void check(bool ok, String text) {
    if (!ok) throw StateError(text);
  }

  void same(String name, MadeFace face) {
    final sum = '$name ${sha256.convert(face.masc)}';
    check(expected.contains(sum), '$sum is not what is expected');
  }

  final photo = File('$home/tests/head.jpg').readAsBytesSync();
  final [plain, other] = await Future.wait([makeFace(photo), makeFace(photo, name: 'Ana', eyes: 'green', nose: -3, dots: 8000, keepHair: true, keepExpression: true)]);
  check(plain.dots > 14000 && plain.height > 400, 'dots and height');
  same('plain', plain);
  same('options', other);

  Future<MakerException> refused(Future<MadeFace> f) async {
    try {
      await f;
    } on MakerException catch (e) {
      return e;
    }
    throw StateError('should be refused');
  }

  final pixels = File('$home/maker/test/head.rgba').readAsBytesSync();
  final small = await refused(makeFaceFromPixels(pixels, 100, 100));
  check(small.canForce && small.message.contains('pixels tall'), '$small');
  final forced = await makeFaceFromPixels(pixels, 100, 100, force: true);
  check(forced.notes.length == 1, 'one note');
  same('pixels', forced);
  check(!(await refused(makeFace(photo.sublist(0, 3)))).canForce, 'no photo');
  print('Dart maker: same faces');
  exit(0);
}
