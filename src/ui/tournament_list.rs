//! Main content when no tournament is open.

use iced::Element;
use iced::Length::{Fill, Fixed};

use super::components::{Column, TableRow, table};
use super::labels;
use crate::language::tr;
use crate::model::tournaments::{Tournament, TournamentId};

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Select(TournamentId),
    Open(TournamentId),
}

fn columns() -> [Column; 6] {
    [
        Column::new(tr("Torneo", "Tournament"), Fill),
        Column::new(tr("Ciudad", "City"), Fixed(190.0)),
        Column::new(tr("Empieza", "Starts"), Fixed(90.0)),
        Column::new(tr("Termina", "Ends"), Fixed(90.0)),
        Column::new(tr("Jugadores", "Players"), Fixed(80.0)),
        Column::new(tr("Estado", "Status"), Fixed(140.0)),
    ]
}

pub fn view(tournaments: &[Tournament], selected: Option<TournamentId>) -> Element<'_, Message> {
    let rows = tournaments.iter().map(|tournament| TableRow {
        cells: vec![
            tournament.name().to_string(),
            tournament.location().city.clone(),
            labels::date(tournament.start_date()),
            labels::date(tournament.end_date()),
            tournament.participants().len().to_string(),
            labels::status(tournament.status()).to_string(),
        ],
        is_selected: selected == Some(tournament.id()),
        on_select: Some(Message::Select(tournament.id())),
        on_double_click: Some(Message::Open(tournament.id())),
    });
    table(&columns(), rows)
}
