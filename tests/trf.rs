//! Imports and exports tournaments in the format of FIDE. PALLAS_TRF_DIR works like in
//! `dutch_pairings`, and PALLAS_TRF_OUT is a directory to keep the exported files, to check them
//! with other programs.

mod common;

use std::path::{Path, PathBuf};

use common::{TrfTournament, replay, started_tournament, test_config, test_player};
use pallas::common::date::Date;
use pallas::engine::pairing::pair_round;
use pallas::engine::standings::standings;
use pallas::model::participants::{ParticipantId, ParticipantStatus};
use pallas::model::players::{Birth, Player, PlayerId, Sex, Title};
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult, RoundStatus};
use pallas::model::tournaments::*;
use pallas::trf::{ImportedTournament, MissingData, TrfError, TrfFile, missing_data, write};

fn read_with(content: &[u8], players: &[Player]) -> Result<ImportedTournament, TrfError> {
    let today = Date::new(2026, 12, 24).unwrap();
    TrfFile::parse(content, "Archivo", today)?.into_tournament(
        TournamentId(1),
        players,
        PlayerId(100),
    )
}

fn read(text: &str) -> Result<Tournament, TrfError> {
    read_with(text.as_bytes(), &[]).map(|imported| imported.tournament)
}

/// The rounds, with the byes in the order of the players.
fn rounds(tournament: &Tournament) -> Vec<String> {
    let rounds = tournament.rounds().iter().map(|round| {
        let mut byes = round.byes.clone();
        byes.sort_by_key(|bye| bye.participant);
        format!("{:?} {:?} {byes:?}", round.status, round.pairings)
    });
    rounds.collect()
}

fn assert_same(read: &Tournament, original: &Tournament, name: &str) {
    assert_eq!(read.status(), original.status(), "{name}");
    assert_eq!(read.initial_color(), original.initial_color(), "{name}");
    assert_eq!(rounds(read), rounds(original), "{name}");
    let tie_breaks = &original.config().tie_breaks;
    let expected = standings(original, tie_breaks);
    assert_eq!(standings(read, tie_breaks), expected, "{name}");
}

fn files() -> Vec<PathBuf> {
    let directory = match std::env::var("PALLAS_TRF_DIR") {
        Ok(directory) => PathBuf::from(directory),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
    };
    let entries = std::fs::read_dir(directory).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.extension().is_some_and(|extension| extension == "trf"))
        .collect()
}

