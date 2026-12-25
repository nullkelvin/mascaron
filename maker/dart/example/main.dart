// dart run example/main.dart portrait.jpg ana.masc
import 'dart:io';

import 'package:mascaron_maker/mascaron_maker.dart';

void main(List<String> args) async {
  if (args.length != 2) return print('Usage: dart run example/main.dart <photo> <face.masc>');
  try {
    final face = await makeFace(await File(args[0]).readAsBytes());
    await File(args[1]).writeAsBytes(face.masc);
    print('${face.dots} dots from a face ${face.height} pixels tall');
    face.changes.forEach(print);
    face.notes.forEach(print);
  } on MakerException catch (e) {
    print(e.message);
  }
}
