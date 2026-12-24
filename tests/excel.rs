//! Exports a tournament and reads the workbook with another library.

mod common;

use calamine::{Data, Range, Reader, Xlsx, open_workbook};
use common::{started_tournament, test_config};
use pallas::export::write_excel;
use pallas::model::rounds::{Color, GameOutcome, GameResult};
use pallas::model::tournaments::Tournament;

/// Three players, so there is one board and one bye in the first round.
fn tournament_with_one_round() -> Tournament {
    let mut tournament = started_tournament(test_config(2), &[2400, 2300, 2200], Color::White);
    tournament.pair_next_round().unwrap();
    tournament.publish_round().unwrap();
    let draw = GameResult::Played(GameOutcome::Draw);
    tournament.set_result(1, 1, draw).unwrap();
    tournament.complete_round().unwrap();
    tournament
}

fn texts(sheet: &Range<Data>, row: u32) -> Vec<String> {
    let width = sheet.end().unwrap().1;
    (0..=width)
        .map(|column| {
            sheet
                .get_value((row, column))
                .map_or(String::new(), |cell| cell.to_string())
        })
        .collect()
}

#[test]
fn writes_one_sheet_for_each_listing() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("listings.xlsx");
    write_excel(&tournament_with_one_round(), &file).unwrap();

    let mut workbook: Xlsx<_> = open_workbook(&file).unwrap();
    assert_eq!(
        workbook.sheet_names(),
        ["Jugadores", "Ronda 1", "Clasificación", "Variación de Elo"]
    );

    let players = workbook.worksheet_range("Jugadores").unwrap();
    assert_eq!(texts(&players, 0)[0], "Test");
    assert_eq!(texts(&players, 3)[2..4], ["Nombre", "Elo"]);
    assert_eq!(
        texts(&players, 4)[..4],
        ["1", "", "Player0001, Test", "2400"]
    );
    // The ratings are numbers, so that the arbiter can sort and add them
    assert_eq!(players.get_value((4, 3)), Some(&Data::Float(2400.0)));

    let round = workbook.worksheet_range("Ronda 1").unwrap();
    assert_eq!(texts(&round, 1)[0], "Ronda 1 de 2");
    assert_eq!(texts(&round, 4)[2], "Player0001, Test");
    assert_eq!(texts(&round, 4)[5], "½ - ½");
    assert_eq!(texts(&round, 5)[8], "Bye por ser impares");
    assert_eq!(round.get_value((5, 5)), Some(&Data::Float(1.0)));

    let standings = workbook.worksheet_range("Clasificación").unwrap();
    assert_eq!(texts(&standings, 1)[0], "Clasificación tras la ronda 1");
    assert_eq!(texts(&standings, 4)[3], "Player0003, Test");
    assert_eq!(standings.get_value((5, 6)), Some(&Data::Float(0.5)));

    // The first two draw, with a difference of 100 points and a probability of 64%
    let changes = workbook.worksheet_range("Variación de Elo").unwrap();
    assert_eq!(texts(&changes, 3)[8], "Variación");
    assert_eq!(changes.get_value((4, 6)), Some(&Data::Float(0.64)));
    assert_eq!(changes.get_value((4, 8)), Some(&Data::Float(-2.8)));
}

#[test]
fn a_tournament_without_rounds_only_has_players() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("listings.xlsx");
    let tournament = started_tournament(test_config(1), &[2400, 2300], Color::White);
    write_excel(&tournament, &file).unwrap();
    let workbook: Xlsx<_> = open_workbook(&file).unwrap();
    assert_eq!(workbook.sheet_names(), ["Jugadores"]);
}
