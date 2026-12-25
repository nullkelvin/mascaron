# Mascaron for iced

An iced widget that shows a living face made of dots. The face is one small `.masc` file that [Mascaron](https://github.com/nullkelvin/mascaron) makes from a portrait photo. To try it, take [windswept.masc](https://github.com/nullkelvin/mascaron/raw/main/faces/windswept.masc).

```sh
cargo add mascaron mascaron-iced
```

```rust
use mascaron::{Face, Player};
use mascaron_iced::View;

let mut face = View::new(Player::new(Face::load("ana.masc")?));   // keep it in the state of your app

face.show(320, 320)                                               // in your view
face.player().express("smile")?;                                  // in your update
face.player().mime("Hello!", "en")?;
```

[mascaron](https://crates.io/crates/mascaron) has the rest: 21 expressions, 27 dot animations, lips in 42 languages, and how to follow a real voice.

Licence: Apache 2.0.
