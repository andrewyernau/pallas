//! Tournaments where everybody plays against everybody, from the start to the exported file.

mod common;

use std::path::Path;

use common::{started_tournament, test_config, test_player, tie_break_differences};
use pallas::common::date::Date;
use pallas::engine::rating::{RatingReport, rating_report};
use pallas::engine::standings::standings;
use pallas::export::{Listing, crosstable, write_excel, write_pdf};
use pallas::generator::{Settings, generate};
use pallas::model::participants::ParticipantId;
use pallas::model::players::PlayerId;
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult, RoundStatus};
use pallas::model::tie_breaks::{Cut, Forfeits, TieBreak};
use pallas::model::tournaments::*;
use pallas::trf::{TrfError, TrfFile, write};

const WHITE_WINS: GameResult = GameResult::Played(GameOutcome::WhiteWin);

fn config(system: PairingSystem) -> TournamentConfig {
    TournamentConfig {
        pairing_system: system,
        tie_breaks: vec![TieBreak::SonnebornBerger(Cut::None, Forfeits::AsUnplayed)],
        ..test_config(0)
    }
}

fn draft(players: u32) -> Tournament {
    let mut tournament = Tournament::new(
        TournamentId(1),
        "Liga social".to_string(),
        Location::default(),
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 9).unwrap(),
        config(PairingSystem::RoundRobin),
    );
    for number in 1..=players {
        tournament
            .register(&test_player(number, Some(2000)))
            .unwrap();
    }
    tournament
}

fn started(system: PairingSystem, players: usize) -> Tournament {
    started_tournament(config(system), &vec![2000; players], Color::White)
}

/// Whites win every game between two players who are still there.
fn play_round(tournament: &mut Tournament) {
    let round = tournament.pair_next_round().unwrap().clone();
    tournament.publish_round().unwrap();
    for pairing in round.pairings {
        if pairing.result.is_none() {
            tournament
                .set_result(round.number, pairing.board, WHITE_WINS)
                .unwrap();
        }
    }
    tournament.complete_round().unwrap();
}

fn read(text: &str) -> Result<Tournament, TrfError> {
    let today = Date::new(2026, 12, 24).unwrap();
    let file = TrfFile::parse(text.as_bytes(), "Archivo", today)?;
    let imported = file.into_tournament(TournamentId(1), &[], PlayerId(100))?;
    Ok(imported.tournament)
}

#[test]
fn the_participants_decide_the_number_of_rounds() {
    let mut tournament = draft(5);
    let rounds = |tournament: &Tournament| tournament.config().number_of_rounds;
    assert_eq!(rounds(&tournament), 5);
    tournament.register(&test_player(6, Some(2000))).unwrap();
    assert_eq!(rounds(&tournament), 5);
    tournament
        .set_config(config(PairingSystem::DoubleRoundRobin))
        .unwrap();
    assert_eq!(rounds(&tournament), 10);
    tournament.unregister(ParticipantId(6)).unwrap();
    tournament.unregister(ParticipantId(5)).unwrap();
    assert_eq!(rounds(&tournament), 6);
    assert_eq!(tournament.validate(), []);
}

#[test]
fn rejects_buchholz_and_too_many_players() {
    let mut tournament = draft(129);
    let with_buchholz = TournamentConfig {
        pairing_system: PairingSystem::RoundRobin,
        ..test_config(0)
    };
    tournament.set_config(with_buchholz).unwrap();
    let problems = [
        ValidationProblem::TooManyForRoundRobin,
        ValidationProblem::TieBreakNotValidInRoundRobin,
    ];
    assert_eq!(tournament.validate(), problems);
}

#[test]
fn the_numbers_can_be_drawn_before_the_start() {
    let mut tournament = draft(4);
    tournament.mark_ready().unwrap();
    let order = [3, 1, 4, 2].map(ParticipantId);
    assert_eq!(
        tournament.set_pairing_order(&order[..3]),
        Err(TournamentError::UnknownParticipant)
    );
    tournament.set_pairing_order(&order).unwrap();
    tournament.start(Color::White).unwrap();

    // The first round of the table for four players is 1-4 and 2-3
    let round = tournament.pair_next_round().unwrap();
    let boards: Vec<_> = round.pairings.iter().map(|p| (p.white, p.black)).collect();
    assert_eq!(boards, [(order[0], order[3]), (order[1], order[2])]);
}

