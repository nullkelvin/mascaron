import 'dart:math';
import 'dart:typed_data';

import 'face.dart';
import 'reader.dart';

const _camera = 5.2, _lookX = 0.46, _lookY = 0.4, _perDot = 8;

/// The colours of the dots: one colour, those of the photo, or by depth.
enum DotMode { mono, photo, depth }

class _Lid {
  _Lid(this.side, this.hold);
  final String side;
  final double hold;
  double at = 0;
}

class _Act {
  _Act(this.move, this.way, this.length);
  final Move move;
  final String way;
  final double length;
  double t = 0, clock = 0, speed = 1;
}

class _Small {
  _Small(this.hold, this.rise, this.fall, this.size, this.pose, this.nod);
  final double hold, rise, fall, size, nod;
  final Float64List pose;
  double at = 0;
}

/// Moves a face over time. Call [step] for every frame, then [paint].
class Player {
  /// The same [seed], from 1 to 2147483646, gives the same blinks and small movements.
  Player(this.face, {int? seed, this.mode = DotMode.mono, this.background})
      : reader = Reader(face),
        _s = face.shapes.length,
        _n = face.count,
        _seed = seed ?? 1 + Random().nextInt(2147483645) {
    pos = Float64List.fromList(face.positions);
    visible = Float64List(_n)..fillRange(0, _n, 1);
    light = Float64List(_n)..fillRange(0, _n, 1);
    _base = Float64List(_s);
    _weights = Float64List(_s);
    _cur = Float64List.fromList(face.points);
    _light0 = _lit();
    for (var i = 0; i < 12; i++) {
      _phase[i] = _between(0, 6.28);
    }
    _lifeNext = _between(0.8, 1.8);
    _lifeShift = _between(1.5, 3);
    _part = Uint8List(_n); // 1: lid shadow, 2: the clean eyeball under it
    for (var k = 0; k < 2; k++) {
      final g = face.groups[k == 0 ? 'eyeR' : 'eyeL']!;
      _part.fillRange(g[0], g[0] + face.shadow[k], 1);
      _part.fillRange(g[0] + g[1] - face.under[k], g[0] + g[1], 2);
    }
    final r = face.balls[0], l = face.balls[1];
    _middle = [(r[0] + l[0]) / 2000, (r[1] + l[1]) / 2000, 0.35];
    _apart = (l[0] - r[0]) / 2000;
    _flatten();
    final c = face.colors;
    _own = Float64List.fromList([for (var i = 0; i < _n; i++) c[i * 3] * 0.3 + c[i * 3 + 1] * 0.59 + c[i * 3 + 2] * 0.11]);
    final bright = [for (var i = 0; i < face.groups['skin']![1]; i += 7) _own[i]]..sort();
    _lift = clamp(0.66 / max(0.05, bright[(bright.length * 0.8).toInt()]), 0.85, 2.6);
    _rotation(0, 0, 0, turnedBy);
  }

  final Face face;
  final Reader reader;
  DotMode mode;

  /// Colours from 0 to 1. A background of null is see-through.
  List<double> mono = [0.80, 0.93, 0.92], near = [1, 0.80, 0.62], far = [0.16, 0.36, 0.44];
  List<double>? background;

  /// A colour halfway between [near] and [far] for depth mode, or null for none.
  List<double>? mid;
  double zoom = 1, dotSize = 1, idle = 1;
  bool sway = true, blinks = true, glances = true;

  /// The names that [express] takes.
  late final List<String> expressions = [...face.expressions.keys];

  /// The names for [enter], [exit] and [animate].
  late final List<String> animations = [...face.moves.keys];

  final int _s, _n;
  int _seed;
  late final Float64List pos, visible, light, _base, _weights, _cur, _light0, _own;
  final Float64List turnedBy = Float64List(9), _head = Float64List(3), _eyes = Float64List(3), _swayed = Float64List(2);
  late final Float64List _flatU, _flatV;
  late final Uint8List _part;
  late final List<double> _middle;
  late final double _apart, _lift;
  double _yaw = 0, _pitch = 0, _clock = 0, _since = 0, _tourLeft = 0, _lineAt = 0, _heard = 0, _quiet = 0, _nextBlink = 1.8, _nextGlance = 1.2, _aspect = 1;
  List<double>? _back, _lookAt, _spot;
  Float64List? _custom, _held;
  List<double> _glance = [0, 0], _seat = [0, 0, 0];
  bool _touched = false, _loop = false, _hearing = false, _gone = false, _covered = false;
  String _expression = 'neutral';
  int _tour = -1;
  Line? _line;
  double Function()? _sound;
  List<_Lid> _lids = [];
  _Act? _act, _waiting;
  double _lifeT = 0;
  late double _lifeNext, _lifeShift;
  final Float64List _phase = Float64List(12), _at = Float64List(3), _speed = Float64List(3);
  List<_Small> _running = [];
  final List<Float64List> _slots = [];
  Float64List _dots = Float64List(0);
  List<int> _order = [];

  int _shape(String name) => face.shapes.indexOf(name);
  late final int _blinkL = _shape('blinkL'),
      _blinkR = _shape('blinkR'),
      _lidsUp = _shape('lidsUp'),
      _lidsDown = _shape('lidsDown'),
      _mouthClose = _shape('mouthClose'),
      _jawOpen = _shape('jawOpen'),
      _lipsShut = _shape('lipsShut'),
      _lowerLipUp = _shape('lowerLipUp'),
      _tongueShow = _shape('tongueShow');
  late final List<int> _wide = _both('eyeWide'), _smile = _both('smile'), _sneer = _both('sneer'), _inner = _both('browInner'), _outer = _both('browOuter');
  List<int> _both(String name) => [_shape('${name}L'), _shape('${name}R')];
  double _random() => (_seed = _seed * 48271 % 2147483647) / 2147483647;
  double _between(double a, double b) => a + _random() * (b - a);

