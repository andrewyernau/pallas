//! Dialog to start the tournament, with the color for the first round or, in a round robin, the
//! pairing numbers.

use iced::Element;
use iced::widget::{column, row, text};

use super::components::{dialog, push_button};
use crate::model::rounds::Color;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    ColorChosen(Color),
    /// Let the program draw the color
    Draw,
    /// In a round robin, the numbers for the tables
    DrawNumbers,
    NumbersByRating,
    Cancel,
}

const WARNING: &str = "Al empezar ya no se podrán cambiar los datos del torneo.";

pub fn view<'a>(is_round_robin: bool) -> Element<'a, Message> {
    if is_round_robin {
        return view_round_robin();
    }
    let content = column![
        text("¿Con qué color juega el número 1 en la primera ronda?"),
        text(WARNING),
    ]
    .spacing(6);
    let buttons = row![
        push_button("Sortear").on_press(Message::Draw),
        push_button("Blancas").on_press(Message::ColorChosen(Color::White)),
        push_button("Negras").on_press(Message::ColorChosen(Color::Black)),
        push_button("Cancelar").on_press(Message::Cancel),
    ]
    .spacing(6);
    dialog("Empezar torneo", 460.0, content, buttons)
}

fn view_round_robin<'a>() -> Element<'a, Message> {
    let content = column![
        text("¿Cómo se reparten los números de los jugadores?"),
        text("Deciden contra quién y con qué color juega cada uno en cada ronda."),
        text(WARNING),
    ]
    .spacing(6);
    let buttons = row![
        push_button("Sortear").on_press(Message::DrawNumbers),
        push_button("Por Elo").on_press(Message::NumbersByRating),
        push_button("Cancelar").on_press(Message::Cancel),
    ]
    .spacing(6);
    dialog("Empezar torneo", 460.0, content, buttons)
}
