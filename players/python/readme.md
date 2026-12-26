# Mascaron for Python

A living face made of dots, for Qt, pictures and video. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The face is one small `.masc` file. [Mascaron](https://github.com/nullkelvin/mascaron) makes it from a portrait photo. No photo at hand? Take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

## Install

```sh
pip install mascaron-player          # needs only numpy
pip install "mascaron-player[qt]"    # with a Qt widget
```

## Start

```python
from mascaron_player import Player, load

player = Player(load("ana.masc"), mode="photo")
player.mime("Hello!", "en")
player.step(1 / 60)                  # one frame further
pixels = player.paint(600, 600)      # an array of 600 x 600 x 4
```

In a Qt app, with PySide6 or PyQt6:

```python
from mascaron_player.qt import MascaronWidget

face = MascaronWidget(player)
face.show()
```

This package only shows faces. To make one from a photo, install [mascaron](https://pypi.org/project/mascaron/).

## Tell it what to do

```python
player.express("smile")                 # 21 expressions, or mix your own
player.mime("Nice to meet you!", "en")  # moves the lips, silently
player.learn("ro.lang")                 # 41 more languages, a small file each
player.mime("Bună ziua!", "ro")
player.mime("bɔ̃ʒuʁ", "ipa")             # or phonetic text from any other tool
player.speak(sounds, clock=lambda: sound.position() / 1000)  # a real voice, lips in step: mouth shapes or phonetic text with times
player.mime("Hello!", "en", length=seconds, clock=lambda: sound.position() / 1000)  # a voice without times
player.follow(0.6, 0.4)                 # eyes and head follow a point
player.exit("shatter")                  # 27 dot animations
```

[All commands](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#commands), and [how to use a real voice](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#with-a-real-voice).

## Languages

English is built in. Every other language is a small file of 2 to 93 KB. Ship the ones you need with your app and load them with `learn`. [All 42 languages and how good they are](https://github.com/nullkelvin/mascaron/blob/main/languages/readme.md).

## Licence

Apache 2.0. The language files have their own: CC BY-SA 4.0.
