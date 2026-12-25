//! An egui widget that shows a living face made of dots.
//!
//! ```no_run
//! use mascaron::{Face, Player};
//! use mascaron_egui::View;
//!
//! struct App {
//!     face: View,
//! }
//!
//! impl eframe::App for App {
//!     fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
//!         ui.add_sized([320.0, 320.0], &mut self.face);
//!     }
//! }
//!
//! let mut face = View::new(Player::new(Face::load("ana.masc").unwrap()));
//! face.player.mime("Hello!", "en").unwrap();
//! let app = App { face };
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use egui::{pos2, vec2, Color32, ColorImage, Rect, Response, Role, Sense, TextureHandle, TextureOptions, Ui, Widget, WidgetInfo};
use mascaron::Player;

/// Shows a face and keeps it moving. It fills the space it gets: for a size of your own use `ui.add_sized`.
pub struct View {
    /// Tell it what to do.
    pub player: Player,
    pixels: Vec<u8>,
    texture: Option<TextureHandle>,
}

impl View {
    /// A view of the face that this player moves.
    pub fn new(player: Player) -> Self {
        Self { player, pixels: Vec::new(), texture: None }
    }
}

impl Widget for &mut View {
    fn ui(self, ui: &mut Ui) -> Response {
        let space = ui.available_size();
        let or = |v: f32, other: f32| if v.is_finite() { v } else { other };
        let size = vec2(or(space.x, 320.0), or(space.y, or(space.x, 320.0)));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "A face made of dots"));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        self.player.step(f64::from(ui.input(|i| i.stable_dt).min(0.05)));
        let scale = ui.pixels_per_point();
        let [w, h] = [rect.width(), rect.height()].map(|v| (v * scale).round() as usize);
        if w > 0 && h > 0 {
            self.pixels.resize(w * h * 4, 0);
            self.player.paint(w, h, &mut self.pixels);
            let picture = ColorImage::from_rgba_premultiplied([w, h], &self.pixels);
            let texture = self.texture.get_or_insert_with(|| ui.ctx().load_texture("mascaron", ColorImage::default(), TextureOptions::LINEAR));
            texture.set(picture, TextureOptions::LINEAR);
            // One pixel of the picture on one pixel of the screen
            let corner = (rect.min * scale).round() / scale;
            let place = Rect::from_min_size(corner, vec2(w as f32, h as f32) / scale);
            ui.painter().image(texture.id(), place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        ui.ctx().request_repaint();
        response
    }
}
