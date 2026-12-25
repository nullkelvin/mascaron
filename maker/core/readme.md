# Mascaron maker

Turn a portrait photo into an animated 3D face made of dots, in Rust. The face looks around, thinks, laughs and moves its lips in 42 languages. Give it to your AI agent, a game character, or anything else that should look back at people.

The photo stays on the device: no server, no account, nothing to download later. The same photo and options always give the same file, to the last byte, also in [the makers for other languages](https://github.com/nullkelvin/mascaron/blob/main/maker/readme.md).

## Install

```sh
cargo add mascaron-maker
```

## Start

```rust,no_run
use mascaron_maker::{make, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options { eyes: Some("blue".into()), ..Default::default() };
    let face = make(&std::fs::read("portrait.jpg")?, &options)?;
    std::fs::write("ana.masc", &face.masc)?;
    Ok(())
}
```

To show it, take the [mascaron](https://crates.io/crates/mascaron) crate, the player: `Player::new(Face::read(&face.masc)?)`.

It reads JPEG, PNG and WebP. For anything else, such as a picture from a camera, there is `make_from_pixels`. A face takes a few seconds and about 140 MB of memory in a release build. In a debug build it takes minutes, unless you add this to your `Cargo.toml`:

```toml
[profile.dev.package."*"]
opt-level = 3
```

There is no unsafe code, and it compiles to WebAssembly.

## What comes back

`face.masc` has the bytes of the file. `face.changes` says what was done to the photo, `face.notes` what could be better, `face.dots` and `face.height` how many dots there are and how tall the face is in the photo.

If a photo doesn't work, the error is a `Trouble` with a message for whoever chose it, such as "No face found. Use a photo that shows one face from the front." Its `can_force()` says whether the option `force` would make a face anyway. [Which photos work](https://github.com/nullkelvin/mascaron#which-photos-work)

## Options

| Option | Usual | Meaning |
|---|---|---|
| `name` | `face` | Name of the face |
| `face` | 1 | Which face, if the photo has several. 1 is the biggest |
| `eyes` | as in the photo | `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5` |
| `nose` | 0 | Size of the nose in small steps, from -6 to 6 |
| `dots` | 14000 | Roughly how many visible dots, from 4,000 to 60,000 |
| `keep_hair` | no | Don't paint skin over hair |
| `keep_expression` | no | Keep the photo's expression as the resting face |
| `force` | no | Go on even if the photo doesn't look suitable |

## Licence

Apache 2.0. NOTICE lists what the maker contains from others: MediaPipe's face networks, shapes from ICT-FaceKit and a few Rust libraries. A `.masc` file shows a recognisable person, so treat it with the same care as their photo.