  // ---- What you can tell it

  /// An expression: see [expressions]. It stays until the next one, also while the face talks.
  void express(String name) {
    if (!expressions.contains(name)) throw ArgumentError('Unknown expression "$name". Try: ${expressions.join(', ')}');
    if (_tour >= 0 || _loop) stop();
    _begin(name);
  }

  /// Shows what the face can do: 'auto' goes through everything, 'talk' repeats a sample speech.
  void demo([String name = 'auto']) {
    if (name != 'auto' && name != 'talk') throw ArgumentError('Unknown demo "$name". Try: auto, talk');
    stop();
    if (name == 'talk') {
      _speech();
    } else {
      _tour = 0;
      _perform();
    }
  }

  void _begin(String name) {
    _expression = name;
    _custom = null;
    _since = 0;
  }

  void _speech() {
    _begin('neutral');
    _line = reader.cues(reader.ipa(face.text, 'en'), 1);
    _lineAt = 0;
    _loop = true;
  }

  void _perform() {
    final (name, seconds) = face.tour[_tour];
    _tourLeft = seconds;
    _hush();
    name == 'talk' ? _speech() : _begin(name);
  }

  /// Your own mix of shapes, such as {'smile': 0.6, 'browOuterL': 1}.
  void shape(Map<String, double> mix) {
    express('neutral');
    final c = _custom = Float64List(_s);
    mix.forEach((name, v) {
      final i = _shape(name), found = (i >= 0 ? [i] : _both(name)).where((j) => j >= 0);
      if (found.isEmpty) throw ArgumentError('Unknown shape "$name"');
      for (final j in found) {
        c[j] += v;
      }
    });
  }

  void blink() => _lids.add(_Lid('both', 0.05));

  /// 'left' or 'right', as the person sees it.
  void wink([String side = 'right']) => _lids.add(_Lid(side, 0.28));

  /// Turns the eyes: right and up, -1 to 1.
  void look(double x, double y) {
    _spot = null;
    _lookAt = [clamp(x, -1.2, 1.2), clamp(y, -1.2, 1.2)];
    _since = 0;
  }

  /// Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves.
  void follow(double x, double y) {
    _lookAt = null;
    _spot = [x, y];
  }

  /// The eyes wander by themselves again, after [look] or [follow].
  void lookAround() {
    if (_lookAt != null) _since = 0;
    _lookAt = _spot = null;
  }

  static void _add(Float64List to, Float64List pairs, double k) {
    for (var i = 0; i < pairs.length; i += 2) {
      to[pairs[i].toInt()] += pairs[i + 1] * k;
    }
  }

  /// Holds one of the 22 mouth shapes, for live speech.
  void viseme(int id, [double strength = 1]) {
    if (_tour >= 0 || _loop) express('neutral');
    _hush();
    _since = 0;
    final v = face.visemes[id], h = _held = Float64List(_s);
    _add(h, v.pose, strength * (v.to.isEmpty ? 1 : 0.5));
    _add(h, v.to, strength * 0.5);
  }

  /// Lets go of the mouth shape.
  void releaseMouth() => _held = null;

  /// The number of a mouth shape from a name such as 'PP' or a phonetic letter.
  int visemeOf(String name) => face.names[name.toLowerCase()] ?? face.ipa[name]?[0].toInt() ?? (throw ArgumentError('Unknown viseme "$name"'));

  /// Moves the lips with a voice: sounds with their times in seconds, as speech synthesizers give them, in order.
  /// A sound is a mouth shape, 0 to 21 or a name such as 'PP', or phonetic text: one letter, a whole word, or marks and pauses between them.
  /// With a [clock], a function that says how far your sound is in seconds, the lips follow it, wait for it, and pause and end with it.
  void speak(List<(Object, double)> timed, {double length = 0, double Function()? clock}) {
    _talk(reader.timed(timed, length));
    _sound = clock;
  }

  /// Adds a language to [mime], from the bytes of a .lang file. Returns its code.
  String learn(Uint8List file) => reader.learn(file);

  /// The languages that [mime] can read now. English is always there.
  List<String> get languages => [...reader.languages.keys];

  /// Moves the lips to a text, without a sound. For a voice use [speak] or [mimeAlong]. The language is 'en' or one from [learn], or 'ipa' for any language in the phonetic alphabet.
  void mime(String text, [String lang = 'auto', double rate = 1]) => _talk(reader.cues(lang == 'ipa' ? text : reader.ipa(text, lang), rate));

  /// Moves the lips to a text along with a voice that doesn't tell the times that [speak] needs: its [length] in seconds, if you know it, and a [clock] as for [speak].
  void mimeAlong(String text, String lang, {double length = 0, double Function()? clock}) {
    _talk(reader.cues(lang == 'ipa' ? text : reader.ipa(text, lang), 1).fit(length));
    _sound = clock;
  }

  void _talk(Line l) {
    if (_tour >= 0 || _loop) express('neutral');
    _hush();
    _held = null;
    _line = l;
    _lineAt = _heard = _quiet = 0;
  }

  void _hush() {
    _line = null;
    _sound = null;
    _loop = false;
  }

  /// Ends the speech, a held mouth shape or a demo.
  void stop() {
    _hush();
    _held = null;
    _tour = -1;
  }

  bool get speaking => _line != null;

  /// How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face.
  double get mouthOpen => clamp(_weights[_jawOpen] - _weights[_mouthClose], 0, 1);

  /// How strong a shape is now, by the names that [shape] takes. Without L or R it is the average of both sides.
  double weight(String name) {
    final i = _shape(name), both = i >= 0 ? [i] : _both(name);
    if (both.any((j) => j < 0)) throw ArgumentError('Unknown shape "$name"');
    return both.fold(0.0, (s, j) => s + _weights[j]) / both.length;
  }