#[test]
fn nothing_changes_the_tables() {
    let mut tournament = started(PairingSystem::RoundRobin, 5);
    let rejected = Err(TournamentError::NotInRoundRobin);
    let player = ParticipantId(1);
    assert_eq!(tournament.request_half_point_bye(player, 1), rejected);
    assert_eq!(tournament.request_zero_point_bye(player, 1), rejected);
    assert_eq!(
        tournament.register(&test_player(6, Some(1900))),
        Err(TournamentError::NotInRoundRobin)
    );
    assert!(tournament.pair_next_round_by_hand().is_err());

    let round = tournament.pair_next_round().unwrap();
    assert_eq!(round.status, RoundStatus::Paired);
    assert_eq!(round.byes.len(), 1);
    assert_eq!(round.byes[0].kind, ByeKind::ZeroPoint); // who rests does not score
    assert_eq!(tournament.swap_players(player, ParticipantId(2)), rejected);
    assert_eq!(tournament.swap_colors(1), rejected);
}

/// The points and the rank of each player.
fn table(tournament: &Tournament) -> Vec<(u32, HalfPoints, usize)> {
    let rows = standings(tournament, &tournament.config().tie_breaks);
    let mut table: Vec<_> = rows
        .iter()
        .map(|row| (row.participant.0, row.points, row.rank))
        .collect();
    table.sort();
    table
}

fn finished_without(player: ParticipantId, rounds_before_leaving: usize) -> Tournament {
    let mut tournament = started(PairingSystem::RoundRobin, 6);
    for _ in 0..rounds_before_leaving {
        play_round(&mut tournament);
    }
    tournament.withdraw(player).unwrap();
    while tournament.status() == TournamentStatus::InProgress {
        play_round(&mut tournament);
    }
    tournament
}

#[test]
fn the_games_of_who_leaves_early_do_not_count() {
    // Player 1 has white and wins against 6 and 2 in the first two rounds
    let tournament = finished_without(ParticipantId(1), 2);
    assert!(!tournament.counts_in_standings(ParticipantId(1)));
    let last = table(&tournament)[0];
    assert_eq!(last, (1, 0, 6));

    // The others only have the points of the games among them, which are ten
    let points: HalfPoints = table(&tournament).iter().map(|row| row.1).sum();
    assert_eq!(points, 20);

    // The games that were played are still rated
    let RatingReport::Change { games, .. } = rating_report(&tournament, ParticipantId(1)) else {
        panic!("the player has a rating");
    };
    assert_eq!(games, 2);
}

#[test]
fn the_games_of_who_leaves_late_count() {
    let tournament = finished_without(ParticipantId(1), 3);
    assert!(tournament.counts_in_standings(ParticipantId(1)));
    let points: HalfPoints = table(&tournament).iter().map(|row| row.1).sum();
    assert_eq!(points, 30);
    let forfeits = tournament.rounds().iter().flat_map(|round| &round.pairings);
    let forfeits = forfeits.filter(|p| !matches!(p.result, Some(GameResult::Played(_))));
    assert_eq!(forfeits.count(), 2);
}

#[test]
fn nobody_wins_when_both_have_left() {
    let mut tournament = started(PairingSystem::RoundRobin, 4);
    tournament.withdraw(ParticipantId(1)).unwrap();
    tournament.withdraw(ParticipantId(4)).unwrap();
    let round = tournament.pair_next_round().unwrap();
    assert_eq!(round.pairings[0].result, Some(GameResult::DoubleForfeit));
    assert_eq!(round.pairings[1].result, None);
}

