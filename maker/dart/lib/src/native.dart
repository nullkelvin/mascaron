import 'dart:ffi';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

final class _Answer extends Struct {
  @Int()
  external int ok;
  external Pointer<Uint8> masc;
  @Size()
  external int size;
  external Pointer<Utf8> text;
}

// The C code that hook/build.dart builds
@Native<Pointer<_Answer> Function(Pointer<Uint8>, Size, Uint32, Uint32, Pointer<Utf8>)>(symbol: 'mascaron_make')
external Pointer<_Answer> _make(Pointer<Uint8> photo, int size, int width, int height, Pointer<Utf8> options);

@Native<Void Function(Pointer<_Answer>)>(symbol: 'mascaron_done')
external void _done(Pointer<_Answer> answer);

/// The .masc file, or null if there is none, and lines of name=value.
Future<(Uint8List?, String)> make(Uint8List photo, int width, int height, String options) => Isolate.run(() {
  final room = malloc<Uint8>(photo.length + 1), lines = options.toNativeUtf8();
  room.asTypedList(photo.length).setAll(0, photo);
  final a = _make(room, photo.length, width, height, lines);
  malloc
    ..free(room)
    ..free(lines);
  if (a == nullptr) throw OutOfMemoryError();
  try {
    return (a.ref.ok == 1 ? Uint8List.fromList(a.ref.masc.asTypedList(a.ref.size)) : null, a.ref.text.toDartString());
  } finally {
    _done(a);
  }
});