  /// Turns the head: left and right, up and down, in radians.
  void turn(double yaw, [double pitch = 0, bool smoothly = true]) {
    final to = [clamp(yaw, -1.15, 1.15), clamp(pitch, -0.7, 0.7)];
    _touched = true;
    _back = smoothly ? to : null;
    _since = 0;
    if (!smoothly) {
      _yaw = to[0];
      _pitch = to[1];
    }
  }

  /// The dots arrive, leave or play in place: see [animations].
  void enter([String name = 'gather', double? seconds]) => _start(name, 'enter', seconds);
  void exit([String name = 'burst', double? seconds]) {
    if (!_leaving) _start(name, 'exit', seconds);
  }

  void animate(String name, [double? seconds]) {
    final way = face.moves[name]?.group ?? 'fun';
    if (way != 'enter' && _leaving) _start('dissolve', 'enter', 0.5);
    _start(name, way, seconds);
  }

  bool get _leaving {
    final a = _waiting ?? _act;
    return a == null ? _gone : a.way == 'exit';
  }

  void _start(String name, String way, double? seconds) {
    final m = face.moves[name];
    if (m == null) throw ArgumentError('Unknown animation "$name". Try: ${animations.join(', ')}');
    final next = _Act(m, way, seconds ?? m.seconds), a = _act;
    if (a == null) {
      _run(next);
    } else {
      _waiting = next;
      a.speed = max(a.speed, (a.length - a.t) / 0.3);
    }
  }

  void _run(_Act a) {
    _act = a;
    _gone = a.way == 'exit';
  }

  // ---- One moment further

  /// Moves everything on by some seconds.
  void step(double dt) {
    final a = _act;
    if (a != null) {
      a.t += dt * a.speed;
      a.clock += dt;
      if (a.t >= a.length) {
        final next = _waiting;
        _act = _waiting = null;
        if (next != null) _run(next);
      }
    }
    final b = _back;
    if (sway && !_touched) {
      _clock += dt;
      _yaw += (sin(_clock * 0.55) * 0.5 - _yaw) * min(1, dt * 3);
      _pitch += (sin(_clock * 0.37) * 0.1 - _pitch) * min(1, dt * 3);
    } else if (b != null) {
      final k = 1 - exp(-dt * 5);
      _yaw += (b[0] - _yaw) * k;
      _pitch += (b[1] - _pitch) * k;
      if ((b[0] - _yaw).abs() + (b[1] - _pitch).abs() < 1e-3) _back = null;
    }
    _behave(dt);
    _deform(1 - exp(-dt * 45));
  }

  int _mouthAt(double t, Float64List out) {
    // neighbouring shapes blend, firm ones win
    var total = 0.0, stress = 0;
    for (final c in _line!.list) {
      if (c.to < t - 0.16) continue;
      if (c.from > t + 0.16) break;
      final v = face.visemes[c.id],
          d = t < c.from
              ? c.from - t
              : t > c.to
                  ? t - c.to
                  : 0.0;
      final w = v.hold * exp(-(d / 0.05) * (d / 0.05)), g = v.to.isEmpty ? 0.0 : clamp(((t - c.from) / max(1e-9, c.to - c.from) - 0.3) / 0.5, 0, 1);
      _add(out, v.pose, (1 - g) * c.strength * w);
      _add(out, v.to, g * c.strength * w);
      total += w;
      if (d == 0 && c.stress > 0) stress = c.stress;
    }
    if (total < 0.02) {
      out.fillRange(0, _s, 0);
      out[_lipsShut] = 0.4;
      return 0;
    }
    for (var i = 0; i < _s; i++) {
      out[i] /= max(total, 0.6);
    }
    return stress;
  }

  double _drift(int i) => 0.55 * sin(_lifeT * 0.43 + _phase[i]) + 0.3 * sin(_lifeT * 0.97 + _phase[i + 4]) + 0.15 * sin(_lifeT * 2.2 + _phase[i + 8]);

  // Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
  bool _living(double dt, double strength, bool quiet, Float64List target, Float64List head) {
    _lifeT += dt;
    var blink = false, nod = 0.0;
    if ((_lifeShift -= dt) <= 0) {
      final to = [_between(-0.085, 0.085), _between(-0.045, 0.05), _between(-0.06, 0.06)];
      blink = (to[0] - _seat[0]).abs() > 0.07 && _random() < 0.6;
      _seat = to;
      _lifeShift = _between(2.2, 6.5);
    }
    for (var i = 0; i < 3; i++) {
      _speed[i] += ((_seat[i] - _at[i]) * 14 - _speed[i] * 6.4) * dt;
      _at[i] += _speed[i] * dt;
    }
    final breath = sin(_lifeT * 1.55 + 0.35 * sin(_lifeT * 0.31));
    if ((_lifeNext -= dt) <= 0) {
      final able = [
        for (final h in face.habits)
          if (!(quiet && h.rest)) h
      ];
      var r = _random() * able.fold(0.0, (a, h) => a + h.often), h = able[0];
      for (final x in able) {
        if ((r -= x.often) <= 0) {
          h = x;
          break;
        }
      }
      final hold = _between(h.from, h.to), rise = _between(0.14, 0.32), fall = _between(0.3, 0.7), size = _between(0.65, 1.2), pose = h.sided && _random() >= 0.5 ? h.right : h.left;
      _running.add(_Small(hold, rise, fall, size, pose, _between(-0.012, 0.018)));
      _lifeNext = _between(0.7, 3.4);
      if (_random() < 0.2) _lifeNext += 2;
    }
    for (var k = 0; k < 2; k++) {
      target[_sneer[k]] += 0.05 * max(0, breath) * strength;
      target[_inner[k]] += (0.05 + 0.05 * _drift(3)) * strength;
      target[_outer[k]] += (0.05 + 0.05 * _drift(2)) * strength;
    }
    for (final h in _running) {
      h.at += dt;
      final k = ramp(h.at, 0, h.rise) * (1 - ramp(h.at, h.rise + h.hold, h.rise + h.hold + h.fall)) * h.size;
      _add(target, h.pose, k * strength);
      nod += h.nod * k;
    }
    _running = [
      for (final h in _running)
        if (h.at < h.rise + h.hold + h.fall) h
    ];
    head[0] = (_at[0] + 0.02 * _drift(0)) * strength;
    head[1] = (_at[1] + 0.012 * _drift(1) + 0.007 * breath + nod) * strength;
    head[2] = (_at[2] + 0.014 * _drift(2)) * strength;
    return blink;
  }

