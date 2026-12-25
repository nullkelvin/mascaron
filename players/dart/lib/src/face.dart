import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

double clamp(double v, double a, double b) => v < a ? a : (v > b ? b : v);
double ramp(double t, double a, double b) {
  final k = clamp((t - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
}

class Program {
  Program(Map<String, dynamic> v)
      : constants = nums(v['constants']),
        once = ints(v['once']),
        out = ints(v['out']);
  final Float64List constants;
  final List<int> once, out;
}

class Expression extends Program {
  Expression(super.v)
      : moving = v['moving'],
        shapes = ints(v['shapes']);
  final bool moving;
  final List<int> shapes;
}

class Move extends Program {
  Move(super.v)
      : group = v['group'],
        seconds = (v['seconds'] as num).toDouble(),
        view = v['view'],
        slots = v['slots'],
        each = ints(v['each']);
  final String group;
  final double seconds;
  final bool view;
  final int slots;
  final List<int> each;
}

class Habit {
  Habit(Map<String, dynamic> v)
      : often = (v['often'] as num).toDouble(),
        from = (v['from'] as num).toDouble(),
        to = (v['to'] as num).toDouble(),
        left = nums(v['left']),
        right = nums(v['right']),
        sided = v['sided'],
        rest = v['rest'];
  final double often, from, to;
  final Float64List left, right;
  final bool sided, rest;
}

class MouthShape {
  MouthShape(Map<String, dynamic> v)
      : hold = (v['hold'] as num).toDouble(),
        pose = nums(v['pose']),
        to = nums(v['to']);
  final double hold;
  final Float64List pose, to;
}

Float64List nums(dynamic l) => Float64List.fromList([for (final x in l as List) (x as num).toDouble()]);
List<int> ints(dynamic l) => Int32List.fromList([for (final x in l as List) (x as num).round()]);

/// What a .masc file holds: the dots, the mesh they sit on, and how it moves.
class Face {
  Face._(Uint8List b) {
    final part = <String, Uint8List>{}, view = ByteData.sublistView(b);
    for (var i = 0; i < b.length;) {
      final n = view.getUint32(i + 4, Endian.little);
      part[ascii.decode(b.sublist(i, i + 4))] = Uint8List.sublistView(b, i + 8, i + 8 + n);
      i += 8 + n;
    }
    Float64List numbers(String name, [double scale = 1]) {
      final p = part[name]!, n = p[0] | p[1] << 8 | p[2] << 16 | p[3] << 24, stride = p[4], out = Float64List(n * stride);
      for (var c = 0, at = 5; c < stride; c++) {
        final steps = p[at++] == 1;
        for (var i = 0, v = 0; i < n; i++) {
          final x = p[at + i] | p[at + n + i] << 8;
          v = steps ? v + x & 65535 : x;
          out[i * stride + c] = (v > 32767 ? v - 65536 : v) / scale;
        }
        at += 2 * n;
      }
      return out;
    }

    final Map<String, dynamic> meta = jsonDecode(utf8.decode(part['META']!)), m = jsonDecode(utf8.decode(part['MOVE']!));
    name = meta['name'];
    count = meta['count'];
    groups = {for (final e in (meta['groups'] as Map).entries) e.key: ints(e.value)};
    contours = {for (final e in (meta['contours'] as Map).entries) e.key: ints(e.value)};
    tongue = meta['tongue'] == null ? null : ints(meta['tongue']);
    for (final s in ['R', 'L']) {
      final eye = meta['eyes'][s];
      balls.add(nums(eye['ball']));
      shadow.add(eye['shadow']);
      under.add(eye['under']);
    }
    positions = numbers('DOTP', 1000);
    colors = numbers('DOTC', 255);
    normals = numbers('DOTN', 100);
    sizes = numbers('DOTS', 100);
    bind = numbers('BIND');
    points = numbers('MESH', 1000);
    triangles = Int32List.fromList([for (final v in numbers('TRIS')) v.toInt()]);
    final counts = numbers('SHPN'), all = numbers('SHPS');
    for (var i = 0, at = 0; i < counts.length; i++) {
      final n = counts[i].toInt() * 4;
      pull.add(Float64List.sublistView(all, at, at + n));
      at += n;
    }
    shapes = (m['shapes'] as List).cast<String>();
    mouth = ints(m['mouth']);
    expressions = {for (final e in (m['expressions'] as Map).entries) e.key: Expression(e.value)};
    moves = {for (final e in (m['moves'] as Map).entries) e.key: Move(e.value)};
    habits = [for (final h in m['habits']) Habit(h)];
    visemes = [for (final v in m['visemes']) MouthShape(v)];
    tour = [for (final t in m['tour']) (t[0] as String, (t[1] as num).toDouble())];
    ipa = {for (final e in (m['ipa'] as Map).entries) e.key: nums(e.value)};
    names = m['names'];
    reading = m['reading'];
    text = m['text'];
  }

  /// Reads the bytes of a .masc file.
  factory Face.read(Uint8List b) => Face._(unpack(b, 'MASC', '.masc'));

  late final String name, text;
  late final int count;
  late final Float64List positions, colors, normals, sizes, bind, points;
  late final List<int> triangles, mouth;

  /// The first triangle of the tongue that hangs out, and how many it has. Null in faces from before 0.2.
  late final List<int>? tongue;
  final List<Float64List> pull = [], balls = [];
  final List<int> shadow = [], under = [];
  late final Map<String, List<int>> groups, contours;
  late final List<String> shapes;
  late final Map<String, Expression> expressions;
  late final Map<String, Move> moves;
  late final List<Habit> habits;
  late final List<MouthShape> visemes;
  late final List<(String, double)> tour;
  late final Map<String, Float64List> ipa;
  late final Map<String, dynamic> names, reading;
}

/// The content of a .masc or .lang file.
Uint8List unpack(Uint8List b, String sign, String kind) {
  if (b.length < 12 || String.fromCharCodes(b, 0, 4) != sign) throw FormatException('This is not a $kind file');
  if (b[4] != 1) throw FormatException('This $kind file has version ${b[4]}. This player reads version 1');
  final size = ByteData.sublistView(b).getUint32(8, Endian.little);
  if (size > 64000000) throw FormatException('This $kind file is too large');
  return _inflate(b, 12, size, FormatException('This $kind file is damaged'));
}

/// Unpacks raw DEFLATE. Written out so that it also works on the web.
Uint8List _inflate(Uint8List s, int at, int size, FormatException damaged) {
  final out = Uint8List(size);
  var n = 0, hold = 0, have = 0;
  int bits(int k) {
    while (have < k) {
      if (at >= s.length) throw damaged;
      hold |= s[at++] << have;
      have += 8;
    }
    final v = hold & (1 << k) - 1;
    hold >>= k;
    have -= k;
    return v;
  }

  (List<int>, List<int>) table(List<int> lengths) {
    final counts = List.filled(16, 0), first = List.filled(16, 0), symbols = List.filled(lengths.length, 0);
    for (final l in lengths) {
      counts[l]++;
    }
    counts[0] = 0;
    for (var i = 1; i < 16; i++) {
      first[i] = first[i - 1] + counts[i - 1];
    }
    for (var i = 0; i < lengths.length; i++) {
      if (lengths[i] > 0) symbols[first[lengths[i]]++] = i;
    }
    return (counts, symbols);
  }

  int symbol((List<int>, List<int>) t) {
    var code = 0, first = 0, index = 0;
    for (var l = 1; l < 16; l++) {
      code |= bits(1);
      final c = t.$1[l];
      if (code - c < first) return t.$2[index + code - first];
      index += c;
      first = first + c << 1;
      code <<= 1;
    }
    throw damaged;
  }

  const base = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258],
      extra = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
  const far = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
  const order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
  for (var last = false; !last;) {
    last = bits(1) == 1;
    final kind = bits(2);
    if (kind == 0) {
      hold = have = 0;
      final k = s[at] | s[at + 1] << 8;
      at += 4;
      out.setRange(n, n + k, s, at);
      n += k;
      at += k;
      continue;
    }
    late (List<int>, List<int>) letters, steps;
    if (kind == 1) {
      letters = table([
        for (var i = 0; i < 288; i++)
          i < 144
              ? 8
              : i < 256
                  ? 9
                  : i < 280
                      ? 7
                      : 8
      ]);
      steps = table(List.filled(30, 5));
    } else {
      final a = bits(5) + 257, b = bits(5) + 1, c = bits(4) + 4, l = List.filled(19, 0), all = <int>[];
      for (var i = 0; i < c; i++) {
        l[order[i]] = bits(3);
      }
      final t = table(l);
      while (all.length < a + b) {
        final k = symbol(t);
        if (k < 16) {
          all.add(k);
        } else {
          final v = k == 16 ? all.last : 0,
              times = k == 16
                  ? 3 + bits(2)
                  : k == 17
                      ? 3 + bits(3)
                      : 11 + bits(7);
          all.addAll(List.filled(times, v));
        }
      }
      letters = table(all.sublist(0, a));
      steps = table(all.sublist(a, a + b));
    }
    for (var k = symbol(letters); k != 256; k = symbol(letters)) {
      if (k < 256) {
        if (n >= size) throw damaged;
        out[n++] = k;
        continue;
      }
      final length = base[k - 257] + bits(extra[k - 257]), d = symbol(steps), back = far[d] + bits(math.max(0, (d >> 1) - 1));
      if (back > n || n + length > size) throw damaged;
      for (var i = 0; i < length; i++, n++) {
        out[n] = out[n - back];
      }
    }
  }
  if (n != size) throw damaged;
  return out;
}

double _calc(int what, double a, double b) => switch (what) {
      0 => a + b,
      1 => a - b,
      2 => a * b,
      3 => a / b,
      4 => a < b ? a : b,
      5 => a > b ? a : b,
      6 => a.abs(),
      7 => a.floorToDouble(),
      8 => math.sqrt(a),
      9 => math.sin(a),
      10 => math.cos(a),
      11 => math.exp(a),
      12 => math.pow(a > 0 ? a : 0, b).toDouble(),
      _ => a < b ? 1 : 0,
    };

/// Runs a small program for movement with plain numbers: the inputs, then the constants, then one result after another.
Float64List runOnce(Program p, List<double> inputs) {
  final from = inputs.length + p.constants.length, v = Float64List(from + p.once.length ~/ 3), o = p.once;
  v.setAll(0, inputs);
  v.setAll(inputs.length, p.constants);
  for (var i = 0, n = from; i < o.length; i += 3) {
    v[n++] = _calc(o[i], v[o[i + 1]], v[o[i + 2]]);
  }
  return v;
}

/// The same for every dot, whole lists at a time.
void runEach(Move m, Float64List v, List<Float64List> slots, int n) {
  final o = m.each;
  for (var i = 0; i < o.length; i += 4) {
    final d = slots[o[i + 1]], what = o[i];
    if (what == 14) {
      d.fillRange(0, n, v[o[i + 2]]);
      continue;
    }
    final a = slots[o[i + 2]], b = slots[o[i + 3]];
    for (var k = 0; k < n; k++) {
      d[k] = _calc(what, a[k], b[k]);
    }
  }
}
