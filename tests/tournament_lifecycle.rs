mod common;

use common::{started_tournament, test_config, test_player};
use pallas::common::date::Date;
use pallas::database::Database;
use pallas::model::participants::ParticipantId;
use pallas::model::players::{Birth, ListedRating, Player, Rating, Sex, Title};
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult, RoundStatus};
use pallas::model::tie_breaks::{Cut, TieBreak};
use pallas::model::tournaments::*;

const WHITE_WINS: GameResult = GameResult::Played(GameOutcome::WhiteWin);

fn draft(rounds: usize) -> Tournament {
    Tournament::new(
        TournamentId(1),
        "Open de Murcia".to_string(),
        Location::default(),
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 9).unwrap(),
        test_config(rounds),
    )
}

fn play_round(tournament: &mut Tournament) {
    let round = tournament.pair_next_round().unwrap().clone();
    tournament.publish_round().unwrap();
    for pairing in round.pairings {
        tournament
            .set_result(round.number, pairing.board, WHITE_WINS)
            .unwrap();
    }
    tournament.complete_round().unwrap();
}

#[test]
fn goes_from_draft_to_archived() {
    let mut tournament = draft(2);
    for number in 1..=4 {
        tournament
            .register(&test_player(number, Some(2000)))
            .unwrap();
    }
    assert_eq!(
        tournament.start(Color::White),
        Err(TournamentError::WrongStatus(TournamentStatus::Draft))
    );
    tournament.mark_ready().unwrap();
    tournament.start(Color::White).unwrap();
    play_round(&mut tournament);
    assert_eq!(tournament.status(), TournamentStatus::InProgress);
    play_round(&mut tournament);
    assert_eq!(tournament.status(), TournamentStatus::Finished);
    tournament.archive().unwrap();
    assert_eq!(tournament.status(), TournamentStatus::Archived);
    assert!(tournament.set_result(1, 1, WHITE_WINS).is_err());
}

#[test]
fn validation_reports_every_problem() {
    let mut config = test_config(3);
    config.rating = RatingConfig::FideRated;
    config.tie_breaks = vec![TieBreak::AverageRatingOpponents(Cut::None)];
    config.scoring = ScoringSystem {
        win: 6,
        draw: 2,
        loss: 0,
    };
    config.acceleration = Some(AccelerationSystem::Baku);
    let mut tournament = draft(3);
    tournament.set_config(config).unwrap();
    let id = tournament.register(&test_player(1, None)).unwrap();

    let problems = tournament.validate();
    for expected in [
        ValidationProblem::NotEnoughParticipants,
        ValidationProblem::ScoringNotValidForBaku,
        ValidationProblem::RatingTieBreakWithUnratedPlayers,
        ValidationProblem::MissingFideId(id),
        ValidationProblem::MissingFederation(id),
    ] {
        assert!(problems.contains(&expected), "{expected:?} is missing");
    }
    assert_eq!(
        tournament.mark_ready(),
        Err(TournamentError::Invalid(problems))
    );
}

#[test]
fn pairing_numbers_follow_rating_title_and_name() {
    let mut tournament = draft(3);
    let mut master = test_player(4, Some(2000));
    master.title = Some(Title::FideMaster);
    for player in [
        test_player(1, None),
        test_player(3, Some(2000)),
        test_player(2, Some(2000)),
        master,
        test_player(5, Some(2100)),
    ] {
        tournament.register(&player).unwrap();
    }
    tournament.mark_ready().unwrap();
    let order: Vec<u32> = tournament
        .participants()
        .iter()
        .map(|p| p.player_id.0)
        .collect();
    assert_eq!(order, [5, 4, 2, 3, 1]);
}

#[test]
fn a_round_needs_every_result_and_cannot_change_once_published() {
    let mut tournament =
        started_tournament(test_config(3), &[2400, 2300, 2200, 2100], Color::White);
    tournament.pair_next_round().unwrap();
    assert!(
        tournament.set_result(1, 1, WHITE_WINS).is_err(),
        "it is still a draft"
    );
    tournament.discard_draft_round().unwrap();
    tournament.pair_next_round().unwrap();
    assert_eq!(
        tournament.pair_next_round().err(),
        Some(TournamentError::RoundNotCompleted)
    );

    tournament.publish_round().unwrap();
    assert!(tournament.discard_draft_round().is_err());
    tournament.set_result(1, 1, WHITE_WINS).unwrap();
    assert_eq!(tournament.rounds()[0].status, RoundStatus::InProgress);
    assert_eq!(
        tournament.complete_round(),
        Err(TournamentError::MissingResults(vec![2]))
    );
    tournament
        .set_result(1, 2, GameResult::DoubleForfeit)
        .unwrap();
    tournament.complete_round().unwrap();
}

#[test]
fn late_entries_withdrawals_and_byes() {
    let mut tournament = started_tournament(
        test_config(4),
        &[2400, 2300, 2200, 2100, 2000, 1900],
        Color::White,
    );
    play_round(&mut tournament);

    // The new player is the strongest one, so the others move one position down
    let late = tournament.register(&test_player(50, Some(2500))).unwrap();
    assert_eq!(tournament.participant(late).unwrap().pairing_number, 1);
    assert_eq!(
        tournament
            .participant(ParticipantId(1))
            .unwrap()
            .pairing_number,
        2
    );

    tournament.withdraw(ParticipantId(2)).unwrap();
    tournament
        .request_half_point_bye(ParticipantId(3), 2)
        .unwrap();
    let round = tournament.pair_next_round().unwrap();
    let bye_of = |id: u32| {
        round
            .byes
            .iter()
            .find(|bye| bye.participant == ParticipantId(id))
            .map(|bye| bye.kind)
    };
    assert_eq!(bye_of(2), Some(ByeKind::ZeroPoint));
    assert_eq!(bye_of(3), Some(ByeKind::HalfPoint));
    // Five players left, so two boards and a bye
    assert_eq!(round.pairings.len(), 2);
    assert_eq!(round.byes.len(), 3);
    assert!(
        round
            .pairings
            .iter()
            .any(|p| p.white == late || p.black == late)
    );
}