  // How far the line is: by its own time, or as far as its sound.
  void _hear(double dt) {
    final line = _line!, sound = _sound;
    _hearing = true;
    if (sound == null) {
      _lineAt += dt;
    } else {
      final told = sound(), now = told > 0 ? told : 0.0;
      if (now != _heard) {
        if (now == 0) return _hush(); // back at the start: the sound has ended
        _heard = _lineAt = now;
        _quiet = 0;
      } else if (now > 0 && (_quiet += dt) < 0.25) {
        _lineAt += dt; // many players only tell their place now and then
      }
      _hearing = now > 0 && _quiet < 0.25; // waiting, paused or over: the mouth rests
      if (now > 0 && !_hearing && (line.list.isEmpty || now > line.list.last.from - 0.3)) return _hush();
    }
    if (_lineAt >= line.length) _loop ? _lineAt = 0 : _hush();
  }

  void _behave(double dt) {
    _since += dt;
    if (_tour >= 0 && (_tourLeft -= dt) <= 0) {
      _tour = (_tour + 1) % face.tour.length;
      _perform();
    }
    final e = face.expressions[_expression]!, moving = e.moving && _custom == null, target = Float64List(_s), turn = Float64List(3);
    List<double>? look;
    if (_custom != null) {
      target.setAll(0, _custom!);
    } else {
      final v = runOnce(e, [_since]), n = e.shapes.length, o = e.out;
      for (var i = 0; i < n; i++) {
        target[e.shapes[i]] = v[o[i]];
      }
      for (var i = 0; i < 3; i++) {
        turn[i] = o[n + i] < 0 ? 0 : v[o[n + i]];
      }
      if (o[n + 3] >= 0) look = [v[o[n + 3]], v[o[n + 4]]];
    }
    if (_line != null) _hear(dt);
    final talks = _line != null && _hearing, busy = talks || _held != null || _custom != null || _expression != 'neutral';
    var quick = moving ? 20.0 : 9.0, said = _held, stress = 0;
    if (talks) stress = _mouthAt(_lineAt + 0.02, said = Float64List(_s));
    if (said != null) {
      for (var i = 0; i < _s; i++) {
        target[i] = target[i] * 0.6 + said[i];
      }
      quick = 55;
    }
    if (talks) {
      final s = _lineAt, beat = stress == 2 ? 1 : 0;
      for (var k = 0; k < 2; k++) {
        target[_outer[k]] += 0.05 + 0.25 * beat;
        target[_inner[k]] += 0.05 + 0.18 * beat;
      }
      turn[0] += 0.05 * sin(s * 1.1) + 0.02 * sin(s * 2.7);
      turn[1] += 0.035 * sin(s * 2.1) + (stress > 0 ? 0.012 : 0);
      turn[2] += 0.03 * sin(s * 0.8);
    }
    final drift = Float64List(3);
    if (idle > 0) {
      final strength = min(2.0, idle) *
              (talks
                  ? 0.7
                  : moving
                      ? 0.4
                      : _expression == 'neutral' || _custom != null
                          ? 1
                          : 0.75),
          extra = Float64List(_s),
          now = _living(dt, strength, busy, extra, drift);
      final tone = talks ? 1.0 : 1 + 0.07 * strength * _drift(1);
      for (var i = 0; i < _s; i++) {
        target[i] = target[i] * tone + extra[i];
      }
      for (var i = 0; i < 3; i++) {
        turn[i] += drift[i];
      }
      if (now && blinks) {
        blink();
        _nextBlink = max(_nextBlink, 1.2);
      }
    }
    if (blinks && (_nextBlink -= dt) <= 0) {
      blink();
      _nextBlink = _random() < 0.15 ? 0.35 : 2 + _random() * 3.5;
    }
    var shutL = 0.0, shutR = 0.0, squeeze = 0.0, left = false;
    _lids = _lids.where((l) {
      l.at += dt;
      final end = 0.075 + l.hold,
          v = l.at < 0.075
              ? l.at / 0.075
              : l.at < end
                  ? 1.0
                  : 1 - (l.at - end) / 0.15;
      if (v <= 0 && l.at > end) return false;
      final k = v * v * (3 - 2 * v);
      if (l.side == 'left') {
        left = true;
      } else {
        shutR = max(shutR, k);
      }
      if (l.side != 'right') shutL = max(shutL, k);
      if (l.side != 'both') squeeze = max(squeeze, k);
      return true;
    }).toList();
    if (glances && (_nextGlance -= dt) <= 0) {
      final away = _random() < (talks ? 0.45 : 0.25), side = _random() < 0.5 ? -1 : 1, x = _random(), y = _random();
      _glance = away ? [side * (0.25 + x * 0.3), (y - 0.4) * 0.4] : [(x - 0.5) * 0.1, (y - 0.5) * 0.08];
      _nextGlance = away ? 0.4 + _random() * 0.8 : 0.7 + _random() * 2.4;
    }
    if (talks) look = null;
    final wander = glances ? _glance : const [0.0, 0.0], rolling = _expression == 'eyeroll' && look != null && sqrt(look[0] * look[0] + look[1] * look[1]) > 0.02;
    final goal = _spot != null && !rolling ? _eyesTo(_spot!) : null; // eyes (2), how much they meet, body (2)
    final gaze = [
      for (var i = 0; i < 2; i++)
        goal != null
            ? goal[i] + wander[i] * 0.06
            : _lookAt != null
                ? _lookAt![i]
                : look != null
                    ? look[i] + wander[i] * 0.15
                    : wander[i]
    ];
    for (var i = 0; i < 2; i++) {
      _swayed[i] += (drift[i] - _swayed[i]) * (1 - exp(-dt * 5));
    }
    if (goal == null && _lookAt == null) {
      gaze[0] -= _swayed[0] / _lookX;
      gaze[1] += _swayed[1] / _lookY;
    }
    if (goal != null) {
      turn[0] += clamp(goal[3] * 0.3, -0.4, 0.4);
      turn[1] -= clamp(goal[4] * 0.3, -0.3, 0.3);
    }
    _eyes[2] += ((goal?[2] ?? 0) - _eyes[2]) * (1 - exp(-dt * 12));
    final jump = 1 - exp(-dt * (_expression == 'eyeroll' || _expression == 'bored' ? 16 : 32));
    _eyes[0] += (gaze[0] - _eyes[0]) * jump;
    _eyes[1] += (gaze[1] - _eyes[1]) * jump;
    if (squeeze > 0) target[_smile[left ? 0 : 1]] += 0.4 * squeeze;
    target[_lidsUp] = max(0, _eyes[1]) * 0.9;
    target[_lidsDown] = max(0, -_eyes[1]) * (goal != null ? 0.42 : 0.9);
    final ease = 1 - exp(-dt * quick), soft = 1 - exp(-dt * 9), w = _weights;
    for (var i = 0; i < _s; i++) {
      final lid = i == _blinkL || i == _blinkR;
      _base[i] += (target[i] - _base[i]) *
          (i == _lidsUp || i == _lidsDown
              ? jump
              : face.mouth[i] == 1 || lid && moving
                  ? ease
                  : soft);
      w[i] = lid ? max(_base[i], i == _blinkL ? shutL : shutR) : _base[i];
    }
    w[_mouthClose] = w[_jawOpen] * clamp(max(w[_lipsShut], w[_lowerLipUp]), 0, 1); // lips that have to meet do so whatever the jaw is doing
    w[_wide[0]] *= 1 - shutL;
    w[_wide[1]] *= 1 - shutR;
    w[_lidsUp] *= 1 - max(shutL, shutR);
    w[_lidsDown] *= 1 - max(max(w[_blinkL], w[_blinkR]), 0);
    for (var i = 0; i < 3; i++) {
      _head[i] += (turn[i] - _head[i]) * (1 - exp(-dt * (moving && _since > 0.5 ? 14 : 5)));
    }
  }

