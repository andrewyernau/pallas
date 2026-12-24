//! Main content when a tournament is open.

use iced::Element;
use iced::Length::{Fill, Fixed};

use super::components::{Column, TableRow, table};
use super::labels;
use crate::language::tr;
use crate::model::participants::{Participant, ParticipantStatus};
use crate::model::players::{PlayerId, Title};
use crate::model::rounds::ByeKind;
use crate::model::tournaments::Tournament;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Select(PlayerId),
    Edit(PlayerId),
}

fn columns() -> [Column; 8] {
    [
        Column::new(tr("N.º", "No."), Fixed(45.0)),
        Column::new(tr("Título", "Title"), Fixed(55.0)),
        Column::new(tr("Nombre", "Name"), Fill),
        Column::new(tr("Elo", "Rating"), Fixed(60.0)),
        Column::new("K", Fixed(40.0)),
        Column::new(tr("Federación", "Federation"), Fixed(90.0)),
        Column::new(tr("ID FIDE", "FIDE ID"), Fixed(90.0)),
        Column::new(tr("Situación", "Situation"), Fixed(165.0)),
    ]
}

pub fn view(tournament: &Tournament, selected: Option<PlayerId>) -> Element<'_, Message> {
    let rows = tournament.participants().iter().map(|participant| {
        let rating = participant
            .rating_at_start
            .map(|rating| rating.0.to_string());
        let k_factor = participant.k_factor.map(|k_factor| k_factor.to_string());
        let fide_id = participant.fide_id.map(|fide_id| fide_id.to_string());
        TableRow {
            cells: vec![
                participant.pairing_number.to_string(),
                participant
                    .title
                    .map_or("", Title::abbreviation)
                    .to_string(),
                labels::participant_name(participant),
                rating.unwrap_or_default(),
                k_factor.unwrap_or_default(),
                participant.federation.clone().unwrap_or_default(),
                fide_id.unwrap_or_default(),
                situation(tournament, participant),
            ],
            is_selected: selected == Some(participant.player_id),
            on_select: Some(Message::Select(participant.player_id)),
            on_double_click: Some(Message::Edit(participant.player_id)),
        }
    });
    table(&columns(), rows)
}

/// Why the participant will not play the next round, empty if they will.
fn situation(tournament: &Tournament, participant: &Participant) -> String {
    match participant.status {
        ParticipantStatus::Active => {}
        ParticipantStatus::Withdrawn => return tr("Baja", "Withdrawn").to_string(),
        ParticipantStatus::Disqualified => {
            return tr("Descalificación", "Disqualified").to_string();
        }
    }
    let Some(round) = tournament.next_round() else {
        return String::new();
    };
    match tournament.requested_bye(participant.id, round) {
        Some(ByeKind::HalfPoint) => tr(
            format!("Bye en la ronda {round}"),
            format!("Bye in round {round}"),
        ),
        Some(_) => tr(
            format!("Ausente en la ronda {round}"),
            format!("Absent in round {round}"),
        ),
        None => String::new(),
    }
}
