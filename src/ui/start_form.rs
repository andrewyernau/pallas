//! Dialog to start the tournament, with the color for the first round.

use iced::Element;
use iced::widget::{column, row, text};

use super::components::{dialog, push_button};
use crate::model::rounds::Color;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    ColorChosen(Color),
    /// Let the program draw the color
    Draw,
    Cancel,
}

pub fn view<'a>() -> Element<'a, Message> {
    let content = column![
        text("¿Con qué color juega el número 1 en la primera ronda?"),
        text("Al empezar ya no se podrán cambiar los datos del torneo."),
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