#[test]
fn gives_the_same_values_as_tie_break_server() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/round_robin");
    for name in ["single_5", "single_10", "double_5", "double_6"] {
        let text = |extension: &str| {
            let path = directory.join(name).with_extension(extension);
            std::fs::read_to_string(path).unwrap()
        };
        let tournament = read(&text("trf")).unwrap();
        let differences = tie_break_differences(&tournament, &text("tb"));
        assert_eq!(differences, Vec::<String>::new(), "{name}");
    }
}

#[test]
fn the_exported_file_has_the_same_tournament() {
    let systems = [PairingSystem::RoundRobin, PairingSystem::DoubleRoundRobin];
    for system in systems {
        for (seed, players) in (3..=12).enumerate() {
            let settings = Settings {
                players,
                system,
                rounds: 1,
                lowest_rating: 1500,
                highest_rating: 2400,
                acceleration: None,
                tie_breaks: config(system).tie_breaks,
                draws: 30,
                forfeits: 5,
                half_point_byes: 0,
                absences: 0,
                withdrawals: 3,
            };
            let original = generate(&settings, seed as u64).unwrap();
            let text = write(&original);
            let imported = read(&text).unwrap();
            assert_eq!(imported.config().pairing_system, system);
            assert_eq!(imported.status(), TournamentStatus::Finished);
            assert_eq!(write(&imported), text, "{players} players");
        }
    }
}

#[test]
fn an_imported_round_robin_goes_on() {
    let mut original = started(PairingSystem::DoubleRoundRobin, 5);
    play_round(&mut original);
    play_round(&mut original);
    let mut imported = read(&write(&original)).unwrap();
    assert_eq!(imported.status(), TournamentStatus::InProgress);
    for tournament in [&mut original, &mut imported] {
        while tournament.status() == TournamentStatus::InProgress {
            play_round(tournament);
        }
    }
    assert_eq!(table(&imported), table(&original));
}

#[test]
fn an_unfinished_file_has_to_follow_the_tables() {
    let mut tournament = started(PairingSystem::RoundRobin, 4);
    play_round(&mut tournament);
    let text = write(&tournament);
    assert!(read(&text).is_ok());

    // The colors of the first board are turned around
    let changed = text
        .replace("     4 w 1", "     4 b 0")
        .replace("     1 b 0", "     1 w 1");
    assert_ne!(text, changed);
    assert_eq!(read(&changed).unwrap_err(), TrfError::NotInBergerTables(1));
}

fn cells(listing: &Listing) -> Vec<String> {
    let rows = listing.rows.iter();
    rows.map(|row| {
        let cells: Vec<String> = row.iter().map(ToString::to_string).collect();
        cells[3..].join("|") // without the number, the name and the rating
    })
    .collect()
}

#[test]
fn the_crosstable_has_every_game() {
    let mut tournament = started(PairingSystem::DoubleRoundRobin, 3);
    assert_eq!(cells(&crosstable(&tournament))[0], "X|||0|1");
    while tournament.status() == TournamentStatus::InProgress {
        play_round(&mut tournament);
    }
    let table = crosstable(&tournament);
    assert_eq!(table.columns[3..], ["1", "2", "3", "Puntos", "Puesto"]);
    // White always wins, so everybody wins once and loses once against each opponent
    assert_eq!(
        cells(&table),
        ["X|1 0|0 1|2|1", "0 1|X|1 0|2|1", "1 0|0 1|X|2|1"]
    );
}

#[test]
fn the_crosstable_keeps_the_games_that_do_not_count() {
    let tournament = finished_without(ParticipantId(1), 2);
    // The two wins are there, but not their points
    assert_eq!(cells(&crosstable(&tournament))[0], "X|1|-|-|-|1|0|6");
}

#[test]
fn exports_the_crosstable_of_the_largest_round_robin() {
    let mut tournament = started(PairingSystem::DoubleRoundRobin, LARGEST_ROUND_ROBIN);
    play_round(&mut tournament);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("listing");
    write_pdf("Liga", &crosstable(&tournament), &file).unwrap();
    write_excel(&tournament, &file).unwrap();
}
