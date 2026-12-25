/// Turn a portrait photo into an animated 3D face made of dots.
///
/// ```dart
/// final face = await makeFace(await File('portrait.jpg').readAsBytes(), eyes: 'blue');
/// await File('ana.masc').writeAsBytes(face.masc);
/// ```
///
/// With the player, `package:mascaron`: `Player(Face.read(face.masc))`. The photo stays on the device.
library;

import 'dart:convert';
import 'dart:typed_data';

import 'src/native.dart' if (dart.library.js_interop) 'src/web.dart' as maker;

/// A finished face.
class MadeFace {
  MadeFace._(this.masc, Map<String, List<String>> text)
    : dots = int.parse(text['dots']!.first),
      height = int.parse(text['height']!.first),
      changes = List.unmodifiable(text['change'] ?? const []),
      notes = List.unmodifiable(text['note'] ?? const []);

  /// The bytes of a .masc file: save them, or hand them to `Face.read` of the player.
  final Uint8List masc;

  /// How many dots there are.
  final int dots;

  /// Height of the face in the photo, in pixels. 300 or more looks best.
  final int height;

  /// What was done to the photo, such as "took out the smile".
  final List<String> changes;

  /// What could be better, for whoever chose the photo.
  final List<String> notes;
}

/// Why a photo can't be turned into a face, in words for whoever chose the photo.
class MakerException implements Exception {
  const MakerException(this.message, {this.canForce = false});
  final String message;

  /// Whether the option `force` would make a face anyway.
  final bool canForce;

  @override
  String toString() => message;
}

/// Turns a [photo], the bytes of a JPEG, PNG or WebP file, into a face. Takes a few seconds, in an isolate of its own.
/// The same photo and options always give the same bytes.
///
/// [face]: which one, if the photo has several; 1 is the biggest. [eyes]: `blue`, `green`, `brown`, `hazel`, `grey`,
/// `amber`, or a colour such as `#3a7bd5`; as in the photo if null. [nose]: its size in small steps from -6 to 6.
/// [dots]: roughly how many visible dots, from 4,000 to 60,000. [keepHair]: don't paint skin over hair that falls on
/// the face. [keepExpression]: keep the photo's expression as the resting face. [force]: go on even if the photo
/// doesn't look suitable.
///
/// Throws a [MakerException] if the photo can't be turned into a face.
Future<MadeFace> makeFace(
  Uint8List photo, {
  String name = 'face',
  int face = 1,
  String? eyes,
  int nose = 0,
  int dots = 14000,
  bool keepHair = false,
  bool keepExpression = false,
  bool force = false,
}) => _make(photo, 0, 0, name, face, eyes, nose, dots, keepHair, keepExpression, force);

/// The same for pixels: 4 bytes each (red, green, blue, alpha), row by row, upright and in sRGB.
Future<MadeFace> makeFaceFromPixels(
  Uint8List rgba,
  int width,
  int height, {
  String name = 'face',
  int face = 1,
  String? eyes,
  int nose = 0,
  int dots = 14000,
  bool keepHair = false,
  bool keepExpression = false,
  bool force = false,
}) {
  if (width < 1 || height < 1 || rgba.length != width * height * 4) throw ArgumentError('Pixels need width x height x 4 bytes');
  return _make(rgba, width, height, name, face, eyes, nose, dots, keepHair, keepExpression, force);
}

Future<MadeFace> _make(Uint8List photo, int width, int height, String name, int face, String? eyes, int nose, int dots, bool keepHair, bool keepExpression, bool force) async {
  String line(String s) => s.replaceAll(RegExp(r'[\r\n]+'), ' ');
  final options = 'name=${line(name)}\nface=$face\nnose=$nose\ndots=$dots\nkeep_hair=$keepHair\nkeep_expression=$keepExpression\nforce=$force\n${eyes == null ? '' : 'eyes=${line(eyes)}\n'}';
  final (masc, said) = await maker.make(photo, width, height, options);
  final text = <String, List<String>>{};
  for (final l in const LineSplitter().convert(said)) {
    final at = l.indexOf('=');
    if (at > 0) (text[l.substring(0, at)] ??= []).add(l.substring(at + 1));
  }
  if (masc == null) throw MakerException(text['trouble']?.first ?? 'Something went wrong.', canForce: text['force']?.first == '1');
  return MadeFace._(masc, text);
}