  static double _soft(double v, double m) {
    final k = (v / m).abs(), t = (k - 0.7) / 0.4;
    return v.sign * (k < 0.7 ? k : 0.7 + 0.4 * (1 - 2 / (exp(2 * t) + 1)));
  }

  List<double> _eyesTo(List<double> spot) {
    final fit = min(1, _aspect / 0.98), s = (_camera - 1.5) / (_camera * zoom * 0.76 * fit), goal = [spot[0] * _aspect * s, spot[1] * s, 1.5], p = _middle, r = Float64List(9), a = <double>[];
    for (var k = 0; k < 2; k++) {
      k == 0 ? _rotation(_yaw + _head[0], _pitch + _head[1], _head[2], r) : _rotation(_yaw, _pitch, 0, r);
      final d = [for (var i = 0; i < 3; i++) goal[i] - (r[i] * p[0] + r[3 + i] * p[1] + r[6 + i] * p[2])],
          v = [for (var i = 0; i < 3; i++) r[i * 3] * d[0] + r[i * 3 + 1] * d[1] + r[i * 3 + 2] * d[2]],
          z = max(0.05, v[2]);
      a.addAll([atan2(v[0], z), atan2(v[1], sqrt(v[0] * v[0] + z * z))]);
    }
    final x = goal[0] - p[0], y = goal[1] - p[1], z = 1.5 - p[2];
    return [_soft(a[0], _lookX), _soft(a[1], _lookY), 0.3 * atan2(_apart, sqrt(x * x + y * y + z * z)) / _lookX, a[2], a[3]];
  }

  // Column by column: tilt, then turn, then nod.
  static void _rotation(double yaw, double pitch, double roll, Float64List r) {
    final cy = cos(yaw), sy = sin(yaw), cp = cos(pitch), sp = sin(pitch), cr = cos(roll), sr = sin(roll);
    r.setAll(0, [cy * cr, sp * sy * cr + cp * sr, -cp * sy * cr + sp * sr, -cy * sr, -sp * sy * sr + cp * cr, cp * sy * sr + sp * cr, sy, -sp * cy, cp * cy]);
  }

  // ---- The mesh moves, the dots follow

  Float64List _lit() {
    // light on each control point
    final c = _cur, n = Float64List(c.length), out = Float64List(c.length ~/ 3), t = face.triangles;
    for (var i = 0; i < t.length; i += 3) {
      final a = t[i] * 3, b = t[i + 1] * 3, d = t[i + 2] * 3;
      final ux = c[b] - c[a], uy = c[b + 1] - c[a + 1], uz = c[b + 2] - c[a + 2], vx = c[d] - c[a], vy = c[d + 1] - c[a + 1], vz = c[d + 2] - c[a + 2];
      var x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
      if (z < 0) {
        x = -x;
        y = -y;
        z = -z;
      }
      for (final j in [a, b, d]) {
        n[j] += x;
        n[j + 1] += y;
        n[j + 2] += z;
      }
    }
    for (var i = 0; i < out.length; i++) {
      final x = n[i * 3], y = n[i * 3 + 1], z = n[i * 3 + 2], l = sqrt(x * x + y * y + z * z);
      out[i] = (x * -0.42 + y * 0.5 + z * 0.76) / (l == 0 ? 1 : l);
    }
    return out;
  }

