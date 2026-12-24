//! Main content with the standings.

use iced::Element;
use iced::Length::{Fill, Fixed};
use iced::widget::{column, text};

use super::components::{Column, TableRow, table};
use super::labels;
use crate::engine::standings::Standing;
use crate::language::tr;
use crate::model::players::Title;
use crate::model::tournaments::Tournament;

pub fn view<'a, M: Clone + 'a>(
    tournament: &'a Tournament,
    standings: &[Standing],
) -> Element<'a, M> {
    let mut columns = vec![
        Column::new(tr("Puesto", "Rank"), Fixed(60.0)),
        Column::new(tr("N.º", "No."), Fixed(45.0)),
        Column::new(tr("Título", "Title"), Fixed(55.0)),
        Column::new(tr("Nombre", "Name"), Fill),
        Column::new("Fed.", Fixed(50.0)),
        Column::new(tr("Elo", "Rating"), Fixed(55.0)),
        Column::new(tr("Puntos", "Points"), Fixed(60.0)),
    ];
    for tie_break in &tournament.config().tie_breaks {
        columns.push(Column {
            title: tie_break.code().into(),
            width: Fixed(70.0),
        });
    }

    let rows = standings.iter().filter_map(|standing| {
        let participant = tournament.participant(standing.participant)?;
        let title = participant.title.map_or("", Title::abbreviation);
        let rating = participant.rating_at_start;
        let mut cells = vec![
            standing.rank.to_string(),
            participant.pairing_number.to_string(),
            title.to_string(),
            labels::participant_name(participant),
            participant.federation.clone().unwrap_or_default(),
            rating.map_or(String::new(), |rating| rating.0.to_string()),
            labels::points(standing.points),
        ];
        let values = standing.tie_breaks.iter();
        cells.extend(values.map(|&value| labels::tie_break_value(value)));
        Some(TableRow {
            cells,
            is_selected: false,
            on_select: None,
            on_double_click: None,
        })
    });

    let heading = labels::standings_title(tournament);
    column![text(heading), table(&columns, rows)]
        .spacing(6)
        .into()
}
