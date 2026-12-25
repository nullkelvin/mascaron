# Languages

English is built into every player. Every other language is a small `.lang` file that you load when you need it:

```js
await player.learn('ro.lang');
player.mime('Bună ziua!', 'ro');
```

`player.languages` lists what is loaded. [players/readme.md](../players/readme.md#languages) shows the same in every programming language, and [spec/lang-format.md](../spec/lang-format.md) describes the file.

## How good are they?

The numbers say how often the mouth takes a wrong shape. Lower is better.

<!-- table -->
| Language | | Code | File | Everyday text | New words | Second opinion | First round |
|---|---|---|---|---|---|---|---|
| English | English | `en` | built in | 0.7% | 7.9% | 8.1% | 0.5% |
| Chinese (Mandarin) | 中文 | `zh` | [42 KB](zh.lang) | 0.2% | 0.2% | 17.4% | 0.2% |
| Hindi | हिन्दी | `hi` | [11 KB](hi.lang) | 0.2% | 1.3% | 1.3% | 0.2% |
| Spanish | Español | `es` | [17 KB](es.lang) | 0.0% | 0.6% | 0.5% | 0.1% |
| Arabic | العربية | `ar` | [84 KB](ar.lang) | 2.4% | 8.9% |  | 3.3% |
| French | Français | `fr` | [26 KB](fr.lang) | 0.1% | 1.6% | 0.1% | 0.1% |
| Bengali | বাংলা | `bn` | [46 KB](bn.lang) | 0.4% | 3.5% | 7.5% | 5.3% |
| Portuguese (Brazil) | Português | `pt` | [28 KB](pt.lang) | 0.6% | 2.0% | 4.2% | 1.5% |
| Indonesian | Bahasa Indonesia | `id` | [11 KB](id.lang) | 1.0% | 3.6% | 0.6% | 1.0% |
| Urdu | اردو | `ur` | [30 KB](ur.lang) | 3.0% | 14.4% | 11.8% | 4.9% |
| Russian | Русский | `ru` | [38 KB](ru.lang) | 0.7% | 3.2% | 5.4% | 1.0% |
| German | Deutsch | `de` | [40 KB](de.lang) | 0.2% | 2.7% | 5.0% | 0.5% |
| Japanese | 日本語 | `ja` | [93 KB](ja.lang) | 5.8% | 10.8% |  | 6.1% |
| Nigerian Pidgin | Naijá | `pcm` | [19 KB](pcm.lang) |  | 9.8% |  | 10.0% |
| Egyptian Arabic | مصرى | `arz` | [7.3 KB](arz.lang) |  | 28.6% |  | 29.0% |
| Marathi | मराठी | `mr` | [9.5 KB](mr.lang) | 2.5% | 3.3% | 8.8% | 4.6% |
| Vietnamese | Tiếng Việt | `vi` | [4.6 KB](vi.lang) | 0.0% | 0.9% | 4.7% | 0.0% |
| Telugu | తెలుగు | `te` | [4.6 KB](te.lang) | 0.5% | 0.7% | 0.3% | 2.3% |
| Swahili | Kiswahili | `sw` | [2.6 KB](sw.lang) | 0.7% | 0.4% | 0.4% | 0.1% |
| Hausa | Hausa | `ha` | [2.8 KB](ha.lang) | 0.7% | 0.8% |  | 0.4% |
| Turkish | Türkçe | `tr` | [9.1 KB](tr.lang) | 1.5% | 2.2% | 0.2% | 1.5% |
| Punjabi (Pakistan) | پنجابی | `pnb` | [27 KB](pnb.lang) | 7.4% | 17.4% |  | 19.1% |
| Tagalog | Tagalog | `tl` | [8.8 KB](tl.lang) | 1.3% | 2.9% |  | 1.3% |
| Tamil | தமிழ் | `ta` | [5.7 KB](ta.lang) | 0.3% | 0.6% | 4.4% | 1.3% |
| Cantonese | 粵語 | `yue` | [42 KB](yue.lang) | 0.9% | 0.9% | 7.1% | 0.8% |
| Shanghainese (Wu) | 吴语 | `wuu` | [20 KB](wuu.lang) | 0.6% | 2.5% |  | 0.6% |
| Persian | فارسی | `fa` | [33 KB](fa.lang) | 2.7% | 14.8% | 6.9% | 4.1% |
| Korean | 한국어 | `ko` | [28 KB](ko.lang) | 0.2% | 1.4% | 5.7% | 0.2% |
| Amharic | አማርኛ | `am` | [7.8 KB](am.lang) | 2.4% | 2.5% | 11.6% | 5.9% |
| Thai | ไทย | `th` | [58 KB](th.lang) | 3.8% | 11.7% |  | 8.0% |
| Javanese | Basa Jawa | `jv` | [9.2 KB](jv.lang) | 0.8% | 6.3% |  | 7.9% |
| Italian | Italiano | `it` | [13 KB](it.lang) | 0.1% | 0.8% | 0.0% | 0.2% |
| Gujarati | ગુજરાતી | `gu` | [5.2 KB](gu.lang) | 2.8% | 4.0% | 3.4% | 4.6% |
| Kannada | ಕನ್ನಡ | `kn` | [2.3 KB](kn.lang) | 0.8% | 1.1% | 0.8% | 4.1% |
| Romanian | Română | `ro` | [6.3 KB](ro.lang) | 0.1% | 0.4% | 0.8% | 0.1% |
| Polish | Polski | `pl` | [20 KB](pl.lang) | 1.2% | 1.8% | 4.0% | 1.2% |
| Ukrainian | Українська | `uk` | [34 KB](uk.lang) | 0.5% | 2.6% | 14.3% | 0.6% |
| Dutch | Nederlands | `nl` | [37 KB](nl.lang) | 0.4% | 2.6% | 2.5% | 0.5% |
| Greek | Ελληνικά | `el` | [4.5 KB](el.lang) | 0.4% | 0.6% | 2.3% | 0.4% |
| Czech | Čeština | `cs` | [7.9 KB](cs.lang) | 0.2% | 0.5% | 0.0% | 0.2% |
| Hungarian | Magyar | `hu` | [7.1 KB](hu.lang) | 0.0% | 0.3% | 0.2% | 0.0% |
| Swedish | Svenska | `sv` | [19 KB](sv.lang) | 0.6% | 2.9% | 4.1% | 0.7% |
<!-- end -->

- **Everyday text:** words count as often as people use them. Chinese, Cantonese, Japanese and Thai are tested on whole sentences, because they are written without spaces. The Japanese sentences were chosen for their rare sounds and are harder than everyday text.
- **New words:** a tenth of the dictionary, kept away from the maker while it learned. This is what to expect of names and rare words.
- **Second opinion:** how often the lips would move visibly differently from what [eSpeak NG](https://github.com/espeak-ng/espeak-ng) says, on the Universal Declaration of Human Rights. eSpeak NG has no part in making these files. It makes mistakes of its own, so a small number is a good sign, and a large one only a reason to look closer. Where it is empty, eSpeak NG doesn't have the language or can't read its usual spelling.
- **First round:** where the first version of the file stood. [benchmark.json](benchmark.json) holds every round since.

The first two compare with the dictionaries listed below, not with native speakers. If your language sounds wrong to you, please open an issue: one wrong everyday word is enough to help.

Things to know:

- **Arabic, Urdu, Persian, Punjabi and Egyptian Arabic** leave short vowels out of their spelling. Words that aren't in the dictionary are partly guesses.
- **Egyptian Arabic and Nigerian Pidgin** have small dictionaries, and nobody has counted how often their words are used. That is why they have no number for everyday text.
- **Shanghainese** takes its word frequencies from Mandarin.
- **Stress** is only roughly right in most languages. It moves the face a little, not the shape of the mouth.

## A language that isn't here

`mime()` also takes the phonetic alphabet (IPA), so any program that turns text into sounds will do. In Python, for example, with [phonemizer](https://github.com/bootphon/phonemizer) and eSpeak NG installed:

```python
from phonemizer import phonemize

player.mime(phonemize("Hyvää päivää", "fi"), "ipa")
```

| Program | Languages | Licence |
|---|---|---|
| [eSpeak NG](https://github.com/espeak-ng/espeak-ng) | over 100 | GPL 3: also covers the app that you ship it with |
| [Epitran](https://github.com/dmort27/epitran) (Python) | about 60 | MIT |
| [phonemize](https://www.npmjs.com/package/phonemize) (JavaScript) | 5: English, Chinese, Japanese, Korean, Russian | MIT |

If you have a voice, you may not need any of this: many speech synthesizers give the mouth shapes along with the sound. See [With a real voice](../players/readme.md#with-a-real-voice).

## Make a file yourself

```bash
pip install -r tools/languages/requirements.txt
python tools/languages/make.py ro               # writes ro.lang and adds a round to benchmark.json
python tools/languages/second_opinion.py ro
python tools/languages/report.py                # writes the table above
```

A new language is one line in [table.py](../tools/languages/table.py): where its pronunciations and word frequencies come from. The maker matches the letters of every word with its sounds, finds short rules, and puts the words that they get wrong on a list. It downloads the dictionaries once.

## Licence and sources

The `.lang` files are under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), because most of them are based on Wiktionary. You can use them in any app, also a paid one. Name the source, and pass on changes to a file under the same licence. This doesn't touch your own code. English is based on the CMU Pronouncing Dictionary and comes under the licence of Mascaron itself. Every file names its sources under `credits`.

| Source | Used for |
|---|---|
| [Wiktionary](https://www.wiktionary.org), collected by [WikiPron](https://github.com/CUNY-CL/wikipron) (CC BY-SA) | Pronunciations of most languages |
| [ipa-dict](https://github.com/open-dict-data/ipa-dict) (MIT) and the dictionaries in it | Pronunciations of many languages |
| [Google language resources](https://github.com/google/language-resources) (CC BY 4.0) | Bengali, Javanese |
| [pypinyin](https://github.com/mozillazg/python-pinyin) (MIT) | Chinese |
| [pyopenjtalk-plus](https://github.com/tsukumijima/pyopenjtalk-plus) (MIT) and its dictionary (BSD) | Japanese |
| [TLTK](https://pypi.org/project/tltk/) (MIT), [PyThaiNLP](https://github.com/PyThaiNLP/pythainlp) (CC0) | Thai |
| [OpenCC](https://github.com/BYVoid/OpenCC) (Apache 2.0) | Simplified characters for Cantonese and Shanghainese |
| [wordfreq](https://github.com/rspeer/wordfreq) (CC BY-SA 4.0), [Unilex](https://github.com/unicode-org/unilex) (Unicode licence) | How often words are used |
| [CLDR](https://github.com/unicode-org/cldr-json) (Unicode licence) | Number words |
| [Universal Dependencies](https://universaldependencies.org) (CC BY-SA), [ROHAN4600](https://github.com/mmorise/rohan4600) (CC0) | Sentences to test with |
