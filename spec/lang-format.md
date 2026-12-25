# The .lang format

A `.lang` file tells a player how one language is read aloud: from letters to sounds. The mouth shapes for those sounds are in the face itself. Version 1.0. The files are in [languages](../languages/readme.md).

## The file

| Bytes | What |
|---|---|
| 0-3 | `MASL` |
| 4, 5 | Version: 1, 0. A player refuses a first number that it doesn't know |
| 6-7 | 0, for later use |
| 8-11 | Size of the unpacked content |
| 12- | The content, packed with raw DEFLATE |

The content is JSON in UTF-8:

| Key | What |
|---|---|
| `code`, `name`, `own` | `ro`, Romanian, Română |
| `swap` | What turns into something else before reading: capitals, letters written in two parts, digits and signs of other scripts. Keys are 1 to 3 characters long |
| `rules` | For every letter, how it sounds |
| `kinds` | Which letters belong to a kind that the rules mention |
| `words` | Words that the rules get wrong, as `word:sounds`, with spaces in between |
| `common` | Common words, to recognise the language |
| `solid` | True if words are written without spaces, as in Chinese, Japanese and Thai |
| `glued` | True if number words are written without spaces, as in Korean |
| `accent` | The stressed syllable when nothing else shows it: 1 the first, -1 the last, -2 the last but one |
| `numbers` | Number words, see below |
| `credits` | Where the pronunciations come from |

A character here is a UTF-16 unit, or a code point. All letters that the files know are the same in both.

## Reading a text

1. **Tidy.** Go through the text from the left. If the next 3, 2 or 1 characters are in `swap`, write what they turn into, the longest first. Otherwise copy the character.
2. **Numbers and signs.** Take out separators between thousands: a `.` or `,` after a digit, followed by three digits, or by groups of two digits and then three. `*` in `percent` is the place of the number. `&` becomes `and`. Digits after a `.` or `,` are read one by one after `point`. Then every row of digits becomes words.
3. **Words.** A row of letters that `rules` knows is a word. `.!?…` is a long pause, `,;:–—` a short one. Latin letters in a language that doesn't have them are read as English. Everything else is skipped.
4. If a text only has letters that nobody can read, report it.

**A word** that is in `words` is ready. Otherwise put `###` on both sides and go through its letters. For each letter take the first rule that fits.

In a `solid` language, a row of letters is a whole phrase. Go through it from the left and take the longest entry of `words` that starts at each place, two letters or longer. Read every stretch of letters in between like a word of its own, with `###` on both sides.

**Stress:** if the sounds don't have a `ˈ` yet, put one before a vowel: `accent` says which one. Vowels next to each other count as one.

## Rules

Rules are separated by `|`. Each is `left_right=sounds`, and the first one that fits wins:

```json
"c": "_e=tʃ|_i=tʃ|_he=|_=k"
```

`left` and `right` are the characters directly before and after the letter, up to three on each side. `#` is the edge of the word. A digit stands for any letter of that kind in `kinds`:

| Kind | Letters |
|---|---|
| 1 | Vowels and vowel signs |
| 2 | Consonants |
| 3 | The sign for "no vowel" in the scripts of India, and Thai vowels written before their consonant |
| 4 | Vowels that stand on their own, in the scripts of India |
| 5 | The rest |

The sounds are letters of the phonetic alphabet (IPA). `ː` after a sound makes it longer.

## Numbers

| Key | What |
|---|---|
| `small` | 0 to 99 |
| `hundreds` | 100 to 900. If the word changes when something follows, both forms: `alone/before` |
| `joiner` | What stands between the hundreds and the rest |
| `units` | Bigger units, the biggest first: `[1000, "o mie", "două mii", "* mii", "* de mii"]`. The value, one, two, several, and for some languages a form for 20 or more and for round hundreds. `*` is the place of the number |
| `point`, `percent`, `and` | |
| `years` | English only: `["oh", "hundred"]`, to read 1905 as nineteen oh five |

Numbers over 12 digits, and those that start with 0, are read digit by digit.

## Which language is it?

Without a language, a player guesses among those that are loaded. It tidies the text for each one and counts: 1 for every letter that `rules` knows if it is plain a-z, 4 for any other, and for words in `common` 4 more per letter. The most points win, and the first language loaded wins a draw.
