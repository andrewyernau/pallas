//! Main content with the boards of a round and their results.

use iced::Element;
use iced::Length::{Fill, Fixed};
use iced::widget::{column, text};

use super::components::{Column, TableRow, table};
use super::labels;
use crate::engine::history::points_after;
use crate::model::participants::ParticipantId;
use crate::model::rounds::{BoardNumber, ByeAssignment, ByeKind, Pairing, Round, RoundStatus};
use crate::model::tournaments::Tournament;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Select(BoardNumber),
}

const COLUMNS: [Column; 10] = [
    Column::new("Mesa", Fixed(50.0)),
    Column::new("N.º", Fixed(45.0)),
    Column::new("Blancas", Fill),
    Column::new("Elo", Fixed(50.0)),
    Column::new("Puntos", Fixed(60.0)),
    Column::new("Resultado", Fixed(80.0)),
    Column::new("Puntos", Fixed(60.0)),
    Column::new("N.º", Fixed(45.0)),
    Column::new("Negras", Fill),
    Column::new("Elo", Fixed(50.0)),
];

pub fn view<'a>(
    tournament: &'a Tournament,
    round: &'a Round,
    selected: Option<BoardNumber>,
) -> Element<'a, Message> {
    let pairings = round
        .pairings
        .iter()
        .map(|pairing| pairing_row(tournament, round, pairing, selected));
    let byes = round.byes.iter().map(|bye| bye_row(tournament, round, bye));
    column![
        text(heading(tournament, round)),
        table(&COLUMNS, pairings.chain(byes))
    ]
    .spacing(6)
    .into()
}

fn heading(tournament: &Tournament, round: &Round) -> String {
    let results = round
        .pairings
        .iter()
        .filter(|pairing| pairing.result.is_none());
    let state = match (round.status, results.count()) {
        (RoundStatus::Paired, _) => "Emparejamiento sin publicar.".to_string(),
        (RoundStatus::Completed, _) => "Cerrada.".to_string(),
        (_, 0) => "Están todos los resultados, ya se puede cerrar.".to_string(),
        (_, 1) => "Falta 1 resultado.".to_string(),
        (_, missing) => format!("Faltan {missing} resultados."),
    };
    let total = tournament.config().number_of_rounds;
    format!("Ronda {} de {total}. {state}", round.number)
}

/// How a player appears in the row. The points are the ones before the round.
struct PlayerCells {
    number: String,
    name: String,
    rating: String,
    points: String,
}

fn player_cells(tournament: &Tournament, round: &Round, id: ParticipantId) -> PlayerCells {
    let points = points_after(tournament, id, usize::from(round.number) - 1);
    let participant = tournament.participant(id);
    let rating = participant.and_then(|participant| participant.rating_at_start);
    PlayerCells {
        number: participant.map_or(String::new(), |p| p.pairing_number.to_string()),
        name: participant.map_or(String::new(), labels::participant_name),
        rating: rating.map_or(String::new(), |rating| rating.0.to_string()),
        points: labels::points(points),
    }
}

fn pairing_row(
    tournament: &Tournament,
    round: &Round,
    pairing: &Pairing,
    selected: Option<BoardNumber>,
) -> TableRow<Message> {
    let white = player_cells(tournament, round, pairing.white);
    let black = player_cells(tournament, round, pairing.black);
    TableRow {
        cells: vec![
            pairing.board.to_string(),
            white.number,
            white.name,
            white.rating,
            white.points,
            pairing.result.map_or("", labels::result).to_string(),
            black.points,
            black.number,
            black.name,
            black.rating,
        ],
        is_selected: selected == Some(pairing.board),
        on_select: Some(Message::Select(pairing.board)),
        on_double_click: None,
    }
}

/// Those who do not play go at the end, without a board.
fn bye_row(tournament: &Tournament, round: &Round, bye: &ByeAssignment) -> TableRow<Message> {
    let policy = tournament.config().bye_policy;
    let (reason, points) = match bye.kind {
        ByeKind::PairingAllocated => ("Bye por ser impares", policy.pairing_allocated),
        ByeKind::HalfPoint => ("Bye pedido", policy.half_point),
        ByeKind::ZeroPoint => ("No juega", 0),
    };
    let player = player_cells(tournament, round, bye.participant);
    TableRow {
        cells: vec![
            String::new(),
            player.number,
            player.name,
            player.rating,
            player.points,
            labels::points(points),
            String::new(),
            String::new(),
            reason.to_string(),
            String::new(),
        ],
        is_selected: false,
        on_select: None,
        on_double_click: None,
    }
}
