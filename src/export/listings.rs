//! The tables that are exported, the same for every format.

use std::fmt;

use crate::engine::history::{Outcome, RecordKind, history, points_after};
use crate::engine::rating::{RatingReport, rating_report};
use crate::engine::standings;
use crate::language::tr;
use crate::model::participants::{Participant, ParticipantId};
use crate::model::players::Title;
use crate::model::rounds::{Pairing, Round};
use crate::model::tournaments::{HalfPoints, Tournament};
use crate::ui::labels;

pub struct Listing {
    /// Short name, for the sheet of the workbook
    pub name: String,
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

/// The columns with the names of people. The others are short.
pub fn is_name_column(title: &str) -> bool {
    [
        tr("Nombre", "Name"),
        tr("Blancas", "White"),
        tr("Negras", "Black"),
    ]
    .contains(&title)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Points(HalfPoints),
}

/// As it is shown on the screen and on paper.
impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Empty => Ok(()),
            Cell::Text(text) => write!(f, "{text}"),
            Cell::Number(number) => write!(f, "{}", labels::tie_break_value(*number)),
            Cell::Points(points) => write!(f, "{}", labels::points(*points)),
        }
    }
}

/// The players, every round, the crosstable of a round robin, the standings and the rating
/// changes.
pub fn all_listings(tournament: &Tournament) -> Vec<Listing> {
    let mut listings = vec![players(tournament)];
    listings.extend(tournament.rounds().iter().map(|r| round(tournament, r)));
    if !tournament.rounds().is_empty() {
        if tournament.config().pairing_system.is_round_robin() {
            listings.push(crosstable(tournament));
        }
        listings.push(standings(tournament));
        listings.push(rating_changes(tournament));
    }
    listings
}

pub fn players(tournament: &Tournament) -> Listing {
    let row = |participant: &Participant| {
        vec![
            number(participant.pairing_number),
            title(participant),
            name(participant),
            optional(participant.rating_at_start.map(|rating| rating.0)),
            optional(participant.k_factor),
            federation(participant),
            optional(participant.fide_id),
        ]
    };
    Listing {
        name: tr("Jugadores", "Players").to_string(),
        title: tr("Lista de jugadores", "List of players").to_string(),
        columns: titles(&[
            tr("N.º", "No."),
            tr("Título", "Title"),
            tr("Nombre", "Name"),
            tr("Elo", "Rating"),
            "K",
            tr("Federación", "Federation"),
            tr("ID FIDE", "FIDE ID"),
        ]),
        rows: tournament.participants().iter().map(row).collect(),
    }
}

/// The boards and, after them, those who do not play.
pub fn round(tournament: &Tournament, round: &Round) -> Listing {
    let mut rows: Vec<Vec<Cell>> = round
        .pairings
        .iter()
        .map(|pairing| pairing_row(tournament, round, pairing))
        .collect();
    for bye in &round.byes {
        let [number, name, rating, before] = player_cells(tournament, round, bye.participant);
        let received = labels::bye_points(tournament.config().bye_policy, bye.kind);
        rows.push(vec![
            Cell::Empty,
            number,
            name,
            rating,
            before,
            Cell::Points(received),
            Cell::Empty,
            Cell::Empty,
            text(labels::bye(bye.kind)),
            Cell::Empty,
        ]);
    }
    Listing {
        name: tr(
            format!("Ronda {}", round.number),
            format!("Round {}", round.number),
        ),
        title: tr(
            format!(
                "Ronda {} de {}",
                round.number,
                tournament.config().number_of_rounds
            ),
            format!(
                "Round {} of {}",
                round.number,
                tournament.config().number_of_rounds
            ),
        ),
        columns: titles(&[
            tr("Mesa", "Board"),
            tr("N.º", "No."),
            tr("Blancas", "White"),
            tr("Elo", "Rating"),
            tr("Puntos", "Points"),
            tr("Resultado", "Result"),
            tr("Puntos", "Points"),
            tr("N.º", "No."),
            tr("Negras", "Black"),
            tr("Elo", "Rating"),
        ]),
        rows,
    }
}

fn pairing_row(tournament: &Tournament, round: &Round, pairing: &Pairing) -> Vec<Cell> {
    let [white_number, white_name, white_rating, white_points] =
        player_cells(tournament, round, pairing.white);
    let [black_number, black_name, black_rating, black_points] =
        player_cells(tournament, round, pairing.black);
    vec![
        number(pairing.board),
        white_number,
        white_name,
        white_rating,
        white_points,
        pairing
            .result
            .map_or(Cell::Empty, |result| text(labels::result(result))),
        black_points,
        black_number,
        black_name,
        black_rating,
    ]
}

/// Number, name, rating and points before the round.
fn player_cells(tournament: &Tournament, round: &Round, id: ParticipantId) -> [Cell; 4] {
    let before = points_after(tournament, id, usize::from(round.number) - 1);
    match tournament.participant(id) {
        Some(participant) => [
            number(participant.pairing_number),
            name(participant),
            optional(participant.rating_at_start.map(|rating| rating.0)),
            Cell::Points(before),
        ],
        None => [Cell::Empty, Cell::Empty, Cell::Empty, Cell::Points(before)],
    }
}