  void _deform(double k) {
    final rest = face.points, c = _cur, w = _weights, b = face.bind, p = face.positions, t = face.triangles, r = turnedBy;
    c.setAll(0, rest);
    for (var s = 0; s < _s; s++) {
      if (w[s].abs() < 0.002) continue;
      final m = face.pull[s], v = w[s] / 1000;
      for (var i = 0; i < m.length; i += 4) {
        final q = m[i].toInt() * 3;
        c[q] += m[i + 1] * v;
        c[q + 1] += m[i + 2] * v;
        c[q + 2] += m[i + 3] * v;
      }
    }
    final now = _lit(), was = _light0;
    for (var i = 0; i < _n; i++) {
      final f = b[i * 3].toInt() * 3, a = t[f], e = t[f + 1], d = t[f + 2], v = b[i * 3 + 1] / 100, q = b[i * 3 + 2] / 100, u = 1 - v - q;
      for (var j = 0; j < 3; j++) {
        pos[i * 3 + j] = p[i * 3 + j] + u * (c[a * 3 + j] - rest[a * 3 + j]) + v * (c[e * 3 + j] - rest[e * 3 + j]) + q * (c[d * 3 + j] - rest[d * 3 + j]);
      }
      light[i] = clamp(1 + 1.1 * (u * (now[a] - was[a]) + v * (now[e] - was[e]) + q * (now[d] - was[d])), 0.5, 1.35);
    }
    _turnEye(0, _eyes[0] + _eyes[2]);
    _turnEye(1, _eyes[0] - _eyes[2]);
    for (var s = 0; s < 2; s++) {
      final g = face.groups[s == 0 ? 'lidR' : 'lidL']!;
      visible.fillRange(g[0], g[0] + g[1], clamp((w[s == 0 ? _blinkR : _blinkL] + 0.7 * w[_lidsDown] - 0.15) / 0.5, 0, 1));
    }
    // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
    _rotation(_yaw + _head[0], _pitch + _head[1], _head[2], r);
    final turned = clamp((sqrt(_eyes[0] * _eyes[0] + _eyes[1] * _eyes[1]) - 0.1) / 0.15, 0, 1);
    // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
    final tongue = face.tongue, skin = face.groups['skin']!, lips = face.contours['mouth']!;
    final out = tongue != null && _tongueShow >= 0 && w[_tongueShow] > 0.01 ? w[_tongueShow] : 0.0;
    var low = lips[0];
    for (final q in lips) {
      if (c[q * 3 + 1] < c[low * 3 + 1]) low = q;
    }
    final front = c[low * 3 + 2];
    for (final name in const ['eyeR', 'eyeL', 'mouth']) {
      final ring = face.contours[name]!, g = face.groups[name]!, m = ring.length, xs = Float64List(m), ys = Float64List(m);
      for (var i = 0; i < m; i++) {
        final q = ring[i] * 3, s = _camera / (_camera - (r[2] * c[q] + r[5] * c[q + 1] + r[8] * c[q + 2]));
        xs[i] = (r[0] * c[q] + r[3] * c[q + 1] + r[6] * c[q + 2]) * s;
        ys[i] = (r[1] * c[q] + r[4] * c[q + 1] + r[7] * c[q + 2]) * s;
      }
      for (var i = g[0]; i < g[0] + g[1]; i++) {
        final q = i * 3, s = _camera / (_camera - (r[2] * pos[q] + r[5] * pos[q + 1] + r[8] * pos[q + 2]));
        final x = (r[0] * pos[q] + r[3] * pos[q + 1] + r[6] * pos[q + 2]) * s, y = (r[1] * pos[q] + r[4] * pos[q + 1] + r[7] * pos[q + 2]) * s;
        var inside = false;
        for (var a = 0, b = m - 1; a < m; b = a++) {
          if ((ys[a] > y) != (ys[b] > y) && x < (xs[b] - xs[a]) * (y - ys[a]) / (ys[b] - ys[a]) + xs[a]) inside = !inside;
        }
        var show = inside ? 1.0 : 0.0;
        if (tongue != null && b[i * 3] >= tongue[0]) {
          show = inside || pos[i * 3 + 2] > front ? min(1.0, out) : 0.0;
        } else if (_part[i] != 0) {
          show *= _part[i] == 1 ? 1 - turned : turned;
        }
        visible[i] += (show - visible[i]) * k;
      }
    }
    if (out > 0) {
      _cover(k, front, skin, tongue!);
    } else if (_covered) {
      visible.fillRange(skin[0], skin[0] + skin[1], 1);
    }
    _covered = out > 0;
  }

  void _cover(double k, double front, List<int> skin, List<int> tongue) {
    // hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
    final r = turnedBy, c = _cur, t = face.triangles;
    final parts = <Float64List>[]; // for each corner x, y, depth, and how far it is in front of the face; then the size
    for (var f = tongue[0]; f < tongue[0] + tongue[1]; f++) {
      final q = Float64List(13);
      for (var j = 0; j < 3; j++) {
        final p = t[f * 3 + j] * 3, z = r[2] * c[p] + r[5] * c[p + 1] + r[8] * c[p + 2], s = _camera / (_camera - z);
        q[j * 4] = (r[0] * c[p] + r[3] * c[p + 1] + r[6] * c[p + 2]) * s;
        q[j * 4 + 1] = (r[1] * c[p] + r[4] * c[p + 1] + r[7] * c[p + 2]) * s;
        q[j * 4 + 2] = z;
        q[j * 4 + 3] = c[p + 2];
      }
      q[12] = (q[4] - q[0]) * (q[9] - q[1]) - (q[8] - q[0]) * (q[5] - q[1]);
      if (q[12].abs() > 1e-9) parts.add(q);
    }
    for (var i = skin[0]; i < skin[0] + skin[1]; i++) {
      final p = i * 3, z = r[2] * pos[p] + r[5] * pos[p + 1] + r[8] * pos[p + 2], s = _camera / (_camera - z);
      final x0 = (r[0] * pos[p] + r[3] * pos[p + 1] + r[6] * pos[p + 2]) * s, y0 = (r[1] * pos[p] + r[4] * pos[p + 1] + r[7] * pos[p + 2]) * s;
      var shown = 1.0;
      for (final q in parts) {
        final x = x0 - q[0], y = y0 - q[1], v = (x * (q[9] - q[1]) - (q[8] - q[0]) * y) / q[12], u = ((q[4] - q[0]) * y - x * (q[5] - q[1])) / q[12];
        if (v < -0.25 || u < -0.25 || v + u > 1.25) continue;
        if (z < q[2] + v * (q[6] - q[2]) + u * (q[10] - q[2]) && q[3] + v * (q[7] - q[3]) + u * (q[11] - q[3]) > front) {
          shown = 0;
          break;
        }
      }
      visible[i] += (shown - visible[i]) * k;
    }
  }