#[test]
fn reads_and_writes_the_tournaments_of_other_programs() {
    let files = files();
    assert!(!files.is_empty());
    for path in files {
        let name = path.display().to_string();
        let text = std::fs::read_to_string(&path).unwrap();
        let replayed = replay(&TrfTournament::parse(&text)).unwrap();
        let imported = read(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_same(&imported, &replayed, &name);

        let written = write(&imported);
        assert_same(&read(&written).unwrap(), &replayed, &name);
        if let Ok(directory) = std::env::var("PALLAS_TRF_OUT") {
            let file = Path::new(&directory).join(path.file_name().unwrap());
            std::fs::write(file, written).unwrap();
        }
    }
}

/// Six players and four rounds with the first one completed. Player 6 has left, player 1 asked
/// for a bye in the third round and the second round has one result.
fn tournament_in_progress() -> Tournament {
    let mut config = test_config(4);
    config.scoring = ScoringSystem {
        win: 6,
        draw: 2,
        loss: 0,
    };
    config.bye_policy.pairing_allocated = 2;
    config.bye_policy.half_point = 2;
    let ratings = [2400, 2300, 2200, 2100, 2000, 1900];
    let mut tournament = started_tournament(config, &ratings, Color::Black);
    tournament.pair_next_round().unwrap();
    tournament.publish_round().unwrap();
    let results = [
        GameResult::Played(GameOutcome::Draw),
        GameResult::WhiteForfeitWin,
        GameResult::DoubleForfeit,
    ];
    for (board, result) in results.into_iter().enumerate() {
        tournament.set_result(1, board as u16 + 1, result).unwrap();
    }
    tournament.complete_round().unwrap();
    tournament.withdraw(ParticipantId(6)).unwrap();
    tournament
        .request_half_point_bye(ParticipantId(1), 3)
        .unwrap();
    tournament.pair_next_round().unwrap();
    tournament
}

#[test]
fn a_tournament_in_progress_goes_on_after_reading_it() {
    let mut original = tournament_in_progress();
    original.publish_round().unwrap();
    let result = GameResult::Played(GameOutcome::BlackWin);
    original.set_result(2, 2, result).unwrap();
    let mut imported = read(&write(&original)).unwrap();

    assert_eq!(imported.config().scoring, original.config().scoring);
    assert_eq!(imported.config().bye_policy.pairing_allocated, 2);
    assert_eq!(imported.config().tie_breaks, original.config().tie_breaks);
    assert_eq!(imported.config().number_of_rounds, 4);
    assert_same(&imported, &original, "second round");

    for tournament in [&mut original, &mut imported] {
        tournament.set_result(2, 1, result).unwrap();
        tournament.complete_round().unwrap();
        tournament.pair_next_round().unwrap();
        tournament.publish_round().unwrap();
    }
    let byes = &imported.rounds()[2].byes;
    let kind_of = |id| byes.iter().find(|bye| bye.participant == id).unwrap().kind;
    assert_eq!(kind_of(ParticipantId(1)), ByeKind::HalfPoint);
    assert_eq!(kind_of(ParticipantId(6)), ByeKind::ZeroPoint);
    assert_same(&imported, &original, "third round");
}

#[test]
fn a_draft_pairing_is_not_exported() {
    let original = tournament_in_progress();
    assert_eq!(original.rounds()[1].status, RoundStatus::Paired);
    let imported = read(&write(&original)).unwrap();
    assert_eq!(imported.rounds().len(), 1);

    // The arbiter would get the same pairing again
    let available: Vec<ParticipantId> = (1..=5).map(ParticipantId).collect();
    let paired = pair_round(&imported, &available).unwrap();
    assert_eq!(paired.pairings, original.rounds()[1].pairings);
}

#[test]
fn exports_who_is_missing_from_a_draft_pairing() {
    let mut original = started_tournament(test_config(3), &[2000; 5], Color::White);
    original
        .request_half_point_bye(ParticipantId(2), 1)
        .unwrap();
    original.pair_next_round().unwrap();
    assert!(write(&original).contains("\r\n240 H 001 0002\r\n"));
}

#[test]
fn a_tournament_without_rounds_keeps_its_registration_open() {
    let config = TournamentConfig {
        acceleration: Some(AccelerationSystem::Baku),
        ..test_config(5)
    };
    let mut original = Tournament::new(
        TournamentId(1),
        "Open de Navidad".to_string(),
        Location {
            city: "Cádiz".to_string(),
            ..Location::default()
        },
        Date::new(2026, 12, 20).unwrap(),
        Date::new(2026, 12, 23).unwrap(),
        config,
    );
    let mut player = test_player(1, Some(2450));
    player.first_name = "José".to_string();
    player.last_name = "Núñez Peña".to_string();
    player.title = Some(Title::InternationalMaster);
    player.fide_id = Some(2_200_001);
    player.federation = Some("ESP".to_string());
    player.sex = Some(Sex::Male);
    player.birth = Date::new(1990, 5, 18).map(Birth::Date);
    original.register(&player).unwrap();
    let mut unrated = test_player(2, None);
    unrated.sex = Some(Sex::Female);
    unrated.birth = Some(Birth::Year(2015));
    original.register(&unrated).unwrap();
    let day = |day| Date::new(2026, 12, day).unwrap();
    let report = ReportData {
        federation: "ESP".to_string(),
        chief_arbiter: "Ruiz, Ana".to_string(),
        deputy_arbiters: vec!["Soler, Luis".to_string(), "Vidal, Eva".to_string()],
        round_dates: vec![day(20), day(21), day(21), day(22), day(23)],
    };
    original
        .set_report("Cádiz".to_string(), report.clone())
        .unwrap();

    let mut imported = read(&write(&original)).unwrap();
    assert_eq!(imported.status(), TournamentStatus::Draft);
    assert_eq!(imported.name(), "Open de Navidad");
    assert_eq!(imported.location().city, "Cádiz");
    assert_eq!(imported.report(), &report);
    assert_eq!(imported.start_date(), original.start_date());
    assert_eq!(imported.end_date(), original.end_date());
    let config = imported.config();
    assert_eq!(config.time_control, original.config().time_control);
    assert_eq!(config.acceleration, Some(AccelerationSystem::Baku));

    let participant = &imported.participants()[0];
    assert_eq!(participant.last_name, "Núñez Peña");
    assert_eq!(participant.first_name, "José");
    assert_eq!(participant.title, player.title);
    assert_eq!(participant.fide_id, player.fide_id);
    assert_eq!(participant.federation, player.federation);
    assert_eq!(participant.sex, player.sex);
    assert_eq!(participant.birth, player.birth);
    assert_eq!(imported.participants()[1].sex, unrated.sex);
    assert_eq!(imported.participants()[1].birth, unrated.birth);
    assert_eq!(participant.status, ParticipantStatus::Active);
    assert_eq!(participant.k_factor, None);
    assert_eq!(imported.participants()[1].rating_at_start, None);
    imported.register(&test_player(3, Some(2000))).unwrap();
}

/// The positions of the document, from the first column.
#[test]
fn writes_the_report_in_its_columns() {
    let mut tournament = tournament_in_progress();
    let mut player = test_player(1, Some(2400));
    player.fide_id = Some(2_200_001);
    player.sex = Some(Sex::Female);
    player.birth = Some(Birth::Year(1990));
    tournament.update_personal_data(&player).unwrap();
    let report = ReportData {
        federation: "ESP".to_string(),
        chief_arbiter: "Ruiz, Ana".to_string(),
        deputy_arbiters: Vec::new(),
        round_dates: vec![Date::new(2026, 12, 24).unwrap(); 4],
    };
    let before = missing_data(&tournament);
    tournament.set_report("Cádiz".to_string(), report).unwrap();

    let text = write(&tournament);
    let line = |start: &str| text.lines().find(|line| line.starts_with(start)).unwrap();
    assert_eq!(line("102"), "102 Ruiz, Ana");
    assert_eq!(&line("132")[91..99], "26/12/24");
    assert_eq!(&line("132")[121..129], "26/12/24");
    let player = line("001    1");
    assert_eq!(&player[9..10], "w");
    assert_eq!(&player[57..68], "    2200001");
    assert_eq!(&player[69..79], "1990/00/00");

    use MissingData::*;
    let of_players = [FideIds(5), Sexes(5), BirthDates(5), Results];
    assert_eq!(missing_data(&tournament), of_players);
    assert_eq!(before[..4], [City, Federation, ChiefArbiter, RoundDates]);
}

/// Makes a line of a player with some cells.
fn player_line(number: u16, cells: &str) -> String {
    let name = format!("Player{number}, Test");
    format!(
        "001 {number:4}      {name:<33} 2000 {:27} 0.0    1{cells}\r",
        ""
    )
}

fn two_players(first: &str, second: &str) -> String {
    player_line(1, first) + &player_line(2, second)
}

const DRAW: (&str, &str) = ("     2 w =", "     1 b =");

#[test]
fn knows_the_players_by_the_fide_identifier_or_the_name() {
    let mut known = test_player(7, Some(1900));
    known.last_name = "Player2".to_string();
    let text = two_players(DRAW.0, DRAW.1);
    let imported = read_with(text.as_bytes(), &[known.clone()]).unwrap();
    let participants = imported.tournament.participants();
    assert_eq!(participants[0].player_id, PlayerId(100));
    assert_eq!(participants[1].player_id, PlayerId(7));
    assert_eq!(participants[1].rating_at_start.unwrap().0, 2000);
    assert_eq!(participants[1].k_factor, Some(20));
    assert_eq!(imported.new_players.len(), 1);

    known.fide_id = Some(123);
    let imported = read_with(text.as_bytes(), &[known]).unwrap();
    assert_eq!(imported.new_players.len(), 2);
}

#[test]
fn reads_files_that_are_not_in_utf8() {
    let mut content = b"012 Torneo de C\xe1diz\r".to_vec();
    content.extend(two_players(DRAW.0, DRAW.1).bytes());
    let imported = read_with(&content, &[]).unwrap();
    assert_eq!(imported.tournament.name(), "Torneo de Cádiz");
}

#[test]
fn rejects_what_it_cannot_respect() {
    let valid = two_players(DRAW.0, DRAW.1);
    assert_eq!(read(&valid).unwrap().status(), TournamentStatus::Finished);
    let error_after = |line: &str| read(&format!("{line}\r{valid}")).unwrap_err();
    let error_with = |first, second| read(&two_players(first, second)).unwrap_err();
    let contradiction = TrfError::Contradiction {
        player: 1,
        round: 1,
    };

    assert_eq!(read("").unwrap_err(), TrfError::NoPlayers);
    assert_eq!(error_after("142 many"), TrfError::InvalidLine(1));
    assert_eq!(
        error_after("260 001 002 0001 0002"),
        TrfError::UnsupportedRecord(1)
    );
    assert_eq!(
        error_after("192 FIDE_DUBOV"),
        TrfError::UnsupportedSystem("FIDE_DUBOV".to_string())
    );
    assert_eq!(
        error_after("202 BH,MINE"),
        TrfError::UnsupportedTieBreak("MINE".to_string())
    );
    assert_eq!(
        error_after("250      03.0 001 001 0001 0002"),
        TrfError::UnsupportedAcceleration
    );
    assert_eq!(
        read(&(valid.clone() + &valid)).unwrap_err(),
        TrfError::RepeatedPlayer(1)
    );

    assert_eq!(error_with(DRAW.0, "     1 b 1"), contradiction);
    assert_eq!(error_with(DRAW.0, "     1 w ="), contradiction);
    assert_eq!(error_with(DRAW.0, "  0000 - H"), contradiction);
    assert_eq!(error_with(DRAW.0, "     3 b ="), contradiction);
    assert_eq!(error_with("     9 w =", DRAW.1), contradiction);
    assert_eq!(error_with("  0000 - F", ""), TrfError::UnsupportedResult(1));
    assert_eq!(
        error_with("     2 w W", "     1 b L"),
        TrfError::UnsupportedResult(1)
    );
    assert_eq!(
        error_with("     2 w       2 b 1", "     1 b       1 w 0"),
        TrfError::Invalid(vec![ValidationProblem::TooManyRounds])
    );
}

#[test]
fn a_damaged_file_never_stops_the_program() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baku_000.trf");
    let content = std::fs::read(path).unwrap();
    for position in (0..content.len()).step_by(7) {
        for character in [b' ', b'9', b'-', b'\r', 0xf1] {
            let mut damaged = content.clone();
            damaged[position] = character;
            if let Ok(imported) = read_with(&damaged, &[]) {
                write(&imported.tournament);
            }
        }
    }
}
