//! An iced widget that shows a living face made of dots.
//!
//! ```no_run
//! use iced::Element;
//! use mascaron::{Face, Player};
//! use mascaron_iced::View;
//!
//! struct App {
//!     face: View,
//! }
//!
//! enum Message {
//!     Answer(String),
//! }
//!
//! impl App {
//!     fn new() -> Self {
//!         Self { face: View::new(Player::new(Face::load("ana.masc").unwrap())) }
//!     }
//!     fn update(&mut self, message: Message) {
//!         match message {
//!             Message::Answer(text) => self.face.player().mime(&text, "en").unwrap(),
//!         }
//!     }
//!     fn view(&self) -> Element<'_, Message> {
//!         self.face.show(320, 320)
//!     }
//! }
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::cell::RefCell;

use iced_widget::core::image::{self, Handle};
use iced_widget::core::time::Instant;
use iced_widget::core::widget::Tree;
use iced_widget::core::{layout, mouse, renderer, window, Clipboard, Element, Event, Layout, Length, Rectangle, Shell, Size, Widget};
use mascaron::Player;

/// Keeps a face in the state of your app. [`show`](View::show) makes the widget.
pub struct View {
    /// How many pixels the picture has for each unit of iced. The best value is the scale factor of the screen. 2 looks good on all of them.
    pub scale: f32,
    moving: RefCell<Moving>,
}
struct Moving {
    player: Player,
    last: Option<Instant>,
}

impl View {
    /// A view of the face that this player moves.
    pub fn new(player: Player) -> Self {
        Self { scale: 2.0, moving: RefCell::new(Moving { player, last: None }) }
    }
    /// Tell it what to do.
    pub fn player(&mut self) -> &mut Player {
        &mut self.moving.get_mut().player
    }
    /// The widget, for the view of your app. It keeps the face moving.
    pub fn show<'a, Message: 'a, Theme: 'a, Renderer>(&'a self, width: impl Into<Length>, height: impl Into<Length>) -> Element<'a, Message, Theme, Renderer>
    where
        Renderer: image::Renderer<Handle = Handle> + 'a,
    {
        Element::new(Dots { view: self, size: Size::new(width.into(), height.into()) })
    }
}

struct Dots<'a> {
    view: &'a View,
    size: Size<Length>,
}

impl<Message, Theme, Renderer: image::Renderer<Handle = Handle>> Widget<Message, Theme, Renderer> for Dots<'_> {
    fn size(&self) -> Size<Length> {
        self.size
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let moving = &mut *self.view.moving.borrow_mut();
            let past = moving.last.replace(*now).map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f64());
            moving.player.step(past.min(0.05));
            shell.request_redraw();
        }
    }
    fn draw(&self, _: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        let (w, h) = ((bounds.width * self.view.scale).round() as u32, (bounds.height * self.view.scale).round() as u32);
        let Some(clip) = bounds.intersection(viewport).filter(|_| w > 0 && h > 0) else { return };
        let mut pixels = vec![0; w as usize * h as usize * 4];
        self.view.moving.borrow_mut().player.paint(w as usize, h as usize, &mut pixels);
        // iced wants the colours without the opacity
        for p in pixels.chunks_exact_mut(4).filter(|p| !matches!(p[3], 0 | 255)) {
            let a = u32::from(p[3]);
            p[..3].iter_mut().for_each(|c| *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8);
        }
        let picture = Handle::from_rgba(w, h, pixels);
        // Without this, a large picture would arrive some frames later
        let _ready = renderer.load_image(&picture);
        renderer.draw_image(image::Image::new(picture), bounds, clip);
    }
}
