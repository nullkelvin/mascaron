//! A face in Slint: cargo run --release -- ../../../faces/windswept.masc

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mascaron::{Face, Player};
use slint::{Image, SharedPixelBuffer, Timer, TimerMode};

slint::slint! {
    #[edition = "1.19"]
    import { Button, HorizontalBox, LineEdit, VerticalBox } from "std-widgets.slint";
    export component App inherits Window {
        title: "Mascaron";
        background: #16191c;
        preferred-width: 640px;
        preferred-height: 560px;
        in property <image> face;
        out property <length> face-width: view.width;
        out property <length> face-height: view.height;
        callback express(string);
        callback say(string);
        VerticalBox {
            view := Image { source: root.face; vertical-stretch: 1; accessible-label: "A face made of dots"; }
            HorizontalBox {
                for name in ["neutral", "smile", "thinking", "surprised"]: Button { text: name; clicked => { root.express(name); } }
            }
            HorizontalBox {
                line := LineEdit { text: "Hello! How are you today?"; }
                Button { text: "Say it"; clicked => { root.say(line.text); } }
            }
        }
    }
}

/// The face as it is now, as a Slint image.
fn picture(player: &mut Player, width: u32, height: u32) -> Image {
    let mut pixels = SharedPixelBuffer::new(width, height);
    player.paint(width as usize, height as usize, pixels.make_mut_bytes());
    Image::from_rgba8_premultiplied(pixels)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("Which .masc file?")?;
    let mut player = Player::new(Face::load(file)?);
    player.enter("gather", None)?;
    player.express("smile")?;
    let player = Rc::new(RefCell::new(player));

    let app = App::new()?;
    app.on_express({
        let player = player.clone();
        move |name| player.borrow_mut().express(&name).unwrap()
    });
    app.on_say({
        let player = player.clone();
        move |text| player.borrow_mut().mime(&text, "en").unwrap()
    });

    let timer = Timer::default();
    let (weak, mut last) = (app.as_weak(), Instant::now());
    timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        let Some(app) = weak.upgrade() else { return };
        let scale = app.window().scale_factor();
        let (width, height) = ((app.get_face_width() * scale) as u32, (app.get_face_height() * scale) as u32);
        let mut player = player.borrow_mut();
        player.step(last.elapsed().as_secs_f64().min(0.05));
        last = Instant::now();
        if width > 0 && height > 0 {
            app.set_face(picture(&mut player, width, height));
        }
    });
    app.run()?;
    Ok(())
}
