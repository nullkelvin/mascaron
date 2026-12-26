import 'dart:convert';
import 'dart:typed_data';

import 'dart:math';

import 'face.dart';
import 'language.dart';

/// One mouth shape in time.
class Cue {
  Cue(this.id, this.strength, this.stress, this.from, this.to);
  final int id, stress;
  final double strength, from, to;
}

class Line {
  Line(this.list, this.length, [this.stress = false, this.fresh = true]);
  final List<Cue> list;
  final double length;

  /// What the next piece has to know.
  final bool stress, fresh;

  /// Without the pause at the end.
  void trim() {
    while (list.isNotEmpty && list.last.id == 0) {
      list.removeLast();
    }
  }

  /// The line, but as long as its voice.
  Line fit(double seconds) {
    if (!(seconds > 0)) return this;
    trim();
    final k = list.isEmpty ? 1.0 : seconds / list.last.to;
    return Line([for (final c in list) Cue(c.id, c.strength, c.stress, c.from * k, c.to * k)], seconds + 0.18);
  }
}

/// Kokoro has letters of its own for some sounds.
const _kokoro = {'A': 'eɪ', 'I': 'aɪ', 'O': 'oʊ', 'W': 'aʊ', 'Y': 'ɔɪ', 'Q': 'əʊ', 'ᵊ': 'ə', 'ᵻ': 'ɪ'};

/// Text to sounds, and sounds to mouth shapes.
class Reader {
  Reader(this._f) {
    for (final d in _f.reading.values) {
      _add(Language(d));
    }
  }
  final Face _f;
  final languages = <String, Language>{};

  String _add(Language l) {
    languages[l.code] = l;
    return l.code;
  }

  /// Adds a language from the bytes of a .lang file.
  String learn(Uint8List b) => _add(Language(jsonDecode(utf8.decode(unpack(b, 'MASL', '.lang')))));

  /// The loaded language that fits a text best.
  Language _guess(String text) {
    var best = languages['en']!, most = -1;
    for (final l in languages.values) {
      final t = l.tidy(text);
      var score = 0;
      for (var i = 0; i < t.length; i++) {
        final from = i;
        for (; i < t.length && l.rules.containsKey(t[i]); i++) {
          score += t.codeUnitAt(i) < 128 ? 1 : 4;
        }
        if (l.common.contains(t.substring(from, i))) score += 4 * (i - from);
      }
      if (score > most) {
        best = l;
        most = score;
      }
    }
    return best;
  }

  /// Text to sounds, written in the phonetic alphabet.
  String ipa(String text, [String lang = 'auto']) {
    final own = lang == 'auto' ? _guess(text) : languages[lang], en = languages['en']!;
    if (own == null) throw ArgumentError('The language "$lang" isn\'t loaded. Load $lang.lang with learn(), or pass phonetic text with the language "ipa"');
    bool latin(String c) => en.rules.containsKey(en.tidy(c));
    final t = own.plain(text), out = StringBuffer();
    var strange = false, said = false;
    for (var i = 0; i < t.length;) {
      var j = i, word = '';
      final c = t[i], code = t.codeUnitAt(i);
      while (j < t.length && own.rules.containsKey(t[j])) {
        j++;
      }
      if (j > i) {
        word = own.word(t.substring(i, j));
      } else if ('.!?…,;:–—'.contains(c)) {
        out.write('.!?…'.contains(c) ? '.' : ',');
      } else if (latin(c)) {
        // a word in Latin letters, in a language that has others
        while (j < t.length && !own.rules.containsKey(t[j]) && latin(t[j])) {
          j++;
        }
        word = en.word(en.tidy(t.substring(i, j)));
      } else if (code >= 0x370 && code < 0x2000 || code >= 0x3040 && code < 0xd800) {
        strange = true;
      }
      if (word.isNotEmpty) {
        out.write(out.isEmpty ? word : ' $word');
        said = true;
      }
      i = j > i ? j : i + 1;
    }
    if (strange && !said) throw ArgumentError('${own.name} can\'t be read in this alphabet. Choose another language, or pass phonetic text with the language "ipa"');
    return out.toString();
  }

