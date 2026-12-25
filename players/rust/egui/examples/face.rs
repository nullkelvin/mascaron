//! cargo run --release --example face -- ../../../faces/windswept.masc

use eframe::egui;
use mascaron::{Face, Player};
use mascaron_egui::View;

struct App {
    face: View,
    text: String,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::Panel::bottom("controls").show(ui, |ui| {
            ui.horizontal(|ui| {
                for name in ["neutral", "smile", "thinking", "surprised"] {
                    if ui.button(name).clicked() {
                        self.face.player.express(name).unwrap();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.text);
                if ui.button("Say it").clicked() {
                    self.face.player.mime(&self.text, "en").unwrap();
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| ui.add(&mut self.face));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("Which .masc file?")?;
    let mut face = View::new(Player::new(Face::load(file)?));
    face.player.enter("gather", None)?;
    face.player.express("smile")?;
    let app = App { face, text: "Hello! How are you today?".into() };
    eframe::run_native("Mascaron", eframe::NativeOptions::default(), Box::new(|_| Ok(Box::new(app))))?;
    Ok(())
}