  void _turnEye(int side, double x0) {
    // every eyeball dot sits on a ball that turns behind the lids
    final g = face.groups[side == 0 ? 'eyeR' : 'eyeL']!, ball = face.balls[side], p = face.positions, bx = ball[0] / 1000, by = ball[1] / 1000, r = ball[2] / 1000;
    final a = x0 * _lookX, b = _eyes[1] * _lookY, ca = cos(a), sa = sin(a), cb = cos(b), sb = sin(b);
    for (var i = g[0] * 3; i < (g[0] + g[1]) * 3; i += 3) {
      final x = (p[i] - bx) / r, y = (p[i + 1] - by) / r, z = sqrt(max(0, 1 - x * x - y * y)), y1 = y * cb + z * sb, z1 = z * cb - y * sb;
      pos[i] = p[i] + r * (x * ca + z1 * sa - x);
      pos[i + 1] = p[i + 1] + r * (y1 - y);
      pos[i + 2] = p[i + 2] + r * (z1 * ca - x * sa - z);
    }
  }

  // For some animations: the face pulled out to a flat square.
  void _flatten() {
    final p = face.positions, lo = Float64List(48), hi = Float64List(48);
    _flatU = Float64List(_n);
    _flatV = Float64List(_n);
    var low = 1e9, high = -1e9;
    for (var i = 0; i < _n; i++) {
      low = min(low, p[i * 3 + 1]);
      high = max(high, p[i * 3 + 1]);
    }
    for (var i = 0; i < _n; i++) {
      final r = min(47, ((p[i * 3 + 1] - low) / (high - low) * 48).toInt());
      lo[r] = min(lo[r], p[i * 3]);
      hi[r] = max(hi[r], p[i * 3]);
    }
    for (var i = 0; i < _n; i++) {
      final y = (p[i * 3 + 1] - low) / (high - low), f = clamp(y * 48 - 0.5, 0, 48 - 1.001), r = f.toInt(), a = lo[r] + (lo[r + 1] - lo[r]) * (f - r), b = hi[r] + (hi[r + 1] - hi[r]) * (f - r);
      _flatU[i] = clamp((p[i * 3] - a) / max(0.05, b - a) * 2 - 1, -1, 1);
      _flatV[i] = y * 2 - 1;
    }
  }

  // ---- The picture

