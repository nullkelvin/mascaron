// ignore_for_file: avoid_print, avoid_relative_lib_imports
// Compares this player with the shared reference in spec/tests. Usage: dart test/check.dart <mascaron folder>
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import '../lib/player.dart';

void main(List<String> args) {
  final root = args[0], face = Face.read(File('$root/faces/windswept.masc').readAsBytesSync());
  dynamic json(String name) => jsonDecode(File('$root/spec/tests/$name.json').readAsStringSync());
  var worst = 0.0, k = 0;
  void near(num a, num b) => worst = (a - b).abs() <= worst ? worst : (a - b).abs().toDouble();
  final want = json('moments'), script = want['script'], p = Player(face, seed: script['seed']);
  for (final l in want['learn']) {
    p.learn(File('$root/languages/$l.lang').readAsBytesSync());
  }
  double d(dynamic v) => (v as num).toDouble();
  double Function() sound(List at) {
    var i = 0;
    return () => d(at[min(i++, at.length - 1)]);
  }

  void tell(List a) => switch (a[1]) {
        'express' => p.express(a[2]),
        'demo' => p.demo(a[2]),
        'stop' => p.stop(),
        'blink' => p.blink(),
        'wink' => p.wink(a[2]),
        'mime' => p.mime(a[2], a[3]),
        'sounds' => p.speak([for (final x in a[2]) (x[0], d(x[1]))], length: d(a[3]), clock: a[4] == null ? null : sound(a[4])),
        'mimeTo' => p.mimeAlong(a[2], a[3], length: d(a[4]), clock: a[5] == null ? null : sound(a[5])),
        'turn' => p.turn(d(a[2]), d(a[3])),
        'look' => a[2] == null ? p.lookAround() : p.look(d(a[2]), d(a[3])),
        'follow' => a[2] == null ? p.lookAround() : p.follow(d(a[2]), d(a[3])),
        'viseme' => a[2] == null ? p.releaseMouth() : p.viseme(a[2], d(a[3])),
        'speak' || 'voice' => p.speak([for (final x in a[2]) (x[0], d(x[1]))], length: d(a[3]), clock: a.length > 4 ? sound(a[4]) : null),
        'shape' => p.shape({for (final e in (a[2] as Map).entries) e.key: d(e.value)}),
        _ => throw StateError('$a'),
      };
  for (var n = 0; n < script['frames']; n++) {
    for (final a in script['do']) {
      if (a[0] == n) tell(a);
    }
    p.step(script['step']);
    if (k == want['moments'].length || want['moments'][k]['frame'] != n) continue;
    final m = want['moments'][k++];
    if (p.speaking != m['speaking']) worst = 1;
    near(p.mouthOpen, m['mouth'][0]);
    near(p.weight('smile'), m['mouth'][1]);
    near(p.weight('lipsShut'), m['mouth'][2]);
    for (var i = 0; i < 9; i++) {
      near(p.turnedBy[i], m['turn'][i]);
    }
    for (var i = 0; i < script['dots'].length; i++) {
      final int q = script['dots'][i];
      final got = [p.pos[q * 3], p.pos[q * 3 + 1], p.pos[q * 3 + 2], p.visible[q], p.light[q]];
      for (var j = 0; j < 5; j++) {
        near(got[j], m['dots'][i][j]);
      }
    }
  }
  final moved = worst,
      wrong = [
        for (final r in want['read'])
          if (p.reader.ipa(r[1], r[0]) != r[2]) r
      ];
  for (final r in wrong) {
    print('${r[1]}\n ${p.reader.ipa(r[1], r[0])}\n ${r[2]}');
  }
  worst = 0;
  final pictures = json('pictures');
  for (final c in pictures['cases']) {
    final q = Player(face, seed: pictures['seed'], mode: DotMode.values.byName(c['mode']), background: [0.2, 0.4, 0.6])
      ..mid = c['mid'] == null ? null : [for (final v in c['mid']) d(v)]
      ..express('smile');
    void run(int frames) {
      for (var i = 0; i < frames; i++) {
        q.step(1 / 60);
      }
    }

    run(30);
    final String move = c['move'];
    if (move != '') {
      final way = face.moves[move]!.group;
      way == 'enter'
          ? q.enter(move)
          : way == 'exit'
              ? q.exit(move)
              : q.animate(move);
    }
    run(c['frames']);
    final n = q.dots(240, 200);
    near(n, c['count']);
    for (var j = 0; j < 7; j++) {
      var s = 0.0;
      for (var i = 0; i < n; i++) {
        s += q.dot(i, j);
      }
      near(s / max(1, n), c['mean'][j]);
    }
    final px = q.paint(240, 200);
    for (var j = 0; j < 3; j++) {
      var s = 0;
      for (var i = j; i < px.length; i += 4) {
        s += px[i];
      }
      near((s / 48000 - c['light'][j]) / 100, 0);
    }
  }
  for (var i = 0; i < 30; i++) {
    p.step(1 / 60);
    p.paint(800, 800);
  }
  final t = Stopwatch()..start();
  for (var i = 0; i < 60; i++) {
    p.step(1 / 60);
    p.paint(800, 800);
  }
  print(
      'dart: moments $k, largest difference ${moved.toStringAsExponential(1)}, lines read differently ${wrong.length}, pictures ${pictures['cases'].length}, off by ${worst.toStringAsExponential(1)}, one frame at 800x800 ${(t.elapsedMicroseconds / 60000).toStringAsFixed(1)} ms');
  exit(moved > 2e-4 || wrong.isNotEmpty || worst > 0.01 ? 1 : 0);
}
