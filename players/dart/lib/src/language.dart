/// How a language is read aloud: the content of a .lang file, see spec/lang-format.md.
class Language {
  Language(Map<String, dynamic> d)
      : code = d['code'],
        name = d['name'],
        common = (d['common'] as String).split(' ').toSet(),
        _swap = d['swap'],
        _numbers = d['numbers'],
        _solid = d['solid'],
        _accent = d['accent'],
        _gap = d['solid'] || d['glued'] ? '' : ' ' {
    for (final e in (d['kinds'] as Map<String, dynamic>).entries) {
      for (final c in (e.value as String).split('')) {
        _kinds[c] = e.key;
      }
    }
    for (final e in (d['rules'] as Map<String, dynamic>).entries) {
      rules[e.key] = [for (final r in (e.value as String).split('|')) r.split(RegExp('[_=]'))];
    }
    for (final x in (d['words'] as String).split(' ')) {
      final i = x.indexOf(':');
      if (i < 1) continue;
      _words[x.substring(0, i)] = x.substring(i + 1);
      if (i > _longest) _longest = i;
    }
  }

  static const _vowels = 'aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ';
  final String code, name;
  final Set<String> common;

  /// For every letter: left, right, sounds.
  final rules = <String, List<List<String>>>{};
  final Map<String, dynamic> _swap, _numbers;
  final _kinds = <String, String>{}, _words = <String, String>{};
  final bool _solid;
  final String _gap;
  final int _accent;
  var _longest = 0;

  /// Capitals, marks and signs become the letters that the rules know.
  String tidy(String text) {
    final out = StringBuffer();
    for (var i = 0; i < text.length;) {
      var n = text.length - i < 3 ? text.length - i : 3;
      while (n > 0 && !_swap.containsKey(text.substring(i, i + n))) {
        n--;
      }
      out.write(n > 0 ? _swap[text.substring(i, i + n)] : text[i]);
      i += n > 0 ? n : 1;
    }
    return out.toString();
  }

  String _number(String s) {
    final small = _numbers['small'] as List, years = _numbers['years'] as List?;
    if (s.length > 12 || s.length > 1 && s[0] == '0') return s.split('').map((c) => small[int.parse(c)]).join(' ');
    final n = int.parse(s), e = n % 100;
    if (years != null && n >= 1100 && n < 2100 && n % 1000 >= 100) return '${small[n ~/ 100]} ${e == 0 ? years[1] : '${e < 10 ? '${years[0]} ' : ''}${small[e]}'}';
    return _say(n);
  }

  String _say(int n) {
    final small = _numbers['small'] as List;
    if (n < 100) return small[n];
    if (n < 1000) {
      final h = (_numbers['hundreds'][n ~/ 100 - 1] as String).split('/');
      return n % 100 == 0 ? h.first : '${h.last}${_numbers['joiner']}${small[n % 100]}';
    }
    final u = (_numbers['units'] as List).firstWhere((u) => n >= u[0]) as List, c = n ~/ (u[0] as int), rest = n % (u[0] as int);
    final String head = u[c == 1
        ? 1
        : c == 2
            ? 2
            : u.length > 4 && (c % 100 > 19 || c % 100 == 0)
                ? 4
                : 3];
    return (c > 2 ? head.replaceFirst('*', _say(c)) : head) + (rest > 0 ? _gap + _say(rest) : '');
  }

  static final _thousands = RegExp('([0-9])[.,](?=(?:[0-9]{2},)*[0-9]{3}(?![0-9]))'), _share = RegExp('([0-9.,]*[0-9]) ?%'), _part = RegExp('([0-9])[.,]([0-9]+)'), _digits = RegExp('[0-9]+');

  /// Text with its numbers and signs written out.
  String plain(String text) {
    final percent = _numbers['percent'] as String;
    return tidy(text)
        .replaceAllMapped(_thousands, (m) => m[1]!)
        .replaceAllMapped(_share, (m) => ' ${percent.replaceFirst('*', m[1]!)} ')
        .replaceAll('%', ' ${percent.replaceFirst('*', '')} ')
        .replaceAll('&', ' ${_numbers['and']} ')
        .replaceAllMapped(_part, (m) => '${m[1]} ${_numbers['point']} ${m[2]!.split('').join(' ')}')
        .replaceAllMapped(_digits, (m) => ' ${_number(m[0]!)} ');
  }

  /// Whether a rule's surroundings match. A digit in them stands for a kind of letter.
  bool _fits(String pattern, String s, int at) {
    for (var i = 0; i < pattern.length; i++) {
      if (pattern[i] != s[at + i] && pattern[i] != _kinds[s[at + i]]) return false;
    }
    return true;
  }

  /// The sounds of letters by the rules alone.
  String _read(String w) {
    final s = '###$w###', b = StringBuffer();
    for (var i = 3; i < w.length + 3; i++) {
      for (final r in rules[s[i]] ?? const <List<String>>[]) {
        if (!_fits(r[1], s, i + 1) || !_fits(r[0], s, i - r[0].length)) continue;
        b.write(r[2]);
        break;
      }
    }
    return b.toString();
  }

  /// The sounds of a word, or of a whole phrase in a language without spaces.
  String word(String w) {
    var out = _words[w];
    if (out == null && !_solid) {
      out = _read(w);
    } else if (out == null) {
      // known words first, the longest that starts at each place. The rules read what is left in between
      final b = StringBuffer();
      var start = 0;
      for (var i = 0; i < w.length;) {
        var n = w.length - i < _longest ? w.length - i : _longest;
        while (n > 1 && !_words.containsKey(w.substring(i, i + n))) {
          n--;
        }
        if (n > 1) {
          b.write(_read(w.substring(start, i)));
          b.write(_words[w.substring(i, i + n)]);
          start = i + n;
        }
        i += n > 1 ? n : 1;
      }
      b.write(_read(w.substring(start)));
      out = b.toString();
    }
    if (out.contains('ˈ')) return out;
    final starts = [
      for (var i = 0; i < out.length; i++)
        if (_vowels.contains(out[i]) && (i == 0 || !_vowels.contains(out[i - 1]))) i
    ];
    if (starts.isEmpty) return out;
    final at = starts[_accent > 0 || starts.length + _accent < 0 ? 0 : starts.length + _accent];
    return '${out.substring(0, at)}ˈ${out.substring(at)}';
  }
}
