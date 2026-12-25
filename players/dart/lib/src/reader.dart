import 'dart:convert';
import 'dart:typed_data';

import 'face.dart';
import 'language.dart';

/// One mouth shape in time.
class Cue {
  Cue(this.id, this.strength, this.stress, this.from, this.to);
  final int id, stress;
  final double strength, from, to;
}

class Line {
  Line(this.list, this.length);
  final List<Cue> list;
  final double length;
}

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

  Line cues(String ipa, double rate) {
    final s = ipa.replaceAll('ã', 'a').replaceAll('õ', 'o').replaceAll('ẽ', 'e').replaceAll('ĩ', 'i').replaceAll('ũ', 'u').replaceAll('c\u0327', 'ç').replaceAll(RegExp('[\u0361\u035c]'), ''),
        list = <Cue>[];
    var t = 0.0, stress = false, fresh = true;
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
    return Line(list, t + 0.18);
  }
}