#[test]
fn unregistering_forgets_the_requested_byes() {
    let mut tournament = draft(2);
    let player = tournament.register(&test_player(1, None)).unwrap();
    tournament.request_half_point_bye(player, 1).unwrap();
    tournament.unregister(player).unwrap();
    // The player registers again and gets the same id, because there is nobody else
    assert_eq!(tournament.register(&test_player(1, None)).unwrap(), player);
    assert_eq!(tournament.requested_bye(player, 1), None);
}

#[test]
fn requested_byes_have_a_limit() {
    let mut config = test_config(3);
    config.bye_policy.max_requested_byes = 1;
    let mut tournament = started_tournament(config, &[2400, 2300, 2200, 2100], Color::White);
    let player = ParticipantId(1);
    tournament.request_half_point_bye(player, 1).unwrap();
    assert_eq!(
        tournament.request_half_point_bye(player, 2),
        Err(TournamentError::TooManyRequestedByes)
    );
    tournament.request_zero_point_bye(player, 2).unwrap();
}

#[test]
fn reports_when_no_legal_pairing_exists() {
    // Three players and two rounds are possible, but not if two of them leave
    let mut tournament = started_tournament(test_config(2), &[2400, 2300, 2200], Color::White);
    play_round(&mut tournament);
    let bye = tournament.rounds()[0].byes[0].participant;
    tournament.withdraw(bye).unwrap();
    // The two that are left have already played each other
    assert!(matches!(
        tournament.pair_next_round(),
        Err(TournamentError::Pairing(_))
    ));
}

#[test]
fn a_tournament_in_play_is_saved_and_continues_the_same() {
    let mut tournament = draft(3);
    for number in 1..=5 {
        tournament
            .register(&test_player(number, Some(2000 - number as u16)))
            .unwrap();
    }
    tournament.mark_ready().unwrap();
    tournament.start(Color::Black).unwrap();
    play_round(&mut tournament);

    let database = Database::open_in_memory().unwrap();
    database.save_tournament(&tournament).unwrap();
    let mut loaded = database.tournament(tournament.id()).unwrap().unwrap();
    assert_eq!(format!("{loaded:?}"), format!("{tournament:?}"));

    play_round(&mut tournament);
    play_round(&mut loaded);
    assert_eq!(format!("{loaded:?}"), format!("{tournament:?}"));
}

#[test]
fn a_late_entry_needs_all_the_data() {
    let mut config = test_config(3);
    config.rating = RatingConfig::FideRated;
    let mut tournament = draft(3);
    tournament.set_config(config).unwrap();
    for number in 1..=4 {
        let mut player = test_player(number, Some(2000));
        player.fide_id = Some(number);
        player.federation = Some("ESP".to_string());
        tournament.register(&player).unwrap();
    }
    tournament.mark_ready().unwrap();
    tournament.start(Color::White).unwrap();

    let mut late = test_player(5, Some(2100));
    late.fide_id = None;
    late.federation = Some("ESP".to_string());
    assert!(matches!(
        tournament.register(&late),
        Err(TournamentError::Invalid(_))
    ));
    assert_eq!(tournament.participants().len(), 4);
    late.fide_id = Some(5);
    tournament.register(&late).unwrap();
    assert_eq!(tournament.participants().len(), 5);
}

#[test]
fn the_personal_data_can_be_corrected_during_the_tournament() {
    let mut tournament = draft(1);
    let mut player = test_player(1, Some(2000));
    tournament.register(&player).unwrap();
    tournament.register(&test_player(2, None)).unwrap();
    tournament.mark_ready().unwrap();
    tournament.start(Color::White).unwrap();
    let before = tournament.participants()[0].clone();
    assert_eq!(before.player_id, player.id);

    player.last_name = "Correct".to_string();
    player.birth = Some(Birth::Year(1990));
    player.title = Some(Title::Grandmaster);
    player.standard_rating = Some(ListedRating {
        rating: Rating(2600),
        k_factor: 10,
    });
    assert!(tournament.update_registration(&player).is_err());
    tournament.update_personal_data(&player).unwrap();
    let after = &tournament.participants()[0];
    assert_eq!(after.last_name, "Correct");
    assert_eq!(after.birth, player.birth);
    // These would change the pairing numbers
    assert_eq!(after.title, before.title);
    assert_eq!(after.rating_at_start, before.rating_at_start);
    assert_eq!(after.k_factor, before.k_factor);
    assert_eq!(after.pairing_number, 1);
}

#[test]
fn the_database_keeps_the_personal_data() {
    let database = Database::open_in_memory().unwrap();
    let mut players = [test_player(1, Some(2000)), test_player(2, None)];
    players[0].sex = Some(Sex::Female);
    players[0].birth = Date::new(1990, 5, 18).map(Birth::Date);
    players[1].birth = Some(Birth::Year(2012));
    for player in &players {
        database.save_player(player).unwrap();
    }
    let saved = database.players().unwrap();
    let data = |player: &Player| (player.sex, player.birth);
    assert_eq!(
        saved.iter().map(data).collect::<Vec<_>>(),
        players.iter().map(data).collect::<Vec<_>>()
    );
}
