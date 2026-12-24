//! Dialog to swap two players in a pairing that has not been published yet.

use iced::Element;
use iced::Fill;
use iced::widget::{column, row, text};

use super::components::{Choice, choice_list, dialog, field, push_button};
use super::labels;
use crate::language::tr;
use crate::model::participants::ParticipantId;
use crate::model::rounds::{ByeKind, Pairing, Round};
use crate::model::tournaments::Tournament;

pub struct SwapForm {
    players: Vec<Choice<ParticipantId>>,
    first: Option<ParticipantId>,
    second: Option<ParticipantId>,
}

#[derive(Debug, Clone, Copy)]
pub enum Message {
    FirstChosen(ParticipantId),
    SecondChosen(ParticipantId),
    Submit,
    Cancel,
}

pub enum Action {
    None,
    Cancel,
    Swap(ParticipantId, ParticipantId),
}

impl SwapForm {
    /// The first player is already chosen when there is a selected board.
    pub fn new(tournament: &Tournament, round: &Round, selected: Option<&Pairing>) -> Self {
        let choice = |id: ParticipantId, place: String| {
            let participant = tournament.participant(id);
            let name = participant.map_or(String::new(), labels::participant_name);
            Choice::new(id, format!("{name} ({place})"))
        };
        let mut players = Vec::new();
        for pairing in &round.pairings {
            let board = pairing.board;
            players.push(choice(
                pairing.white,
                tr(
                    format!("blancas, mesa {board}"),
                    format!("white, board {board}"),
                ),
            ));
            players.push(choice(
                pairing.black,
                tr(
                    format!("negras, mesa {board}"),
                    format!("black, board {board}"),
                ),
            ));
        }
        for bye in &round.byes {
            if bye.kind == ByeKind::PairingAllocated {
                players.push(choice(bye.participant, "bye".to_string()));
            }
        }
        SwapForm {
            players,
            first: selected.map(|pairing| pairing.white),
            second: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::FirstChosen(player) => self.first = Some(player),
            Message::SecondChosen(player) => self.second = Some(player),
            Message::Submit => {
                if let Some((first, second)) = self.chosen() {
                    return Action::Swap(first, second);
                }
            }
            Message::Cancel => return Action::Cancel,
        }
        Action::None
    }

    fn chosen(&self) -> Option<(ParticipantId, ParticipantId)> {
        let (first, second) = (self.first?, self.second?);
        (first != second).then_some((first, second))
    }

    pub fn view(&self) -> Element<'_, Message> {
        let list = |selected: &Option<ParticipantId>, message: fn(ParticipantId) -> Message| {
            choice_list(self.players.clone(), selected.as_ref(), message).width(Fill)
        };
        let content = column![
            text(tr(
                "Cada uno ocupa el sitio del otro, con su color.",
                "Each one takes the place of the other, with its color."
            )),
            field(
                tr("Jugador", "Player"),
                list(&self.first, Message::FirstChosen),
                None
            ),
            field(
                tr("Cambia con", "Swaps with"),
                list(&self.second, Message::SecondChosen),
                None
            ),
        ]
        .spacing(6);
        let buttons = row![
            push_button(tr("Aceptar", "OK")).on_press_maybe(self.chosen().map(|_| Message::Submit)),
            push_button(tr("Cancelar", "Cancel")).on_press(Message::Cancel),
        ]
        .spacing(6);
        dialog(
            tr("Intercambiar jugadores", "Swap players"),
            520.0,
            content,
            buttons,
        )
    }
}
