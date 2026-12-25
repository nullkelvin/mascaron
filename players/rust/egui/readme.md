# Mascaron for egui

An egui widget that shows a living face made of dots. The face is one small `.masc` file that [Mascaron](https://github.com/nullkelvin/mascaron) makes from a portrait photo. To try it, take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

```sh
cargo add mascaron mascaron-egui
```

```rust
use mascaron::{Face, Player};
use mascaron_egui::View;

let mut face = View::new(Player::new(Face::load("ana.masc")?));

ui.add_sized([320.0, 320.0], &mut face);   // for every frame
face.player.express("smile")?;
face.player.mime("Hello!", "en")?;
```

[mascaron](https://crates.io/crates/mascaron) has the rest: 21 expressions, 27 dot animations, lips in 42 languages, and how to follow a real voice.

Licence: Apache 2.0.