  /// Works out the dots for a picture of this size and returns how many there are. Read them with [dot].
  int dots(int width, int height) {
    _aspect = width / height;
    final act = _act;
    if (_gone && act == null) return 0;
    final r = turnedBy,
        colors = face.colors,
        f = face.normals,
        fit = min(1.0, _aspect / 0.98),
        tall = 1 / (0.76 * zoom * fit),
        px = 0.92 * fit * zoom * height * dotSize,
        scale = 0.76 * fit * zoom,
        half = mid ?? [for (var j = 0; j < 3; j++) (near[j] + far[j]) / 2],
        m = act?.move,
        s = _slots;
    if (act != null && m != null) {
      final k = act.length > 0 ? min(1.0, act.t / act.length) : 1.0, v = runOnce(m, [act.way == 'enter' ? 1 - k : k, act.clock, tall * _aspect, tall]);
      while (s.length < m.slots) {
        s.add(Float64List(_n));
      }
      for (var i = 0; i < _n; i++) {
        var x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = f[i * 3], b = f[i * 3 + 1], c = f[i * 3 + 2];
        s[6][i] = x;
        s[7][i] = y;
        if (m.view) {
          (x, y, z) = (r[0] * x + r[3] * y + r[6] * z, r[1] * x + r[4] * y + r[7] * z, r[2] * x + r[5] * y + r[8] * z);
          (a, b, c) = (r[0] * a + r[3] * b + r[6] * c, r[1] * a + r[4] * b + r[7] * c, r[2] * a + r[5] * b + r[8] * c);
        }
        s[0][i] = x;
        s[1][i] = y;
        s[2][i] = z;
        s[3][i] = a;
        s[4][i] = b;
        s[5][i] = c;
        s[8][i] = i * 0.61803398875 % 1;
        s[9][i] = i * 0.7548776662 % 1;
        s[10][i] = i * 0.5698402910 % 1;
        s[11][i] = _flatU[i];
        s[12][i] = _flatV[i];
      }
      runEach(m, v, s, _n);
    }
    if (_dots.length < _n * _perDot) {
      _dots = Float64List(_n * _perDot);
      _depth = Float64List(_n);
    }
    final out = _dots, g = Float64List(15);
    var n = 0;
    for (var i = 0; i < _n; i++) {
      final alive = visible[i];
      if (alive < 0.05) continue;
      var x = pos[i * 3], y = pos[i * 3 + 1], z = pos[i * 3 + 2], a = f[i * 3], b = f[i * 3 + 1], c = f[i * 3 + 2], fade = 1.0, glow = 0.0, grow = 1.0, loose = 0.0, dyed = 0.0, even = 0.0;
      final deep = z;
      if (m != null) {
        for (var j = 0; j < 15; j++) {
          g[j] = m.out[j] >= 0
              ? s[m.out[j]][i]
              : j < 6
                  ? s[j][i]
                  : j == 6 || j == 8 || j > 11
                      ? 1
                      : 0;
        }
        x = g[0];
        y = g[1];
        z = g[2];
        a = g[3];
        b = g[4];
        c = g[5];
        fade = g[6];
        glow = g[7];
        grow = g[8];
        loose = g[9];
        dyed = g[10];
        even = g[11];
      }
      if (m == null || !m.view) {
        final t = x, u = y, q = a, h = b;
        x = r[0] * t + r[3] * u + r[6] * z;
        y = r[1] * t + r[4] * u + r[7] * z;
        z = r[2] * t + r[5] * u + r[8] * z;
        a = r[0] * q + r[3] * h + r[6] * c;
        b = r[1] * q + r[4] * h + r[7] * c;
        c = r[2] * q + r[5] * h + r[8] * c;
      }
      final w = _camera - z;
      if (w < 0.1) continue;
      final close = _camera / w, lum = min(1.0, _own[i] * _lift) * (1 - even) + 0.72 * even, facing = (c * w - a * x - b * y) / sqrt(x * x + y * y + w * w) * (1 - loose) + loose;
      final alpha = clamp(fade, 0, 1) * ramp(facing, -0.12, 0.12) * ramp(alive, 0, 0.6);
      if (alpha < 0.12) continue;
      final bright = (0.72 + 0.28 * ramp(facing, 0, 0.8)) * light[i] * (1 + glow), d = mode == DotMode.depth ? ramp(deep, -0.75, 0.8) : 0.0, o = n * _perDot;
      for (var j = 0; j < 3; j++) {
        var q = switch (mode) {
          DotMode.photo => pow(colors[i * 3 + j], 0.96) * 1.12 + 0.035,
          DotMode.mono => mono[j] * (0.16 + 1.05 * lum),
          DotMode.depth => (d < 0.5 ? far[j] + (half[j] - far[j]) * d * 2 : half[j] + (near[j] - half[j]) * (d * 2 - 1)) * (0.5 + 0.75 * lum),
        };
        if (dyed != 0) q += (g[12 + j] * (0.3 + 0.85 * lum) - q) * dyed;
        out[o + 3 + j] = clamp(q * bright, 0, 1);
      }
      out[o] = (x * close * scale / _aspect + 1) * width / 2;
      out[o + 1] = (1 - y * close * scale) * height / 2;
      out[o + 2] = max(1, px * close * grow * face.sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive));
      out[o + 6] = alpha;
      _depth[n++] = z;
    }
    _order = _sorted(n);
    return n;
  }

  Float64List _depth = Float64List(0);

  // From back to front, in one pass over 4096 steps of depth. That is much faster than sorting.
  List<int> _sorted(int n) {
    final count = Int32List(4097), order = Int32List(n);
    var low = 1e9, high = -1e9;
    for (var i = 0; i < n; i++) {
      low = min(low, _depth[i]);
      high = max(high, _depth[i]);
    }
    final k = 4095 / max(1e-9, high - low);
    for (var i = 0; i < n; i++) {
      count[((_depth[i] - low) * k).toInt() + 1]++;
    }
    for (var i = 0; i < 4096; i++) {
      count[i + 1] += count[i];
    }
    for (var i = 0; i < n; i++) {
      order[count[((_depth[i] - low) * k).toInt()]++] = i;
    }
    return order;
  }

  /// One dot of the last [dots] call: 0 x, 1 y, 2 size in pixels, 3 red, 4 green, 5 blue, 6 opacity from 0 to 1. The dots at the back come first.
  double dot(int number, int what) => _dots[_order[number] * _perDot + what];

  /// Draws the face into a picture: 4 bytes per pixel, red, green, blue, opacity, with the colours already multiplied by the opacity.
  Uint8List paint(int width, int height, [Uint8List? pixels]) {
    final p = pixels ?? Uint8List(width * height * 4), n = dots(width, height), b = background, q = Uint32List.sublistView(p);
    q.fillRange(0, q.length, b == null ? 0 : 0xff000000 | (b[2] * 255).round() << 16 | (b[1] * 255).round() << 8 | (b[0] * 255).round());
    for (var k = 0; k < n; k++) {
      final o = _order[k] * _perDot, x = _dots[o], y = _dots[o + 1], half = _dots[o + 2] / 2, r = _dots[o + 3] * 255, g = _dots[o + 4] * 255, b = _dots[o + 5] * 255, alpha = _dots[o + 6];
      final x0 = max(0, (x - half).floor()), x1 = min(width - 1, (x + half).ceil()), y0 = max(0, (y - half).floor()), y1 = min(height - 1, (y + half).ceil());
      for (var v = y0; v <= y1; v++) {
        for (var u = x0; u <= x1; u++) {
          final dx = (u + 0.5 - x) / half, dy = (v + 0.5 - y) / half, d = dx * dx + dy * dy;
          if (d >= 1) continue;
          final a = d < 0.6084 ? alpha : alpha * (1 - ramp(sqrt(d), 0.78, 1)), rest = 1 - a, i = (v * width + u) * 4;
          p[i] = (r * a + p[i] * rest + 0.5).toInt();
          p[i + 1] = (g * a + p[i + 1] * rest + 0.5).toInt();
          p[i + 2] = (b * a + p[i + 2] * rest + 0.5).toInt();
          p[i + 3] = (255 * a + p[i + 3] * rest + 0.5).toInt();
        }
      }
    }
    return p;
  }
}