pub fn standings(tournament: &Tournament) -> Listing {
    let tie_breaks = &tournament.config().tie_breaks;
    let mut columns = titles(&[
        tr("Puesto", "Rank"),
        tr("N.º", "No."),
        tr("Título", "Title"),
        tr("Nombre", "Name"),
        "Fed.",
        tr("Elo", "Rating"),
        tr("Puntos", "Points"),
    ]);
    columns.extend(tie_breaks.iter().map(|tie_break| tie_break.code()));

    let mut rows = Vec::new();
    for standing in standings::standings(tournament, tie_breaks) {
        let Some(participant) = tournament.participant(standing.participant) else {
            continue;
        };
        let mut row = vec![
            Cell::Number(standing.rank as f64),
            number(participant.pairing_number),
            title(participant),
            name(participant),
            federation(participant),
            optional(participant.rating_at_start.map(|rating| rating.0)),
            Cell::Points(standing.points),
        ];
        // Two decimals, like on the screen
        let values = standing.tie_breaks.iter();
        row.extend(values.map(|value| Cell::Number((value * 100.0).round() / 100.0 + 0.0)));
        rows.push(row);
    }
    Listing {
        name: tr("Clasificación", "Standings").to_string(),
        title: labels::standings_title(tournament),
        columns,
        rows,
    }
}

/// The result of everybody against everybody in a round robin. It has all the games, also those
/// that do not count in the standings because somebody left too early.
pub fn crosstable(tournament: &Tournament) -> Listing {
    let participants = tournament.participants();
    let standings = standings::standings(tournament, &tournament.config().tie_breaks);

    let mut columns = titles(&[tr("N.º", "No."), tr("Nombre", "Name"), tr("Elo", "Rating")]);
    columns.extend(participants.iter().map(|p| p.pairing_number.to_string()));
    columns.extend(titles(&[tr("Puntos", "Points"), tr("Puesto", "Rank")]));

    let mut rows = Vec::new();
    for participant in participants {
        let mut row = vec![
            number(participant.pairing_number),
            name(participant),
            optional(participant.rating_at_start.map(|rating| rating.0)),
        ];
        for opponent in participants {
            row.push(if opponent.id == participant.id {
                text("X")
            } else {
                text(&results_against(tournament, participant.id, opponent.id))
            });
        }
        let standing = standings.iter().find(|s| s.participant == participant.id);
        row.push(standing.map_or(Cell::Empty, |s| Cell::Points(s.points)));
        row.push(standing.map_or(Cell::Empty, |s| Cell::Number(s.rank as f64)));
        rows.push(row);
    }
    Listing {
        name: tr("Cuadro", "Crosstable").to_string(),
        title: tr("Cuadro de resultados", "Crosstable").to_string(),
        columns,
        rows,
    }
}

/// In the order of the rounds. There are two in a double round robin.
fn results_against(
    tournament: &Tournament,
    participant: ParticipantId,
    opponent: ParticipantId,
) -> String {
    let mut results = Vec::new();
    for record in history(tournament, participant) {
        if record.opponent == Some(opponent) {
            results.push(match record.kind {
                RecordKind::Played { outcome, .. } => match outcome {
                    Outcome::Win => "1",
                    Outcome::Draw => "½",
                    Outcome::Loss => "0",
                },
                RecordKind::ForfeitWin => "+",
                RecordKind::ForfeitLoss => "-",
                _ => continue,
            });
        }
    }
    results.join(" ")
}

/// What the tournament changes in the rating of each player, or the first rating of those who
/// did not have one.
pub fn rating_changes(tournament: &Tournament) -> Listing {
    let row = |participant: &Participant| {
        let mut row = vec![
            number(participant.pairing_number),
            title(participant),
            name(participant),
            optional(participant.rating_at_start.map(|rating| rating.0)),
        ];
        row.extend(match rating_report(tournament, participant.id) {
            RatingReport::Change {
                games,
                score,
                expected_score,
                k_factor,
                change,
            } => [
                Cell::Number(games as f64),
                Cell::Points(score),
                number(expected_score),
                optional(k_factor),
                optional(change),
                Cell::Empty,
            ],
            RatingReport::Initial {
                games,
                score,
                rating,
            } => [
                Cell::Number(games as f64),
                Cell::Points(score),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                number(rating.0),
            ],
            RatingReport::Nothing => [const { Cell::Empty }; 6],
        });
        row
    };
    Listing {
        name: tr("Variación de Elo", "Rating changes").to_string(),
        title: tr("Variación de Elo", "Rating changes").to_string(),
        columns: titles(&[
            tr("N.º", "No."),
            tr("Título", "Title"),
            tr("Nombre", "Name"),
            tr("Elo", "Rating"),
            tr("Partidas", "Games"),
            tr("Puntos", "Points"),
            tr("Esperados", "Expected"),
            "K",
            tr("Variación", "Change"),
            tr("Elo inicial", "Initial rating"),
        ]),
        rows: tournament.participants().iter().map(row).collect(),
    }
}

fn titles(titles: &[&str]) -> Vec<String> {
    titles.iter().map(|title| title.to_string()).collect()
}

fn text(value: &str) -> Cell {
    if value.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(value.to_string())
    }
}

fn number(value: impl Into<f64>) -> Cell {
    Cell::Number(value.into())
}

fn optional(value: Option<impl Into<f64>>) -> Cell {
    value.map_or(Cell::Empty, number)
}

fn name(participant: &Participant) -> Cell {
    text(&labels::participant_name(participant))
}

fn title(participant: &Participant) -> Cell {
    text(participant.title.map_or("", Title::abbreviation))
}

fn federation(participant: &Participant) -> Cell {
    text(participant.federation.as_deref().unwrap_or(""))
}
