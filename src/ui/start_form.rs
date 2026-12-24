//! Dialog to start the tournament, with the color for the first round or, in a round robin, the
//! pairing numbers.

use iced::Element;
use iced::widget::{column, row, text};

use super::components::{dialog, push_button};
use crate::language::tr;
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

fn warning() -> &'static str {
    tr(
        "Al empezar ya no se podrán cambiar los datos del torneo.",
        "After starting, the tournament details cannot be changed.",
    )
}

pub fn view<'a>(is_round_robin: bool) -> Element<'a, Message> {
    if is_round_robin {
        return view_round_robin();
    }
    let content = column![
        text(tr(
            "¿Con qué color juega el número 1 en la primera ronda?",
            "Which color does number 1 have in the first round?"
        )),
        text(warning()),
    ]
    .spacing(6);
    let buttons = row![
        push_button(tr("Sortear", "Draw lots")).on_press(Message::Draw),
        push_button(tr("Blancas", "White")).on_press(Message::ColorChosen(Color::White)),
        push_button(tr("Negras", "Black")).on_press(Message::ColorChosen(Color::Black)),
        push_button(tr("Cancelar", "Cancel")).on_press(Message::Cancel),
    ]
    .spacing(6);
    dialog(
        tr("Empezar torneo", "Start tournament"),
        460.0,
        content,
        buttons,
    )
}

fn view_round_robin<'a>() -> Element<'a, Message> {
    let content = column![
        text(tr(
            "¿Cómo se reparten los números de los jugadores?",
            "How are the numbers of the players given?"
        )),
        text(tr(
            "Deciden contra quién y con qué color juega cada uno en cada ronda.",
            "They decide the opponents and the colors of every round."
        )),
        text(warning()),
    ]
    .spacing(6);
    let buttons = row![
        push_button(tr("Sortear", "Draw lots")).on_press(Message::DrawNumbers),
        push_button(tr("Por Elo", "By rating")).on_press(Message::NumbersByRating),
        push_button(tr("Cancelar", "Cancel")).on_press(Message::Cancel),
    ]
    .spacing(6);
    dialog(
        tr("Empezar torneo", "Start tournament"),
        460.0,
        content,
        buttons,
    )
}
