# Mascaron for Rust

A living face made of dots, for egui, iced, Slint or any pixel buffer. It looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The face is one small `.masc` file. [Mascaron](https://github.com/nullkelvin/mascaron) makes it from a portrait photo. No photo at hand? Take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

## Install

```sh
cargo add mascaron                   # the player, without dependencies
cargo add mascaron mascaron-egui     # with an egui widget
cargo add mascaron mascaron-iced     # with an iced widget
```

## Start

```rust
use mascaron::{Face, Mode, Player};

let mut player = Player::new(Face::load("ana.masc")?);
player.mode = Mode::Photo;
player.mime("Hello!", "en")?;

let mut pixels = vec![0; 600 * 600 * 4];
player.step(1.0 / 60.0);                 // for every frame
player.paint(600, 600, &mut pixels);
```

For Slint, see [the example](https://github.com/nullkelvin/mascaron/blob/main/players/rust/slint/src/main.rs). A Tauri app shows a web page, so take [mascaron from npm](https://www.npmjs.com/package/mascaron) there.

## Tell it what to do

```rust
player.express("smile")?;                 // 21 expressions, or mix your own
player.mime("Nice to meet you!", "en")?;  // moves the lips, silently
player.learn("ro.lang")?;                 // 41 more languages, a small file each
player.mime("Bună ziua!", "ro")?;
player.mime("bɔ̃ʒuʁ", "ipa")?;             // or phonetic text from any other tool
player.speak(&sounds, None, move || sound.get_pos().as_secs_f64())?;  // a real voice, lips in step: mouth shapes or phonetic text with times
player.mime_along("Hello!", "en", seconds, move || sound.get_pos().as_secs_f64())?;  // a voice without times
player.follow(0.6, 0.4);                  // eyes and head follow a point
player.exit("shatter", None)?;            // 27 dot animations
```

[All commands](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#commands), and [how to use a real voice](https://github.com/nullkelvin/mascaron/blob/main/players/readme.md#with-a-real-voice).

## Languages

English is built in. Every other language is a small file of 2 to 93 KB. Ship the ones you need with your app, or build them in with `include_bytes!` and `learn_bytes`. [All 42 languages and how good they are](https://github.com/nullkelvin/mascaron/blob/main/languages/readme.md).

## Licence

Apache 2.0. The language files have their own: CC BY-SA 4.0.