  Line cues(String ipa, double rate, [Line? before]) {
    final s = ipa.replaceAllMapped(RegExp('[AIOWYQᵊᵻ]'), (m) => _kokoro[m[0]]!).replaceAll('ã', 'a').replaceAll('õ', 'o').replaceAll('ẽ', 'e').replaceAll('ĩ', 'i').replaceAll('ũ', 'u').replaceAll('c\u0327', 'ç').replaceAll(RegExp('[\u0361\u035c]'), ''),
        list = <Cue>[];
    var t = 0.0, stress = before?.stress ?? false, fresh = before?.fresh ?? true;
    for (var i = 0; i < s.length;) {
      var key = s[i];
      for (var k = 3; k > 1; k--) {
        if (i + k <= s.length && _f.ipa.containsKey(s.substring(i, i + k))) {
          key = s.substring(i, i + k);
          break;
        }
      }
      i += key.length;
      final hit = _f.ipa[key];
      var id = 0, strength = 1.0, secs = 0.0, st = 0;
      if (hit != null) {
        final strong = stress && hit[0] >= 1 && hit[0] <= 11 && !'jwɥ'.contains(key);
        id = hit[0].toInt();
        strength = hit[1] * (strong ? 1.12 : 1);
        secs = hit[2] * (i < s.length && s[i] == 'ː' ? 1.45 : 1) * (strong ? 1.2 : 1);
        st = strong ? (fresh ? 2 : 1) : 0;
        if (strong) stress = fresh = false;
      } else if ("ˈ'".contains(key)) {
        stress = true;
        continue;
      } else if (key == '.' && i < s.length && _f.ipa.containsKey(s[i])) {
        continue; // it only parts syllables
      } else if ('.!?…‖'.contains(key)) {
        secs = 0.5;
        fresh = true;
      } else if (',;:|–—'.contains(key)) {
        strength = 0.8;
        secs = 0.26;
        fresh = true;
      } else {
        continue;
      }
      list.add(Cue(id, strength, st, t, t += secs / rate));
    }
    return Line(list, t + 0.18, stress, fresh);
  }

  /// One sound with a time: the number or the name of a mouth shape, or phonetic text of any length. The line is empty for marks alone, such as a stress.
  Line piece(Object sound, Line before) {
    Line one(int id) => Line([Cue(id, 1, 0, 0, 1)], 1, before.stress, before.fresh);
    final known = sound is String ? _f.names[sound.toLowerCase()] as int? : sound as int;
    if (known != null) return known >= 0 && known < _f.visemes.length ? one(known) : throw ArgumentError('Unknown viseme $known');
    final text = sound as String, l = cues(text, 1, before), pause = l.list.isNotEmpty || text.trim().isEmpty;
    l.trim();
    if (l.list.isEmpty && pause) l.list.add(Cue(0, 1, 0, 0, 1));
    return l;
  }

  /// Sounds with their times to mouth shapes in time.
  Line timed(List<(Object, double)> sounds, double length) {
    final parts = <(List<Cue>, double)>[], list = <Cue>[];
    var before = Line([], 0);
    for (final (sound, at) in sounds) {
      before = piece(sound, before);
      if (before.list.isNotEmpty) parts.add((before.list, at));
    }
    for (var i = 0; i < parts.length; i++) {
      final (p, at) = parts[i];
      final own = p.last.to, many = p.length > 1;
      var end = i + 1 < parts.length ? parts[i + 1].$2 : max(length, at + (many ? own : 0.14));
      if (many || p.last.id != 0) end = min(end, at + (many ? 1.5 * own : 0.45)); // a shape never lingers: after a long gap the mouth relaxes
      for (final c in p) {
        list.add(Cue(c.id, c.strength, c.stress, at + c.from / own * (end - at), at + c.to / own * (end - at)));
      }
    }
    return Line(list, max(length, (list.isEmpty ? 0 : list.last.to) + 0.18));
  }
}
