//! cargo run --release --example face -- ../../../faces/windswept.masc

use iced::widget::{button, column, row, text_input};
use iced::{Center, Element, Fill};
use mascaron::{Face, Player};
use mascaron_iced::View;

struct App {
    face: View,
    text: String,
}

#[derive(Clone, Debug)]
enum Message {
    Express(&'static str),
    Write(String),
    Say,
}

impl App {
    fn new() -> Self {
        let file = std::env::args().nth(1).expect("Which .masc file?");
        let mut player = Player::new(Face::load(file).unwrap());
        player.enter("gather", None).unwrap();
        player.express("smile").unwrap();
        Self { face: View::new(player), text: "Hello! How are you today?".into() }
    }
    fn update(&mut self, message: Message) {
        match message {
            Message::Express(name) => self.face.player().express(name).unwrap(),
            Message::Write(text) => self.text = text,
            Message::Say => self.face.player().mime(&self.text, "en").unwrap(),
        }
    }
    fn view(&self) -> Element<'_, Message> {
        let moods = ["neutral", "smile", "thinking", "surprised"].map(|name| button(name).on_press(Message::Express(name)).into());
        let say = row![text_input("What should she say?", &self.text).on_input(Message::Write), button("Say it").on_press(Message::Say)];
        column![self.face.show(Fill, Fill), row(moods).spacing(8), say.spacing(8)].spacing(8).padding(12).align_x(Center).into()
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view).title("Mascaron").theme(iced::Theme::Dark).run()
}
